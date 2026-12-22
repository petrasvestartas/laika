//! Procedural 3D lathed Gumball mesh (`GizmoVertex`: 24-sided shafts, cones, scale spheres,
//! quarter-torus rotation rings, planar square slabs, and centre hub) plus `4x MSAA` tile bounds.

use crate::packet::GizmoDrawState;
use bytemuck::{Pod, Zeroable};
use core::f32::consts::{FRAC_PI_2, PI, TAU};
use laika_viewer_geometry::{ARM, BALL_AT, OrbitCamera, PLANE_MAX, PLANE_MIN};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct GizmoVertex {
    pub pos_px: [f32; 3],
    pub normal: [f32; 3],
    pub color_rgba: u32,
    pub handle_id: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct GizmoUniform {
    pub origin_rel_scale: [f32; 4], // xyz = origin_mm - anchor_mm, w = mm_per_px
    pub axis_x: [f32; 4],           // xyz = axes[0], w = active_handle (-1.0 = none)
    pub axis_y: [f32; 4],           // xyz = axes[1]
    pub axis_z: [f32; 4],           // xyz = axes[2]
    pub tile_xform: [f32; 4],       // xy = clip scale, zw = clip bias into sub-tile
    pub canvas_rect: [f32; 4],      // xy = ndc top-left, zw = ndc size on canvas
    pub uv_scale: [f32; 4],         // xy = vp_size / tile_tex_size
}

const COLORS: [u32; 3] = [0xff24_24e8, 0xff30_b820, 0xffef_6628];
const HUB_COLOR: u32 = 0xffd8_d8d8;
const SIDES: usize = 24;
const SHAFT_R: f32 = 1.1;
const TIP_LEN: f32 = 12.0;
const TIP_R: f32 = 4.0;
const BALL_R: f32 = 3.5;
const RING_R: f32 = 1.35;
const HUB_R: f32 = 4.0;
const TILE_MAX_PX: f64 = 1024.0;

/// Build the constant-CSS-pixel 13-handle 3D Gumball triangle mesh (`~18.9k` vertices).
pub fn gizmo_vertices() -> Vec<GizmoVertex> {
    let mut out = Vec::with_capacity(19_200);
    let (arm, hub) = (ARM as f32, HUB_R);
    for (axis, col) in COLORS.into_iter().enumerate() {
        let h_tr = axis as u32;
        cylinder(&mut out, axis, col, h_tr, hub, arm - TIP_LEN, SHAFT_R);
        cone_tip(&mut out, axis, col, h_tr, arm - TIP_LEN, arm, TIP_R);
        sphere(&mut out, axis, BALL_AT as f32, BALL_R, col, h_tr + 6);
        plane_slab(
            &mut out,
            axis,
            PLANE_MIN as f32,
            PLANE_MAX as f32,
            col,
            h_tr + 10,
        );
        quarter_torus(&mut out, axis, arm, RING_R, col, h_tr + 3);
    }
    sphere(&mut out, 0, 0.0, hub, HUB_COLOR, 9);
    out
}

fn orient(v: [f32; 3], axis: usize) -> [f32; 3] {
    match axis {
        0 => v,
        1 => [v[2], v[0], v[1]],
        _ => [v[1], v[2], v[0]],
    }
}

fn push_v(out: &mut Vec<GizmoVertex>, axis: usize, col: u32, h: u32, p: [f32; 3], n: [f32; 3]) {
    out.push(GizmoVertex {
        pos_px: orient(p, axis),
        normal: orient(n, axis),
        color_rgba: col,
        handle_id: h,
    });
}

fn surface(
    out: &mut Vec<GizmoVertex>,
    rows: usize,
    cols: usize,
    axis: usize,
    col: u32,
    h: u32,
    sample: impl Fn(f32, f32) -> ([f32; 3], [f32; 3]),
) {
    for r in 0..rows {
        for c in 0..cols {
            for (i, j) in [(0, 0), (1, 0), (1, 1), (0, 0), (1, 1), (0, 1)] {
                let (p, n) = sample((r + i) as f32 / rows as f32, (c + j) as f32 / cols as f32);
                push_v(out, axis, col, h, p, n);
            }
        }
    }
}

fn cylinder(out: &mut Vec<GizmoVertex>, ax: usize, col: u32, h: u32, x0: f32, x1: f32, r: f32) {
    surface(out, 1, SIDES, ax, col, h, |s, t| {
        let (sn, cs) = (t * TAU).sin_cos();
        ([x0 + (x1 - x0) * s, r * cs, r * sn], [0.0, cs, sn])
    });
}

fn cone_tip(out: &mut Vec<GizmoVertex>, ax: usize, col: u32, h: u32, x0: f32, x1: f32, r: f32) {
    surface(out, 1, SIDES, ax, col, h, |s, t| {
        let (sn, cs) = (t * TAU).sin_cos();
        ([x0, r * s * cs, r * s * sn], [-1.0, 0.0, 0.0])
    });
    let len = (x1 - x0).hypot(r).max(1.0e-4);
    let (nx, nr) = (r / len, (x1 - x0) / len);
    surface(out, 1, SIDES, ax, col, h, |s, t| {
        let (sn, cs) = (t * TAU).sin_cos();
        let rad = r * (1.0 - s);
        (
            [x0 + (x1 - x0) * s, rad * cs, rad * sn],
            [nx, nr * cs, nr * sn],
        )
    });
}

fn sphere(out: &mut Vec<GizmoVertex>, ax: usize, at: f32, r: f32, col: u32, h: u32) {
    surface(out, 12, SIDES, ax, col, h, |s, t| {
        let (sp, cp) = (s * PI).sin_cos();
        let (st, ct) = (t * TAU).sin_cos();
        let n = [cp, sp * ct, sp * st];
        ([at + r * n[0], r * n[1], r * n[2]], n)
    });
}

fn plane_slab(out: &mut Vec<GizmoVertex>, ax: usize, lo: f32, hi: f32, col: u32, h: u32) {
    let th = 0.7_f32;
    for sgn in [-1.0_f32, 1.0_f32] {
        surface(out, 1, 1, ax, col, h, |s, t| {
            (
                [sgn * th, lo + (hi - lo) * s, lo + (hi - lo) * t],
                [sgn, 0.0, 0.0],
            )
        });
    }
    for (y0, z0, y1, z1, n) in [
        (lo, lo, hi, lo, [0.0, 0.0, -1.0]),
        (hi, lo, hi, hi, [0.0, 1.0, 0.0]),
        (hi, hi, lo, hi, [0.0, 0.0, 1.0]),
        (lo, hi, lo, lo, [0.0, -1.0, 0.0]),
    ] {
        surface(out, 1, 1, ax, col, h, |s, t| {
            (
                [-th + 2.0 * th * s, y0 + (y1 - y0) * t, z0 + (z1 - z0) * t],
                n,
            )
        });
    }
}

fn quarter_torus(out: &mut Vec<GizmoVertex>, ax: usize, maj: f32, min: f32, col: u32, h: u32) {
    surface(out, 48, 12, ax, col, h, |s, t| {
        let (sa, ca) = (s * FRAC_PI_2).sin_cos();
        let (st, ct) = (t * TAU).sin_cos();
        let rad = maj + min * ct;
        ([min * st, -ca * rad, -sa * rad], [st, -ca * ct, -sa * ct])
    });
    for (ang, n) in [(0.0_f32, [0.0, 0.0, 1.0]), (FRAC_PI_2, [0.0, 1.0, 0.0])] {
        let (sa, ca) = ang.sin_cos();
        surface(out, 1, 12, ax, col, h, |s, t| {
            let (st, ct) = (t * TAU).sin_cos();
            let rad = maj + min * s * ct;
            ([min * s * st, -ca * rad, -sa * rad], n)
        });
    }
}

/// Points in Gumball pixels whose projections enclose the drawn arms and quarter rings.
fn outline_points() -> Vec<[f64; 3]> {
    const STEPS: usize = 12;
    let mut points = Vec::with_capacity(3 * (STEPS + 2));
    for axis in 0..3 {
        let mut tip = [0.0; 3];
        tip[axis] = ARM;
        points.push(tip);
        for step in 0..=STEPS {
            let angle = std::f64::consts::FRAC_PI_2 * step as f64 / STEPS as f64;
            let mut on_ring = [0.0; 3];
            on_ring[(axis + 1) % 3] = -ARM * angle.cos();
            on_ring[(axis + 2) % 3] = -ARM * angle.sin();
            points.push(on_ring);
        }
    }
    points
}

/// Compute `GizmoUniform`, viewport dimensions `[vp_w, vp_h]`, and `64 px`-aligned tile size.
pub(crate) fn compute_gizmo_placement(
    gs: &GizmoDrawState,
    cam: &OrbitCamera,
    anchor_mm: [f64; 3],
    [vw, vh]: [u32; 2],
    ppp: f32,
) -> Option<(GizmoUniform, [u32; 2], [u32; 2])> {
    let (w_f, h_f) = (f64::from(vw.max(1)), f64::from(vh.max(1)));
    let logical_vh = h_f / f64::from(ppp.clamp(0.5, 8.0));
    let s = gs.gizmo.mm_per_px(cam, logical_vh);
    let mvp = cam.view_proj_anchored(w_f / h_f, anchor_mm).map(f64::from);
    let o = [
        gs.gizmo.origin_mm[0] - anchor_mm[0],
        gs.gizmo.origin_mm[1] - anchor_mm[1],
        gs.gizmo.origin_mm[2] - anchor_mm[2],
    ];
    let (mut mn, mut mx) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for point in outline_points() {
        let lp = point.map(|px| px * s);
        let ax = &gs.gizmo.axes;
        let wp = [0, 1, 2].map(|k| o[k] + ax[0][k] * lp[0] + ax[1][k] * lp[1] + ax[2][k] * lp[2]);
        let c = [0, 1, 2, 3]
            .map(|i| mvp[i] * wp[0] + mvp[4 + i] * wp[1] + mvp[8 + i] * wp[2] + mvp[12 + i]);
        if c[3] <= 1.0e-3 {
            return None;
        }
        let sc = [
            (c[0] / c[3] * 0.5 + 0.5) * w_f,
            (0.5 - c[1] / c[3] * 0.5) * h_f,
        ];
        mn = [mn[0].min(sc[0]), mn[1].min(sc[1])];
        mx = [mx[0].max(sc[0]), mx[1].max(sc[1])];
    }
    // Room for the cone and ring radius around the projected points.
    let pad = 6.0 * f64::from(ppp.clamp(0.5, 8.0)) + 2.0;
    let (rx, ry) = (
        (mn[0] - pad).floor().max(0.0),
        (mn[1] - pad).floor().max(0.0),
    );
    let (rw, rh) = (
        (mx[0] + pad).ceil().min(w_f) - rx,
        (mx[1] + pad).ceil().min(h_f) - ry,
    );
    if rw <= 0.0 || rh <= 0.0 {
        return None;
    }
    // Two tile pixels per screen pixel, or one when two do not fit: any other ratio looks jagged.
    let fits_twice = rw.max(rh) * 2.0 <= TILE_MAX_PX;
    let ratio = if fits_twice { 2.0 } else { 1.0 };
    let (wi, hi) = ((rw * ratio) as u32, (rh * ratio) as u32);
    let tile = [
        wi.div_ceil(64).clamp(1, 16) * 64,
        hi.div_ceil(64).clamp(1, 16) * 64,
    ];
    let vp = [wi.min(1024), hi.min(1024)];
    let active = gs.active_handle.map_or(-1.0_f32, |h| h.shader_id() as f32);
    let ax = gs.gizmo.axes;
    let ubo = GizmoUniform {
        origin_rel_scale: [o[0] as f32, o[1] as f32, o[2] as f32, s as f32],
        axis_x: [ax[0][0] as f32, ax[0][1] as f32, ax[0][2] as f32, active],
        axis_y: [ax[1][0] as f32, ax[1][1] as f32, ax[1][2] as f32, 0.0],
        axis_z: [ax[2][0] as f32, ax[2][1] as f32, ax[2][2] as f32, 0.0],
        tile_xform: [
            (w_f / rw) as f32,
            (h_f / rh) as f32,
            ((w_f - 2.0 * rx - rw) / rw) as f32,
            ((2.0 * ry + rh - h_f) / rh) as f32,
        ],
        canvas_rect: [
            (2.0 * rx / w_f - 1.0) as f32,
            (1.0 - 2.0 * ry / h_f) as f32,
            (2.0 * rw / w_f) as f32,
            (-2.0 * rh / h_f) as f32,
        ],
        uv_scale: [
            vp[0] as f32 / tile[0] as f32,
            vp[1] as f32 / tile[1] as f32,
            0.0,
            0.0,
        ],
    };
    Some((ubo, vp, tile))
}

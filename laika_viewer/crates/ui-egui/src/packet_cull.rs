//! Shared `O(1)` 8-corner screen-AABB projection, `SubTarget::Edge` highlight, `slide_plane`,
//! and coarse-on-demand GPU NURBS span evaluators for CPU ray/OSnap/Box/Lasso queries.

use crate::picking::{ray_segment_hit, ray_triangle_t, to_world};
use eframe::egui;
use laika_viewer_doc::Document;
use laika_viewer_geometry::{CPlane, project_anchored_pixels};
use laika_viewer_render::{RowSpan, ScenePacket};

/// Project all 8 corners of `pkt.row_world_bounds(row)` to 2D viewport pixels (`None` if behind near plane).
pub(crate) fn project_row_screen_aabb(
    pkt: &ScenePacket,
    row: usize,
    anchor: [f64; 3],
    mvp: &[f32; 16],
    vw: f64,
    vh: f64,
) -> Option<([f64; 2], [f64; 2])> {
    let (lo, hi) = pkt.row_world_bounds(row)?;
    let (mut s_lo, mut s_hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for c in 0..8_u8 {
        let w = [0, 1, 2].map(|k| if (c >> k) & 1 != 0 { hi[k] } else { lo[k] });
        let s = project_anchored_pixels(w, anchor, mvp, vw, vh)?;
        s_lo = [s_lo[0].min(s[0]), s_lo[1].min(s[1])];
        s_hi = [s_hi[0].max(s[0]), s_hi[1].max(s[1])];
    }
    Some((s_lo, s_hi))
}

#[inline]
fn crv_pt(pkt: &ScenePacket, cs: &laika_viewer_mesh::GpuCurveSpan, num: u32, den: u32) -> [f32; 3] {
    let step = ((cs.seg_count.max(1) * num) + den / 2) / den;
    pkt.nurbs.eval_curve_span(cs, step.min(cs.seg_count))
}

#[inline]
fn srf_pt(
    pkt: &ScenePacket,
    ss: &laika_viewer_mesh::GpuSurfaceSpan,
    iu: u32,
    nu: u32,
    iv: u32,
    nv: u32,
) -> [f32; 3] {
    let su = ((ss.steps_u.max(1) * iu) + nu / 2) / nu;
    let sv = ((ss.steps_v.max(1) * iv) + nv / 2) / nv;
    pkt.nurbs
        .eval_surface_span(ss, su.min(ss.steps_u), sv.min(ss.steps_v))
        .0
}

/// Intersect ray `(origin, dir)` against GPU-subdivided `NurbsCurve` & `NurbsSurface` spans of one row.
#[allow(clippy::too_many_arguments)]
pub(crate) fn ray_pick_nurbs_row(
    pkt: &ScenePacket,
    sp: RowSpan,
    model: &[f32; 16],
    wt: [f64; 3],
    origin: [f64; 3],
    dir: [f64; 3],
    tol_mm: f64,
    mut on_hit: impl FnMut(f64, [f64; 3]),
) {
    for cs in &pkt.nurbs.curves[sp.nurbs_curves()] {
        let n = cs.seg_count.clamp(1, 8);
        let mut prev = to_world(model, wt, crv_pt(pkt, cs, 0, n));
        for k in 1..=n {
            let cur = to_world(model, wt, crv_pt(pkt, cs, k, n));
            if let Some((t, hit)) = ray_segment_hit(origin, dir, prev, cur, tol_mm) {
                on_hit(t, hit);
            }
            prev = cur;
        }
    }
    for ss in &pkt.nurbs.surfaces[sp.nurbs_surfaces()] {
        const N: usize = 6;
        let mut g = [[[0.0_f64; 3]; N + 1]; N + 1];
        for (iu, row_g) in g.iter_mut().enumerate() {
            for (iv, dst) in row_g.iter_mut().enumerate() {
                let lp = srf_pt(pkt, ss, iu as u32, N as u32, iv as u32, N as u32);
                *dst = to_world(model, wt, lp);
            }
        }
        for iu in 0..N {
            for iv in 0..N {
                let (p00, p10, p11, p01) =
                    (g[iu][iv], g[iu + 1][iv], g[iu + 1][iv + 1], g[iu][iv + 1]);
                for (a, b, c) in [(p00, p10, p11), (p00, p11, p01)] {
                    if let Some(t) = ray_triangle_t(origin, dir, a, b, c) {
                        on_hit(t, [0, 1, 2].map(|k| origin[k] + dir[k] * t));
                    }
                }
            }
        }
    }
}

pub(crate) enum MarqueePrim {
    Pt([f32; 3]),
    Seg([f32; 3], [f32; 3]),
}

/// Sample local `[f32; 3]` points and curve segments across a row's GPU NURBS spans for Box/Lasso.
pub(crate) fn visit_nurbs_marquee(
    pkt: &ScenePacket,
    sp: RowSpan,
    mut on_item: impl FnMut(MarqueePrim),
) {
    for cs in &pkt.nurbs.curves[sp.nurbs_curves()] {
        let mut prev = crv_pt(pkt, cs, 0, 6);
        for k in 1..=6 {
            let cur = crv_pt(pkt, cs, k, 6);
            on_item(MarqueePrim::Seg(prev, cur));
            prev = cur;
        }
    }
    for ss in &pkt.nurbs.surfaces[sp.nurbs_surfaces()] {
        for iu in 0..=4 {
            for iv in 0..=4 {
                on_item(MarqueePrim::Pt(srf_pt(pkt, ss, iu, 4, iv, 4)));
            }
        }
    }
}

pub(crate) fn slide_plane(doc: &Document, origin_mm: [f64; 3]) -> CPlane {
    let (_, _, fwd) = doc.camera.basis();
    let z = doc.cplane.z_axis;
    if (fwd[0] * z[0] + fwd[1] * z[1] + fwd[2] * z[2]).abs() >= 0.18 {
        CPlane {
            origin_mm,
            ..doc.cplane.clone()
        }
    } else if fwd[1].abs() >= fwd[0].abs() {
        CPlane {
            origin_mm,
            ..CPlane::world_xz()
        }
    } else {
        CPlane {
            origin_mm,
            ..CPlane::world_yz()
        }
    }
}

/// Highlight the active `SubTarget::Edge` stroke segments on the viewport overlay in `O(row_strokes)`.
pub(crate) fn paint_sub_target_edge(
    painter: &egui::Painter,
    doc: &Document,
    pkt: &ScenePacket,
    vp_rect: egui::Rect,
) {
    let (Some(primary), Some(laika_viewer_doc::SubTarget::Edge(edge_id))) =
        (doc.selection.primary(), doc.selection.sub_target)
    else {
        return;
    };
    let Some(r) = doc.row_of(primary).filter(|&r| r < pkt.row_spans.len()) else {
        return;
    };
    let Some(inst) = pkt.instances.get(r) else {
        return;
    };
    let (vw, vh) = (
        f64::from(vp_rect.width().max(1.0)),
        f64::from(vp_rect.height().max(1.0)),
    );
    let anchor = doc.camera.target_mm();
    let mvp = doc.camera.view_proj_anchored(vw / vh, anchor);
    let pen = egui::Stroke::new(3.0_f32, egui::Color32::from_rgb(250, 184, 20));
    let wt = pkt
        .world_translations_mm
        .get(r)
        .copied()
        .unwrap_or([0.0; 3]);
    for s in &pkt.strokes[pkt.row_spans[r].strokes()] {
        if s.sub_id == edge_id
            && let (Some(a), Some(b)) = (
                project_anchored_pixels(to_world(&inst.model, wt, s.p0), anchor, &mvp, vw, vh),
                project_anchored_pixels(to_world(&inst.model, wt, s.p1), anchor, &mvp, vw, vh),
            )
        {
            let pa = egui::pos2(vp_rect.left() + a[0] as f32, vp_rect.top() + a[1] as f32);
            let pb = egui::pos2(vp_rect.left() + b[0] as f32, vp_rect.top() + b[1] as f32);
            painter.line_segment([pa, pb], pen);
        }
    }
}

//! Pure-Rust `L3` headless CPU ray picker (`ray_pick_packet`, `screen_ray_pick`) over
//! `ScenePacket` triangles, strokes, point markers, and GPU NURBS spans.

use crate::document::Document;
use laika_viewer_geometry::projection::{cross3, dot3};
use laika_viewer_mesh::{FLAG_HIDDEN, GpuCurveSpan};
use laika_viewer_model::{EntityId, PickTarget};
use laika_viewer_render::{RowSpan, ScenePacket};

#[derive(Clone, Copy)]
struct RayQuery {
    o: [f64; 3],
    d: [f64; 3],
    tol: f64,
}

/// Pick the closest visible `EntityId` along viewport pixel `(x_px, y_px)` within `tol_px` pixels.
pub fn screen_ray_pick(
    doc: &Document,
    pkt: &ScenePacket,
    x_px: f64,
    y_px: f64,
    vp_px: [u32; 2],
    tol_px: f64,
) -> Option<EntityId> {
    let (vw, vh) = (f64::from(vp_px[0].max(1)), f64::from(vp_px[1].max(1)));
    let (ndc_x, ndc_y) = ((x_px / vw) * 2.0 - 1.0, 1.0 - (y_px / vh) * 2.0);
    let (origin_mm, dir) = doc.camera.screen_ray_mm(ndc_x, ndc_y, vw / vh);
    let mm_per_px = ((2.0 * doc.camera.ortho_half_height_mm()) / vh).max(1.0e-6);
    let tol_mm = (tol_px.max(1.0) * mm_per_px).max(1.0e-3);
    ray_pick_packet(doc, pkt, origin_mm, dir, tol_mm)
}

/// Closest object along the ray; a hit on an instance-array copy names the array.
pub fn ray_pick_packet(
    doc: &Document,
    pkt: &ScenePacket,
    origin_mm: [f64; 3],
    dir: [f64; 3],
    tol_mm: f64,
) -> Option<EntityId> {
    ray_pick_target(doc, pkt, origin_mm, dir, tol_mm).map(|t| t.entity)
}

/// Exact `RowSpan`-indexed Möller–Trumbore + segment/NURBS ray picker over `ScenePacket`,
/// returning the object or `(array, copy index)` hit first.
pub fn ray_pick_target(
    doc: &Document,
    pkt: &ScenePacket,
    origin_mm: [f64; 3],
    dir: [f64; 3],
    tol_mm: f64,
) -> Option<PickTarget> {
    let opts = doc.display.to_render_options();
    let clips = &opts.clip_planes[..opts.clip_count];
    let rq = RayQuery {
        o: origin_mm,
        d: dir,
        tol: tol_mm,
    };
    let pad = tol_mm.max(0.0) * 1.5;
    let has_bounds = pkt.local_bounds.len() == pkt.instances.len();
    let has_spans = pkt.row_spans.len() == pkt.instances.len();
    let mut best: Option<(f64, u32)> = None;
    let mut consider = |t: f64, hit: [f64; 3], slot: u32| {
        let unclipped = clips
            .iter()
            .all(|c| c[0] * hit[0] + c[1] * hit[1] + c[2] * hit[2] + c[3] >= 0.0);
        if unclipped && slot != 0 && best.is_none_or(|(bt, _)| t < bt) {
            best = Some((t, slot));
        }
    };

    for r in 0..pkt.instances.len() {
        let inst = &pkt.instances[r];
        if (inst.flags & FLAG_HIDDEN) != 0 || !has_spans {
            continue;
        }
        if has_bounds
            && !pkt
                .row_world_bounds(r)
                .is_some_and(|(lo, hi)| ray_hits_aabb(rq.o, rq.d, lo, hi, pad))
        {
            continue;
        }
        let wt = pkt
            .world_translations_mm
            .get(r)
            .copied()
            .unwrap_or([0.0; 3]);
        let sp = pkt.row_spans[r];
        for tri in pkt.indices[sp.indices()].as_chunks::<3>().0 {
            let (Some(v0), Some(v1), Some(v2)) = (
                pkt.vertices.get(tri[0] as usize),
                pkt.vertices.get(tri[1] as usize),
                pkt.vertices.get(tri[2] as usize),
            ) else {
                continue;
            };
            let a = to_world_mm(&inst.model, wt, v0.position);
            let b = to_world_mm(&inst.model, wt, v1.position);
            let c = to_world_mm(&inst.model, wt, v2.position);
            if let Some(t) = ray_triangle_t(rq.o, rq.d, a, b, c) {
                let hit = [0, 1, 2].map(|k| rq.o[k] + rq.d[k] * t);
                consider(t, hit, inst.entity_slot);
            }
        }
        for s in &pkt.strokes[sp.strokes()] {
            let a = to_world_mm(&inst.model, wt, s.p0);
            let b = to_world_mm(&inst.model, wt, s.p1);
            if let Some((t, hit)) = ray_segment_hit(rq.o, rq.d, a, b, rq.tol) {
                consider(t, hit, inst.entity_slot);
            }
        }
        for mk in &pkt.markers[sp.markers()] {
            let p = to_world_mm(&inst.model, wt, mk.position);
            if let Some((t, _)) = ray_segment_hit(rq.o, rq.d, p, p, rq.tol * 1.25) {
                consider(t, p, inst.entity_slot);
            }
        }
        pick_nurbs_row(pkt, sp, &inst.model, wt, rq, |t, hit| {
            consider(t, hit, inst.entity_slot);
        });
    }
    best.and_then(|(_, slot)| pkt.pick_target(slot))
}

fn pick_nurbs_row(
    pkt: &ScenePacket,
    sp: RowSpan,
    model: &[f32; 16],
    wt: [f64; 3],
    rq: RayQuery,
    mut on_hit: impl FnMut(f64, [f64; 3]),
) {
    let crv_pt = |cs: &GpuCurveSpan, k: u32, n: u32| {
        let step = (((cs.seg_count.max(1) * k) + n / 2) / n).min(cs.seg_count);
        to_world_mm(model, wt, pkt.nurbs.eval_curve_span(cs, step))
    };
    for cs in &pkt.nurbs.curves[sp.nurbs_curves()] {
        let n = cs.seg_count.clamp(1, 8);
        let mut prev = crv_pt(cs, 0, n);
        for k in 1..=n {
            let cur = crv_pt(cs, k, n);
            if let Some((t, hit)) = ray_segment_hit(rq.o, rq.d, prev, cur, rq.tol) {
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
                let su = (((ss.steps_u.max(1) * iu as u32) + 3) / 6).min(ss.steps_u);
                let sv = (((ss.steps_v.max(1) * iv as u32) + 3) / 6).min(ss.steps_v);
                *dst = to_world_mm(model, wt, pkt.nurbs.eval_surface_span(ss, su, sv).0);
            }
        }
        for iu in 0..N {
            for iv in 0..N {
                let (p00, p10, p11, p01) =
                    (g[iu][iv], g[iu + 1][iv], g[iu + 1][iv + 1], g[iu][iv + 1]);
                for (a, b, c) in [(p00, p10, p11), (p00, p11, p01)] {
                    if let Some(t) = ray_triangle_t(rq.o, rq.d, a, b, c) {
                        on_hit(t, [0, 1, 2].map(|k| rq.o[k] + rq.d[k] * t));
                    }
                }
            }
        }
    }
}

pub fn to_world_mm(m: &[f32; 16], wt: [f64; 3], p: [f32; 3]) -> [f64; 3] {
    let [x, y, z] = p.map(f64::from);
    [0, 1, 2]
        .map(|k| f64::from(m[k]) * x + f64::from(m[4 + k]) * y + f64::from(m[8 + k]) * z + wt[k])
}

pub fn ray_hits_aabb(o: [f64; 3], d: [f64; 3], lo: [f64; 3], hi: [f64; 3], pad: f64) -> bool {
    let (mut t0, mut t1) = (0.0_f64, f64::INFINITY);
    for k in 0..3 {
        let (b0, b1) = (lo[k] - pad, hi[k] + pad);
        if d[k].abs() <= 1.0e-12 {
            if o[k] < b0 || o[k] > b1 {
                return false;
            }
        } else {
            let (s0, s1) = ((b0 - o[k]) / d[k], (b1 - o[k]) / d[k]);
            (t0, t1) = (t0.max(s0.min(s1)), t1.min(s0.max(s1)));
            if t0 > t1 {
                return false;
            }
        }
    }
    t1 >= 0.0
}

fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn ray_triangle_t(
    o: [f64; 3],
    d: [f64; 3],
    a: [f64; 3],
    b: [f64; 3],
    c: [f64; 3],
) -> Option<f64> {
    let (e1, e2) = (sub3(b, a), sub3(c, a));
    let p = cross3(d, e2);
    let det = dot3(e1, p);
    if det.abs() <= 1.0e-10 {
        return None;
    }
    let inv = 1.0 / det;
    let s = sub3(o, a);
    let u = dot3(s, p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross3(s, e1);
    let (v, t) = (dot3(d, q) * inv, dot3(e2, q) * inv);
    (v >= 0.0 && u + v <= 1.0 && t > 1.0e-5).then_some(t)
}

pub fn ray_segment_hit(
    o: [f64; 3],
    d: [f64; 3],
    a: [f64; 3],
    b: [f64; 3],
    tol_mm: f64,
) -> Option<(f64, [f64; 3])> {
    let (ab, ao) = (sub3(b, a), sub3(o, a));
    let (ab2, dab) = (dot3(ab, ab), dot3(d, ab));
    let denom = ab2 - dab * dab;
    let u = if ab2 > 1.0e-10 && denom.abs() > 1.0e-10 {
        ((dot3(ao, ab) - dab * dot3(ao, d)) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let seg_pt = [a[0] + ab[0] * u, a[1] + ab[1] * u, a[2] + ab[2] * u];
    let t = dot3(sub3(seg_pt, o), d);
    let gap = sub3(seg_pt, [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t]);
    (t > 1.0e-5 && dot3(gap, gap) <= tol_mm * tol_mm).then_some((t, seg_pt))
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_rs::{BRep, Primitives};

    #[test]
    fn headless_ray_and_screen_pick_resolve_solids_holes_and_curves() {
        let (mut doc, dn) = (Document::new(), [0.0, 0.0, -1.0]);
        let hole = BRep::create_block_with_hole(240.0, 240.0, 80.0, 60.0);
        let id = doc.add_brep(hole, "Perf").unwrap();
        let cid = doc
            .add_nurbs_curve(Primitives::circle(500.0, 0.0, 0.0, 80.0), "Ring")
            .unwrap();
        let (pkt, b, _) = doc.build_scene_packet().unwrap();
        assert_eq!(
            ray_pick_packet(&doc, &pkt, [0.0, 0.0, 500.0], dn, 4.0),
            None
        );
        assert_eq!(
            ray_pick_packet(&doc, &pkt, [90.0, 0.0, 500.0], dn, 4.0),
            Some(id)
        );
        assert_eq!(
            ray_pick_packet(&doc, &pkt, [580.0, 0.0, 500.0], dn, 4.0),
            Some(cid)
        );
        doc.camera.fit_bounds(&b, 800.0 / 600.0).unwrap();
        let _ = screen_ray_pick(&doc, &pkt, 400.0, 300.0, [800, 600], 9.0);
    }
}

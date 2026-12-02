//! Viewport pointer-ray unprojection, `O(selected)` Gumball placement, `RowSpan` + AABB-culled
//! Möller–Trumbore `ScenePacket` picking (including GPU NURBS spans), and target allocation.

pub(crate) use crate::controls::{alloc_targets, compute_selection_gizmo};
use crate::packet_cull::ray_pick_nurbs_row;
use eframe::egui;
use laika_viewer_doc::Document;
use laika_viewer_mesh::FLAG_HIDDEN;
use laika_viewer_model::EntityId;
use laika_viewer_render::ScenePacket;

pub(crate) fn pointer_ray(
    doc: &Document,
    r: &egui::Rect,
    p: egui::Pos2,
    vw: f64,
    vh: f64,
) -> ([f64; 3], [f64; 3]) {
    let nx = (f64::from(p.x - r.left()) / vw) * 2.0 - 1.0;
    let ny = 1.0 - (f64::from(p.y - r.top()) / vh) * 2.0;
    doc.camera.screen_ray_mm(nx, ny, vw / vh)
}

pub(crate) fn project_world_to_viewport(
    doc: &Document,
    r: &egui::Rect,
    w_mm: [f64; 3],
) -> Option<egui::Pos2> {
    let (vw, vh) = (
        f64::from(r.width().max(1.0)),
        f64::from(r.height().max(1.0)),
    );
    let anc = doc.camera.target_mm();
    let m = doc.camera.view_proj_anchored(vw / vh, anc).map(f64::from);
    let p = [w_mm[0] - anc[0], w_mm[1] - anc[1], w_mm[2] - anc[2]];
    let c = [0, 1, 2, 3].map(|i| m[i] * p[0] + m[4 + i] * p[1] + m[8 + i] * p[2] + m[12 + i]);
    (c[3] > 1.0e-3).then(|| {
        egui::pos2(
            r.left() + ((c[0] / c[3] * 0.5 + 0.5) * vw) as f32,
            r.top() + ((0.5 - c[1] / c[3] * 0.5) * vh) as f32,
        )
    })
}

/// Exact slab test checking whether ray `(o, d)` enters `(lo - pad)..=(hi + pad)`.
pub(crate) fn ray_hits_aabb(
    o: [f64; 3],
    d: [f64; 3],
    lo: [f64; 3],
    hi: [f64; 3],
    pad: f64,
) -> bool {
    let (mut t0, mut t1) = (0.0_f64, f64::INFINITY);
    for k in 0..3 {
        let (b0, b1) = (lo[k] - pad, hi[k] + pad);
        if d[k].abs() <= 1.0e-12 {
            if o[k] < b0 || o[k] > b1 {
                return false;
            }
        } else {
            let inv = 1.0 / d[k];
            let (s0, s1) = ((b0 - o[k]) * inv, (b1 - o[k]) * inv);
            (t0, t1) = (t0.max(s0.min(s1)), t1.min(s0.max(s1)));
            if t0 > t1 {
                return false;
            }
        }
    }
    t1 >= 0.0
}

/// Exact `RowSpan`-indexed ray picker over `ScenePacket` triangles, strokes, markers, and NURBS.
pub fn ray_pick_packet(
    doc: &Document,
    pkt: &ScenePacket,
    origin: [f64; 3],
    dir: [f64; 3],
    tol_mm: f64,
) -> Option<EntityId> {
    let (sec, pad) = (doc.display.section_plane, tol_mm * 1.5);
    let has_bounds = pkt.local_bounds.len() == pkt.instances.len();
    let has_spans = pkt.row_spans.len() == pkt.instances.len();
    let mut best: Option<(f64, EntityId)> = None;
    let mut consider = |t: f64, hit: [f64; 3], slot: u32| {
        if section_ok(sec, hit)
            && best.is_none_or(|(bt, _)| t < bt)
            && let Some(eid) = EntityId::from_pick_slot(slot)
        {
            best = Some((t, eid));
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
                .is_some_and(|(lo, hi)| ray_hits_aabb(origin, dir, lo, hi, pad))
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
            if let Some(t) = ray_triangle_t(
                origin,
                dir,
                to_world(&inst.model, wt, v0.position),
                to_world(&inst.model, wt, v1.position),
                to_world(&inst.model, wt, v2.position),
            ) {
                consider(
                    t,
                    [0, 1, 2].map(|k| origin[k] + dir[k] * t),
                    inst.entity_slot,
                );
            }
        }
        for s in &pkt.strokes[sp.strokes()] {
            let (a, b) = (
                to_world(&inst.model, wt, s.p0),
                to_world(&inst.model, wt, s.p1),
            );
            if let Some((t, hit)) = ray_segment_hit(origin, dir, a, b, tol_mm) {
                consider(t, hit, inst.entity_slot);
            }
        }
        for mk in &pkt.markers[sp.markers()] {
            let p = to_world(&inst.model, wt, mk.position);
            if let Some((t, _)) = ray_segment_hit(origin, dir, p, p, tol_mm * 1.25) {
                consider(t, p, inst.entity_slot);
            }
        }
        ray_pick_nurbs_row(pkt, sp, &inst.model, wt, origin, dir, tol_mm, |t, hit| {
            consider(t, hit, inst.entity_slot)
        });
    }
    best.map(|(_, id)| id)
}

pub(crate) fn section_ok(sec: Option<[f64; 4]>, p: [f64; 3]) -> bool {
    sec.is_none_or(|s| s[0] * p[0] + s[1] * p[1] + s[2] * p[2] + s[3] >= 0.0)
}

pub(crate) fn to_world(m: &[f32; 16], wt: [f64; 3], p: [f32; 3]) -> [f64; 3] {
    let (x, y, z) = (f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
    [
        f64::from(m[0]) * x + f64::from(m[4]) * y + f64::from(m[8]) * z + wt[0],
        f64::from(m[1]) * x + f64::from(m[5]) * y + f64::from(m[9]) * z + wt[1],
        f64::from(m[2]) * x + f64::from(m[6]) * y + f64::from(m[10]) * z + wt[2],
    ]
}

pub(crate) fn ray_triangle_t(
    o: [f64; 3],
    d: [f64; 3],
    a: [f64; 3],
    b: [f64; 3],
    c: [f64; 3],
) -> Option<f64> {
    let (e1, e2) = (
        [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
        [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
    );
    let p = [
        d[1] * e2[2] - d[2] * e2[1],
        d[2] * e2[0] - d[0] * e2[2],
        d[0] * e2[1] - d[1] * e2[0],
    ];
    let det = e1[0] * p[0] + e1[1] * p[1] + e1[2] * p[2];
    if det.abs() <= 1.0e-10 {
        return None;
    }
    let inv = 1.0 / det;
    let s = [o[0] - a[0], o[1] - a[1], o[2] - a[2]];
    let u = (s[0] * p[0] + s[1] * p[1] + s[2] * p[2]) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = [
        s[1] * e1[2] - s[2] * e1[1],
        s[2] * e1[0] - s[0] * e1[2],
        s[0] * e1[1] - s[1] * e1[0],
    ];
    let v = (d[0] * q[0] + d[1] * q[1] + d[2] * q[2]) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = (e2[0] * q[0] + e2[1] * q[1] + e2[2] * q[2]) * inv;
    (t > 1.0e-5).then_some(t)
}

pub(crate) fn ray_segment_hit(
    o: [f64; 3],
    d: [f64; 3],
    a: [f64; 3],
    b: [f64; 3],
    tol_mm: f64,
) -> Option<(f64, [f64; 3])> {
    let (ab, ao) = (
        [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
        [o[0] - a[0], o[1] - a[1], o[2] - a[2]],
    );
    let ab2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
    let u = if ab2 <= 1.0e-10 {
        0.0
    } else {
        let dab = d[0] * ab[0] + d[1] * ab[1] + d[2] * ab[2];
        let denom = ab2 - dab * dab;
        if denom.abs() <= 1.0e-10 {
            0.0
        } else {
            let ao_ab = ao[0] * ab[0] + ao[1] * ab[1] + ao[2] * ab[2];
            let ao_d = ao[0] * d[0] + ao[1] * d[1] + ao[2] * d[2];
            ((ao_ab - dab * ao_d) / denom).clamp(0.0, 1.0)
        }
    };
    let seg_pt = [a[0] + ab[0] * u, a[1] + ab[1] * u, a[2] + ab[2] * u];
    let t = (seg_pt[0] - o[0]) * d[0] + (seg_pt[1] - o[1]) * d[1] + (seg_pt[2] - o[2]) * d[2];
    if t <= 1.0e-5 {
        return None;
    }
    let gap2 = (0..3)
        .map(|i| (seg_pt[i] - (o[i] + d[i] * t)).powi(2))
        .sum::<f64>();
    (gap2 <= tol_mm * tol_mm).then_some((t, seg_pt))
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_viewer_geometry::laika_rs::{BRep, Primitives};

    #[test]
    fn exact_packet_picker_sees_through_brep_hole_and_respects_section_plane() {
        let (mut doc, dn) = (Document::new(), [0.0, 0.0, -1.0]);
        let hole = BRep::create_block_with_hole(240.0, 240.0, 80.0, 60.0);
        let id = doc.add_brep(hole, "Perf").unwrap();
        let cid = doc
            .add_nurbs_curve(Primitives::circle(500.0, 0.0, 0.0, 80.0), "Ring")
            .unwrap();
        let (pkt, _, _) = doc.build_scene_packet().unwrap();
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
        doc.display.section_plane = Some([0.0, 0.0, -1.0, -100.0]);
        assert_eq!(
            ray_pick_packet(&doc, &pkt, [90.0, 0.0, 500.0], dn, 4.0),
            None
        );
    }
}

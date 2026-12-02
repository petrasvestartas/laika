//! Shared `O(1)` 8-corner screen-AABB projection, `SubTarget::Edge` highlight, `slide_plane`,
//! and coarse-on-demand GPU NURBS span evaluators for CPU Box/Lasso marquee queries.

use crate::picking::{ray_hits_aabb, ray_segment_hit, section_ok, to_world};
use eframe::egui;
use laika_viewer_doc::Document;
use laika_viewer_geometry::{CPlane, SnapCandidate, SnapKind, project_anchored_pixels};
use laika_viewer_mesh::FLAG_HIDDEN;
use laika_viewer_model::EntityId;
use laika_viewer_render::{RowSpan, ScenePacket};
use std::collections::HashSet;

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

/// `RowSpan` + AABB-culled dynamic `Near` stroke & NURBS collector used during active drags.
pub(crate) fn collect_ray_nearest(
    doc: &Document,
    pkt: &ScenePacket,
    (ro, rd): ([f64; 3], [f64; 3]),
    tol: f64,
) -> Vec<SnapCandidate> {
    let sec = doc.display.section_plane;
    let sel_set: HashSet<EntityId> = doc.selection.selected.iter().copied().collect();
    let (has_b, has_spans) = (
        pkt.local_bounds.len() == pkt.instances.len(),
        pkt.row_spans.len() == pkt.instances.len(),
    );
    let mut out = Vec::new();
    for r in 0..pkt.instances.len() {
        let inst = &pkt.instances[r];
        if (inst.flags & FLAG_HIDDEN) != 0
            || !has_spans
            || !EntityId::from_pick_slot(inst.entity_slot).is_some_and(|id| !sel_set.contains(&id))
        {
            continue;
        }
        if has_b
            && !pkt
                .row_world_bounds(r)
                .is_some_and(|(lo, hi)| ray_hits_aabb(ro, rd, lo, hi, tol * 1.5))
        {
            continue;
        }
        let (wt, sp) = (
            pkt.world_translations_mm
                .get(r)
                .copied()
                .unwrap_or([0.0; 3]),
            pkt.row_spans[r],
        );
        let mut try_seg = |a: [f64; 3], b: [f64; 3]| {
            if let Some((_, p)) = ray_segment_hit(ro, rd, a, b, tol)
                && section_ok(sec, p)
            {
                out.push(SnapCandidate {
                    kind: SnapKind::Nearest,
                    point_mm: p,
                });
            }
        };
        for s in &pkt.strokes[sp.strokes()] {
            try_seg(
                to_world(&inst.model, wt, s.p0),
                to_world(&inst.model, wt, s.p1),
            );
        }
        for cs in &pkt.nurbs.curves[sp.nurbs_curves()] {
            let n = cs.seg_count.clamp(1, 8);
            let mut prev = to_world(&inst.model, wt, pkt.nurbs.eval_curve_span(cs, 0));
            for k in 1..=n {
                let cur = to_world(&inst.model, wt, crv_pt(pkt, cs, k, n));
                try_seg(prev, cur);
                prev = cur;
            }
        }
    }
    out
}

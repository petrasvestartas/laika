//! Hover state cleanup, harvested hover-pick applier, drag-only 6-tier `OSnap` candidate
//! collector, `RowSpan` + AABB-culled dynamic `Near` stroke collector, and `OSnap` badge painter.

use crate::controls::is_selectable;
pub(crate) use crate::packet_cull::slide_plane;
use crate::picking::{ray_hits_aabb, ray_segment_hit, section_ok, to_world};
use eframe::egui;
use laika_viewer_doc::Document;
use laika_viewer_geometry::{SnapCandidate, SnapKind};
use laika_viewer_mesh::FLAG_HIDDEN;
use laika_viewer_model::EntityId;
use laika_viewer_render::{PickHit, RenderDevice, SceneGpu, ScenePacket};
use std::collections::HashSet;

/// Viewport hover-clear state and active-drag `OSnap` indicator slot.
#[derive(Clone, Debug, Default)]
pub struct HoverState {
    pub active_osnap: Option<(egui::Pos2, SnapKind)>,
}

impl HoverState {
    pub fn clear(
        &mut self,
        doc: &mut Document,
        pkt: &mut ScenePacket,
        rd: &RenderDevice,
        gpu: &SceneGpu,
    ) {
        self.active_osnap = None;
        if doc.selection.hovered.take().is_some() {
            doc.refresh_packet_flags(pkt);
            gpu.write_instances(rd, &pkt.instances);
        }
    }
}

/// Apply a harvested GPU hover pick to `doc.selection.hovered` and update `InstanceRow` flags.
pub fn apply_harvested_hover(
    doc: &mut Document,
    pkt: &mut ScenePacket,
    rd: &RenderDevice,
    gpu: &SceneGpu,
    hit: Option<PickHit>,
) -> bool {
    let next = hit
        .map(|h| h.entity)
        .filter(|&id| !doc.selection.contains(id) && is_selectable(doc, id));
    if next == doc.selection.hovered {
        return false;
    }
    doc.selection.hovered = next;
    doc.refresh_packet_flags(pkt);
    gpu.write_instances(rd, &pkt.instances);
    true
}

/// Collect `End`, `Vtx`, `Mid`, `Cen`, and dynamic `Near` snap points from visible `ScenePacket` rows.
pub(crate) fn collect_packet_snaps(
    doc: &Document,
    pkt: &ScenePacket,
    exclude_sel: bool,
    ray: Option<([f64; 3], [f64; 3])>,
    tol_mm: f64,
) -> Vec<SnapCandidate> {
    let sec = doc.display.section_plane;
    let sel_set: HashSet<EntityId> = if exclude_sel {
        doc.selection.selected.iter().copied().collect()
    } else {
        HashSet::new()
    };
    let (mut out, has_spans) = (
        Vec::with_capacity(512),
        pkt.row_spans.len() == pkt.instances.len(),
    );
    fn push(out: &mut Vec<SnapCandidate>, sec: Option<[f64; 4]>, kind: SnapKind, p: [f64; 3]) {
        if section_ok(sec, p) && out.len() < 4_096 {
            out.push(SnapCandidate { kind, point_mm: p });
        }
    }
    for r in 0..pkt.instances.len() {
        let inst = &pkt.instances[r];
        let ok = (inst.flags & FLAG_HIDDEN) == 0
            && EntityId::from_pick_slot(inst.entity_slot).is_some_and(|id| !sel_set.contains(&id));
        if !ok {
            continue;
        }
        let wt = pkt
            .world_translations_mm
            .get(r)
            .copied()
            .unwrap_or([0.0; 3]);
        push(&mut out, sec, SnapKind::Center, wt);
        if !has_spans || out.len() >= 4_096 {
            continue;
        }
        let sp = pkt.row_spans[r];
        for s in pkt.strokes[sp.strokes()].iter().take(64) {
            let (a, b) = (
                to_world(&inst.model, wt, s.p0),
                to_world(&inst.model, wt, s.p1),
            );
            push(&mut out, sec, SnapKind::Endpoint, a);
            push(&mut out, sec, SnapKind::Endpoint, b);
            push(
                &mut out,
                sec,
                SnapKind::Midpoint,
                [0, 1, 2].map(|k| 0.5 * (a[k] + b[k])),
            );
            if let Some((ro, rd)) = ray
                && let Some((_, near_pt)) = ray_segment_hit(ro, rd, a, b, tol_mm)
            {
                push(&mut out, sec, SnapKind::Nearest, near_pt);
            }
        }
        for cs in pkt.nurbs.curves[sp.nurbs_curves()].iter().take(32) {
            let n = cs.seg_count.max(1);
            for (k, st) in [
                (SnapKind::Endpoint, 0),
                (SnapKind::Midpoint, n / 2),
                (SnapKind::Endpoint, n),
            ] {
                let p = to_world(&inst.model, wt, pkt.nurbs.eval_curve_span(cs, st));
                push(&mut out, sec, k, p);
            }
        }
        let v_slice = &pkt.vertices[sp.vertices()];
        for v in v_slice.iter().step_by((v_slice.len() / 64).max(1)) {
            push(
                &mut out,
                sec,
                SnapKind::Vertex,
                to_world(&inst.model, wt, v.position),
            );
        }
        for mk in pkt.markers[sp.markers()].iter().take(64) {
            push(
                &mut out,
                sec,
                SnapKind::Vertex,
                to_world(&inst.model, wt, mk.position),
            );
        }
    }
    out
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
                let st = ((cs.seg_count.max(1) * k) + n / 2) / n;
                let cur = to_world(&inst.model, wt, pkt.nurbs.eval_curve_span(cs, st));
                try_seg(prev, cur);
                prev = cur;
            }
        }
    }
    out
}

/// Paint a crisp CAD `OSnap` square marker and square white badge (`End`, `Mid`, `Cen`, `Vtx`, `Near`, `Grid`).
pub fn paint_osnap_badge(painter: &egui::Painter, at: egui::Pos2, kind: SnapKind) {
    let sq = egui::Rect::from_center_size(at, egui::vec2(9.0, 9.0));
    let (amber, mid) = (
        egui::Color32::from_rgb(224, 128, 12),
        egui::StrokeKind::Middle,
    );
    painter.rect_stroke(
        sq,
        0.0,
        egui::Stroke::new(3.0_f32, egui::Color32::WHITE),
        mid,
    );
    painter.rect_stroke(sq, 0.0, egui::Stroke::new(1.6_f32, amber), mid);
    painter.circle_filled(at, 1.8, amber);

    let ink = egui::Color32::from_rgb(22, 24, 26);
    let font = egui::FontId::proportional(12.5);
    let galley = painter.layout_no_wrap(kind.badge_label().into(), font, ink);
    let (w, h) = (galley.size().x + 10.0, galley.size().y + 5.0);
    let tag =
        egui::Rect::from_center_size(at + egui::vec2(10.0 + w * 0.5, -14.0), egui::vec2(w, h));
    painter.rect(
        tag,
        0.0,
        egui::Color32::WHITE,
        egui::Stroke::new(1.0_f32, ink),
        egui::StrokeKind::Inside,
    );
    painter.galley(tag.center() - galley.size() * 0.5, galley, ink);
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_viewer_geometry::laika_rs::{Line, Point};

    #[test]
    fn drag_only_osnap_collects_unselected_targets_and_ray_nearest() {
        assert!(HoverState::default().active_osnap.is_none());
        let mut doc = Document::new();
        let _r = doc.add_line(
            Line::from_points(&Point::new(0.0, 0.0, 0.0), &Point::new(100.0, 0.0, 0.0)),
            "ref",
        );
        let sel_id = doc.add_line(
            Line::from_points(&Point::new(0.0, 200.0, 0.0), &Point::new(100.0, 200.0, 0.0)),
            "sel",
        );
        doc.selection.select_single(sel_id, None);
        let (pkt, _, _) = doc.build_scene_packet().unwrap();
        let snaps = collect_packet_snaps(&doc, &pkt, true, None, 0.0);
        assert!(snaps.iter().any(|c| c.kind == SnapKind::Endpoint));
        assert!(snaps.iter().any(|c| c.kind == SnapKind::Midpoint));
        assert!(snaps.iter().all(|c| (c.point_mm[1] - 200.0).abs() > 1.0));
        let near = collect_ray_nearest(&doc, &pkt, ([30.0, 0.0, 100.0], [0.0, 0.0, -1.0]), 5.0);
        assert!(
            near.iter()
                .any(|c| c.kind == SnapKind::Nearest && (c.point_mm[0] - 30.0).abs() < 1.0e-3)
        );
        assert_eq!(
            slide_plane(&doc, [10.0, 20.0, 30.0]).origin_mm,
            [10.0, 20.0, 30.0]
        );
    }
}

//! Hover state cleanup, harvested hover-pick applier, drag-only 6-tier `OSnap` candidate
//! collector, AABB-culled dynamic `Near` stroke collector, and `OSnap` badge painter.

use crate::controls::is_selectable;
use crate::picking::{ray_hits_aabb, ray_segment_hit, section_ok, to_world};
use eframe::egui;
use laika_viewer_doc::Document;
use laika_viewer_geometry::{CPlane, SnapCandidate, SnapKind};
use laika_viewer_mesh::FLAG_HIDDEN;
use laika_viewer_model::EntityId;
use laika_viewer_render::{PickHit, RenderDevice, SceneGpu, ScenePacket};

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
    let mut out = Vec::with_capacity(512);
    let row_ok = |r: usize| -> bool {
        pkt.instances.get(r).is_some_and(|i| {
            (i.flags & FLAG_HIDDEN) == 0
                && EntityId::from_pick_slot(i.entity_slot)
                    .is_some_and(|id| !(exclude_sel && doc.selection.contains(id)))
        })
    };
    let mut push = |kind: SnapKind, p: [f64; 3]| {
        if section_ok(sec, p) && out.len() < 4_096 {
            out.push(SnapCandidate { kind, point_mm: p });
        }
    };
    for (r, &wt) in pkt.world_translations_mm.iter().enumerate() {
        if row_ok(r) {
            push(SnapKind::Center, wt);
        }
    }
    for s in pkt.strokes.iter().take(2_048) {
        let r = s.object_row as usize;
        if row_ok(r) {
            let (m, wt) = (&pkt.instances[r].model, pkt.world_translations_mm[r]);
            let (a, b) = (to_world(m, wt, s.p0), to_world(m, wt, s.p1));
            push(SnapKind::Endpoint, a);
            push(SnapKind::Endpoint, b);
            push(
                SnapKind::Midpoint,
                [
                    0.5 * (a[0] + b[0]),
                    0.5 * (a[1] + b[1]),
                    0.5 * (a[2] + b[2]),
                ],
            );
            if let Some((ro, rd)) = ray
                && let Some((_, near_pt)) = ray_segment_hit(ro, rd, a, b, tol_mm)
            {
                push(SnapKind::Nearest, near_pt);
            }
        }
    }
    let step = (pkt.vertices.len() / 1_024).max(1);
    let v_it = pkt
        .vertices
        .iter()
        .step_by(step)
        .map(|v| (v.object_row as usize, v.position));
    let m_it = pkt
        .markers
        .iter()
        .take(512)
        .map(|m| (m.object_row as usize, m.position));
    for (r, pos) in v_it.chain(m_it) {
        if row_ok(r) {
            push(
                SnapKind::Vertex,
                to_world(&pkt.instances[r].model, pkt.world_translations_mm[r], pos),
            );
        }
    }
    out
}

/// AABB-culled dynamic `Near` stroke collector used during active `ObjectDragState` drags.
pub(crate) fn collect_ray_nearest(
    doc: &Document,
    pkt: &ScenePacket,
    (ro, rd): ([f64; 3], [f64; 3]),
    tol: f64,
) -> Vec<SnapCandidate> {
    let sec = doc.display.section_plane;
    let has_b = pkt.local_bounds.len() == pkt.instances.len();
    let row_ok: Vec<bool> = (0..pkt.instances.len())
        .map(|r| {
            let i = &pkt.instances[r];
            (i.flags & FLAG_HIDDEN) == 0
                && EntityId::from_pick_slot(i.entity_slot)
                    .is_some_and(|id| !doc.selection.contains(id))
                && (!has_b
                    || pkt
                        .row_world_bounds(r)
                        .is_some_and(|(lo, hi)| ray_hits_aabb(ro, rd, lo, hi, tol * 1.5)))
        })
        .collect();
    let mut out = Vec::new();
    for s in pkt.strokes.iter().take(2_048) {
        let r = s.object_row as usize;
        if row_ok.get(r).copied().unwrap_or(false) {
            let (m, wt) = (&pkt.instances[r].model, pkt.world_translations_mm[r]);
            if let Some((_, p)) =
                ray_segment_hit(ro, rd, to_world(m, wt, s.p0), to_world(m, wt, s.p1), tol)
                && section_ok(sec, p)
            {
                out.push(SnapCandidate {
                    kind: SnapKind::Nearest,
                    point_mm: p,
                });
            }
        }
    }
    out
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
        let _ref_id = doc.add_line(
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

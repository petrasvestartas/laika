//! Hover state cleanup, harvested hover-pick applier, screen-AABB-culled 6-tier `OSnap`
//! candidate collector, `RowSpan` dynamic `Near` collector, and `OSnap` badge painter.

use crate::controls::is_selectable;
use crate::packet_cull::project_row_screen_aabb;
pub(crate) use crate::packet_cull::{collect_ray_nearest, slide_plane};
use crate::picking::{ray_segment_hit, section_ok, to_world};
use eframe::egui;
use laika_viewer_doc::Document;
use laika_viewer_geometry::{SnapCandidate, SnapKind};
use laika_viewer_mesh::FLAG_HIDDEN;
use laika_viewer_model::{CopyRef, EntityId};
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
        if let Some(id) = doc.selection.hovered.take() {
            let rows = doc.refresh_packet_flags(pkt, &[id]);
            gpu.write_instance_rows(rd, &pkt.instances, &rows);
        }
    }
}

/// Apply a harvested GPU hover pick to `doc.selection.hovered` and rewrite the two rows it changes.
pub fn apply_harvested_hover(
    doc: &mut Document,
    pkt: &mut ScenePacket,
    rd: &RenderDevice,
    gpu: &SceneGpu,
    hit: Option<PickHit>,
) -> bool {
    let hit = hit.filter(|h| !doc.selection.contains(h.entity) && is_selectable(doc, h.entity));
    let (mut next, mut next_copy) = (None, None);
    if let Some(h) = hit {
        let entity = h.entity;
        if let Some(index) = h.index {
            let copy = CopyRef { entity, index };
            if !doc.selection.contains_copy(copy) {
                next_copy = Some(copy);
            }
        } else {
            next = Some(entity);
        }
    }
    let sel = &mut doc.selection;
    if next == sel.hovered && next_copy == sel.hovered_copy {
        return false;
    }
    let prev = std::mem::replace(&mut sel.hovered, next);
    let prev_copy = std::mem::replace(&mut sel.hovered_copy, next_copy);
    let ids: Vec<EntityId> = prev.into_iter().chain(next).collect();
    let copies: Vec<CopyRef> = prev_copy.into_iter().chain(next_copy).collect();
    let mut rows = doc.refresh_packet_flags(pkt, &ids);
    rows.extend(doc.refresh_copy_flags(pkt, &copies));
    gpu.write_instance_rows(rd, &pkt.instances, &rows);
    true
}

/// Collect `End`, `Vtx`, `Mid`, `Cen`, and dynamic `Near` snap points from on-screen `ScenePacket` rows.
pub(crate) fn collect_packet_snaps(
    doc: &Document,
    pkt: &ScenePacket,
    exclude_sel: bool,
    vp_px: Option<[f64; 2]>,
    ray: Option<([f64; 3], [f64; 3])>,
    tol_mm: f64,
) -> Vec<SnapCandidate> {
    let sec = doc.display.section_plane;
    let sel_set: HashSet<EntityId> = if exclude_sel {
        doc.selection.selected.iter().copied().collect()
    } else {
        HashSet::new()
    };
    let has_spans = pkt.row_spans.len() == pkt.instances.len();
    let has_bounds = pkt.local_bounds.len() == pkt.instances.len();
    let mut view_cull = None;
    if has_bounds && let Some([vw, vh]) = vp_px {
        let anchor = doc.camera.target_mm();
        let mvp = doc.camera.view_proj_anchored(vw / vh.max(1.0), anchor);
        view_cull = Some((anchor, mvp, vw, vh));
    }
    let mut out = Vec::with_capacity(512);
    fn push(out: &mut Vec<SnapCandidate>, sec: Option<[f64; 4]>, kind: SnapKind, p: [f64; 3]) {
        if section_ok(sec, p) && out.len() < 4_096 {
            out.push(SnapCandidate { kind, point_mm: p });
        }
    }
    for r in 0..pkt.instances.len() {
        let inst = &pkt.instances[r];
        let ok = (inst.flags & FLAG_HIDDEN) == 0
            && (pkt.pick_target(inst.entity_slot)).is_some_and(|t| !sel_set.contains(&t.entity));
        if !ok {
            continue;
        }
        if let Some((ref anchor, ref mvp, vw, vh)) = view_cull {
            let pad = 48.0;
            let Some((lo, hi)) = project_row_screen_aabb(pkt, r, *anchor, mvp, vw, vh) else {
                continue;
            };
            let x_on_screen = hi[0] >= -pad && lo[0] <= vw + pad;
            let y_on_screen = hi[1] >= -pad && lo[1] <= vh + pad;
            if !x_on_screen || !y_on_screen {
                continue;
            }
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
        let step = (pkt.row_points(r).count() / 64).max(1);
        for p in pkt.row_points(r).step_by(step) {
            push(
                &mut out,
                sec,
                SnapKind::Vertex,
                to_world(&inst.model, wt, p),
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
    let font = egui::FontId::proportional(crate::theme::TEXT_PX);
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
    fn drag_only_osnap_collects_unselected_targets_and_culls_offscreen_rows() {
        assert!(HoverState::default().active_osnap.is_none());
        let mut doc = Document::new();
        for i in 0..40 {
            let x = 50_000.0 + f64::from(i) * 500.0;
            doc.add_brep(
                laika_viewer_geometry::laika_rs::BRep::create_box(50.0, 50.0, 50.0),
                "far",
            )
            .map(|id| {
                doc.transform_entities(
                    &[id],
                    &laika_viewer_geometry::laika_rs::Xform::translation(x, 0.0, 0.0),
                )
            })
            .unwrap();
        }
        let _r = doc.add_line(
            Line::from_points(&Point::new(0.0, 0.0, 0.0), &Point::new(100.0, 0.0, 0.0)),
            "ref",
        );
        let sel_id = doc.add_line(
            Line::from_points(&Point::new(0.0, 200.0, 0.0), &Point::new(100.0, 200.0, 0.0)),
            "sel",
        );
        doc.selection.select_single(sel_id, None);
        doc.camera.target_m = [0.05, 0.0, 0.0];
        doc.camera.distance_m = 0.6;
        let (pkt, _, _) = doc.build_scene_packet().unwrap();
        let snaps = collect_packet_snaps(&doc, &pkt, true, Some([800.0, 600.0]), None, 0.0);
        assert!(
            snaps
                .iter()
                .any(|c| c.kind == SnapKind::Endpoint && (c.point_mm[0] - 100.0).abs() < 1e-3)
        );
        assert!(snaps.iter().all(|c| (c.point_mm[1] - 200.0).abs() > 1.0));
        let near = collect_ray_nearest(&doc, &pkt, ([30.0, 0.0, 100.0], [0.0, 0.0, -1.0]), 5.0);
        assert!(
            near.iter()
                .any(|c| c.kind == SnapKind::Nearest && (c.point_mm[0] - 30.0).abs() < 1.0e-3)
        );
    }
}

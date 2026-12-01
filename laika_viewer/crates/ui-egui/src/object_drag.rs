//! Direct selected-object translation along `CPlane`, `F10` / `Controls` control-point
//! dragging, single-step undo recording on release, and live 6-tier `OSnap` badge tracking.

use crate::controls::{paint_control_net, pick_control_point};
use crate::hover::{collect_packet_snaps, paint_osnap_badge};
use crate::picking::{pointer_ray, ray_pick_packet};
use eframe::egui::{self, PointerButton};
use laika_viewer_doc::{ControlId, Document, SelectionMode, SubTarget};
use laika_viewer_geometry::laika_rs::Xform;
use laika_viewer_geometry::{CPlane, SnapCandidate, SnapKind, project_anchored_pixels, snap_point};
use laika_viewer_model::EntityId;
use laika_viewer_render::ScenePacket;

struct MovingObjects {
    initials: Vec<(EntityId, String, Xform)>,
    base_mm: [f64; 3],
    target_mm: [f64; 3],
    plane: CPlane,
    snaps: Vec<SnapCandidate>,
}

struct MovingControl {
    entity: EntityId,
    ctrl: ControlId,
    plane: CPlane,
    snaps: Vec<SnapCandidate>,
    undo_saved: bool,
}

/// Viewport direct-drag state for selected objects and `F10` control points.
#[derive(Default)]
pub struct ObjectDragState {
    moving: Option<MovingObjects>,
    control: Option<MovingControl>,
    pub active_snap: Option<(egui::Pos2, SnapKind)>,
}

impl ObjectDragState {
    pub fn is_active(&self) -> bool {
        self.moving.is_some() || self.control.is_some()
    }

    pub fn cancel(&mut self, doc: &mut Document) {
        if let Some(m) = self.moving.take() {
            for (_, guid, xf) in m.initials {
                doc.session.set_xform(&guid, xf);
            }
            doc.bump_revision();
        }
        (self.control, self.active_snap) = (None, None);
    }

    pub fn handle_active(
        &mut self,
        resp: &egui::Response,
        vp: egui::Rect,
        doc: &mut Document,
        pkt: &ScenePacket,
    ) -> Option<String> {
        if resp.dragged_by(PointerButton::Primary)
            && let Some(pos) = resp.interact_pointer_pos()
        {
            self.drag(pos, vp, doc, pkt);
        }
        resp.drag_stopped().then(|| self.end(doc)).flatten()
    }

    /// Try starting a `Controls` grip drag or a direct selected-object drag at `pos`.
    pub fn try_start(
        &mut self,
        pos: egui::Pos2,
        vp: egui::Rect,
        doc: &mut Document,
        pkt: &ScenePacket,
    ) -> bool {
        let vw = f64::from(vp.width().max(1.0));
        let vh = f64::from(vp.height().max(1.0));
        if doc.selection.mode == SelectionMode::Controls
            && let Some((entity, ctrl, w_mm)) = pick_control_point(doc, vp, pos, 10.0)
        {
            doc.selection.select_sub(entity, SubTarget::Control(ctrl));
            let plane = slide_plane(doc, w_mm);
            let snaps = collect_packet_snaps(doc, pkt, true, None, 0.0);
            self.control = Some(MovingControl { entity, ctrl, plane, snaps, undo_saved: false });
            return true;
        }
        if doc.selection.selected.is_empty() || doc.selection.mode != SelectionMode::Object {
            return false;
        }
        let ray = pointer_ray(doc, &vp, pos, vw, vh, vw / vh);
        let tol_mm = ((2.0 * doc.camera.ortho_half_height_mm()) / vh) * 9.0;
        if !ray_pick_packet(doc, pkt, ray.0, ray.1, tol_mm).is_some_and(|id| doc.selection.contains(id))
        {
            return false;
        }
        let initials: Vec<_> = doc
            .selection
            .selected
            .iter()
            .filter_map(|&id| {
                let rec = doc.record(id).filter(|r| !doc.is_layer_locked(r.layer))?;
                Some((id, rec.guid.clone(), doc.session.xform(&rec.guid)))
            })
            .collect();
        let c = doc.selection_or_scene_bounds().center();
        let Some(base_mm) = (!initials.is_empty())
            .then(|| slide_plane(doc, [c[0], c[1], c[2]]).intersect_ray(ray.0, ray.1))
            .flatten()
        else {
            return false;
        };
        let (plane, snaps) = (slide_plane(doc, base_mm), collect_packet_snaps(doc, pkt, true, None, 0.0));
        self.moving = Some(MovingObjects { initials, base_mm, target_mm: base_mm, plane, snaps });
        true
    }

    pub fn drag(&mut self, pos: egui::Pos2, vp: egui::Rect, doc: &mut Document, pkt: &ScenePacket) -> bool {
        let vw = f64::from(vp.width().max(1.0));
        let vh = f64::from(vp.height().max(1.0));
        let ray = pointer_ray(doc, &vp, pos, vw, vh, vw / vh);
        let cur = [f64::from(pos.x - vp.left()), f64::from(pos.y - vp.top())];
        let tol_mm = ((2.0 * doc.camera.ortho_half_height_mm()) / vh) * doc.snap.aperture_px;

        if let Some(c) = &mut self.control {
            let (Some(tgt), snap) = resolve_target(doc, pkt, vp, cur, [vw, vh], ray, tol_mm, &c.plane, &c.snaps)
            else {
                return false;
            };
            if !c.undo_saved {
                doc.snapshot_for_undo();
                c.undo_saved = true;
            }
            let (eid, cid) = (c.entity, c.ctrl);
            self.active_snap = snap;
            return doc.move_control_point(eid, cid, tgt);
        }
        let Some(m) = &mut self.moving else { return false };
        let (Some(tgt), snap) = resolve_target(doc, pkt, vp, cur, [vw, vh], ray, tol_mm, &m.plane, &m.snaps)
        else {
            return false;
        };
        m.target_mm = tgt;
        let d = Xform::translation(tgt[0] - m.base_mm[0], tgt[1] - m.base_mm[1], tgt[2] - m.base_mm[2]);
        for (_, guid, init_xf) in &m.initials {
            doc.session.set_xform(guid, &d * init_xf);
        }
        self.active_snap = snap;
        doc.bump_revision();
        true
    }

    /// Commit the drag on button release, recording **1** undo snapshot for the entire drag.
    pub fn end(&mut self, doc: &mut Document) -> Option<String> {
        self.active_snap = None;
        if self.control.take().is_some() {
            return Some("Moved control point".into());
        }
        let m = self.moving.take()?;
        let (dx, dy, dz) = (
            m.target_mm[0] - m.base_mm[0],
            m.target_mm[1] - m.base_mm[1],
            m.target_mm[2] - m.base_mm[2],
        );
        for (_, guid, init_xf) in &m.initials {
            doc.session.set_xform(guid, init_xf.clone());
        }
        if dx.abs() + dy.abs() + dz.abs() <= 1.0e-6 {
            doc.bump_revision();
            return None;
        }
        doc.snapshot_for_undo();
        let ids: Vec<EntityId> = m.initials.iter().map(|(id, _, _)| *id).collect();
        let moved = doc.transform_entities(&ids, &Xform::translation(dx, dy, dz));
        Some(format!("Dragged {moved} object(s) by [{dx:.1}, {dy:.1}, {dz:.1}] mm"))
    }

    /// Paint `F10` control polygon/grips and the active drag `OSnap` badge.
    pub fn paint(&self, painter: &egui::Painter, doc: &Document, vp: egui::Rect) {
        paint_control_net(painter, doc, vp);
        if let Some((at, kind)) = self.active_snap {
            paint_osnap_badge(painter, at, kind);
        }
    }
}

fn slide_plane(doc: &Document, origin_mm: [f64; 3]) -> CPlane {
    let (_, _, fwd) = doc.camera.basis();
    let z = doc.cplane.z_axis;
    if (fwd[0] * z[0] + fwd[1] * z[1] + fwd[2] * z[2]).abs() >= 0.18 {
        CPlane { origin_mm, ..doc.cplane.clone() }
    } else if fwd[1].abs() >= fwd[0].abs() {
        CPlane { origin_mm, ..CPlane::world_xz() }
    } else {
        CPlane { origin_mm, ..CPlane::world_yz() }
    }
}

#[allow(clippy::too_many_arguments)]
fn resolve_target(
    doc: &Document,
    pkt: &ScenePacket,
    vp_rect: egui::Rect,
    cur: [f64; 2],
    vp: [f64; 2],
    ray: ([f64; 3], [f64; 3]),
    tol: f64,
    plane: &CPlane,
    snaps: &[SnapCandidate],
) -> (Option<[f64; 3]>, Option<(egui::Pos2, SnapKind)>) {
    if !doc.snap.enabled {
        return (plane.intersect_ray(ray.0, ray.1), None);
    }
    let mut cands = snaps.to_vec();
    let dyn_near = collect_packet_snaps(doc, pkt, true, Some(ray), tol);
    cands.extend(dyn_near.into_iter().filter(|c| c.kind == SnapKind::Nearest));
    let Some(hit) = snap_point(cur, vp, &doc.camera, plane, doc.snap, &cands) else {
        return (plane.intersect_ray(ray.0, ray.1), None);
    };
    let show = hit.kind != SnapKind::Nearest
        || cands.iter().any(|c| c.kind == SnapKind::Nearest && c.point_mm == hit.point_mm);
    let anc = doc.camera.target_mm();
    let mvp = doc.camera.view_proj_anchored(vp[0] / vp[1], anc);
    let badge = show
        .then(|| project_anchored_pixels(hit.point_mm, anc, &mvp, vp[0], vp[1]))
        .flatten()
        .map(|s| (egui::pos2(vp_rect.left() + s[0] as f32, vp_rect.top() + s[1] as f32), hit.kind));
    (Some(hit.point_mm), badge)
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_viewer_geometry::StandardView;
    use laika_viewer_geometry::laika_rs::BRep;

    #[test]
    fn direct_object_drag_translates_along_cplane_and_records_single_undo_step() {
        let mut doc = Document::new();
        doc.camera.set_standard_view(StandardView::Top);
        (doc.camera.orthographic, doc.camera.target_m, doc.camera.distance_m) = (true, [0.0; 3], 1.0);
        let id = doc.add_brep(BRep::create_box(100.0, 100.0, 100.0), "Box").unwrap();
        doc.selection.select_single(id, None);
        let (pkt, _, _) = doc.build_scene_packet().unwrap();
        let vp = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let mut drag = ObjectDragState::default();
        assert!(drag.try_start(egui::pos2(400.0, 300.0), vp, &mut doc, &pkt));
        assert!(drag.drag(egui::pos2(450.0, 300.0), vp, &mut doc, &pkt));
        assert!(drag.drag(egui::pos2(500.0, 300.0), vp, &mut doc, &pkt));
        assert!(drag.end(&mut doc).is_some());
        assert!(doc.undo().unwrap() && !doc.undo().unwrap());
    }
}

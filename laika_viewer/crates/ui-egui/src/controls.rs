//! Sub-object click routing (`Edge`, `Face`, `Controls`), `F10` control-polygon overlay
//! and hit-testing, and Gumball translation-axis drag state (`GizmoDragState`).

use crate::picking::pointer_ray;
use crate::state::UiState;
use eframe::egui::{self, PointerButton};
use laika_viewer_doc::{ControlId, Document, SelectionMode, SubTarget};
use laika_viewer_geometry::{Gizmo, GizmoHandle, project_anchored_pixels};
use laika_viewer_model::EntityId;
use laika_viewer_render::{PickFilter, PickHit};

/// Stateful Gumball translation-handle drag controller (`1` undo snapshot per drag).
#[derive(Clone, Debug, Default)]
pub struct GizmoDragState {
    start_ray: Option<([f64; 3], [f64; 3])>,
    undo_saved: bool,
}

impl GizmoDragState {
    pub fn cancel(&mut self, state: &mut UiState) {
        state.active_gizmo_handle = None;
        (self.start_ray, self.undo_saved) = (None, false);
    }

    pub fn handle(
        &mut self,
        rect: egui::Rect,
        resp: &egui::Response,
        mods: egui::Modifiers,
        doc: &mut Document,
        state: &mut UiState,
        gizmo: Option<&Gizmo>,
    ) -> bool {
        let vw = f64::from(rect.width().max(1.0));
        let vh = f64::from(rect.height().max(1.0));
        let aspect = vw / vh;
        let plain = !mods.alt && !mods.ctrl && !mods.command && !mods.shift;

        if resp.drag_started_by(PointerButton::Primary)
            && plain
            && !doc.selection.lasso_armed
            && let (Some(g), Some(pos)) = (gizmo, resp.interact_pointer_pos())
        {
            let ray = pointer_ray(doc, &rect, pos, vw, vh, aspect);
            if let Some(h) = g.hit_translate_axis(ray.0, ray.1, &doc.camera, vh) {
                state.active_gizmo_handle = Some(h);
                (self.start_ray, self.undo_saved) = (Some(ray), false);
                return true;
            }
        }
        if resp.dragged_by(PointerButton::Primary)
            && let Some(GizmoHandle::Translate(axis)) = state.active_gizmo_handle
            && let (Some(g), Some(prev), Some(pos)) =
                (gizmo, self.start_ray, resp.interact_pointer_pos())
        {
            let curr = pointer_ray(doc, &rect, pos, vw, vh, aspect);
            if let Some(xf) = g.axis_drag_translation(axis, prev, curr) {
                if !self.undo_saved {
                    doc.snapshot_for_undo();
                    self.undo_saved = true;
                }
                let sel = doc.selection.selected.clone();
                doc.transform_entities(&sel, &xf);
                self.start_ray = Some(curr);
            }
            return true;
        }
        if resp.drag_stopped() && state.active_gizmo_handle.take().is_some() {
            (self.start_ray, self.undo_saved) = (None, false);
            return true;
        }
        false
    }
}

pub(crate) fn is_selectable(doc: &Document, id: EntityId) -> bool {
    doc.record(id).is_some_and(|r| {
        r.visible && doc.is_layer_visible(r.layer) && !doc.is_layer_locked(r.layer)
    })
}

/// Resolve the `PickFilter` for a viewport click from `SelectionMode` and modifiers.
pub fn effective_pick_filter(mode: SelectionMode, shift: bool, ctrl: bool) -> PickFilter {
    if (ctrl && shift) || (mode == SelectionMode::Face && !ctrl) {
        PickFilter::Faces
    } else if ctrl || mode == SelectionMode::Edge {
        PickFilter::Edges
    } else {
        PickFilter::Any
    }
}

/// Apply a completed `Rg32Uint` click pick (`Object`, `Edge`, `Face`, or `Controls`).
pub fn apply_click_pick(
    doc: &mut Document,
    vp: egui::Rect,
    click_pos: Option<egui::Pos2>,
    hit: Option<PickHit>,
    filter: PickFilter,
    shift: bool,
    ctrl: bool,
) -> Option<String> {
    let hit = hit.filter(|h| is_selectable(doc, h.entity));
    if doc.selection.mode == SelectionMode::Controls && !ctrl {
        if let Some((eid, cid, _)) = click_pos.and_then(|p| pick_control_point(doc, vp, p, 10.0)) {
            doc.selection.select_sub(eid, SubTarget::Control(cid));
            return Some(format!("Selected control {cid:?} on #{}", eid.0));
        }
        if let Some(h) = hit {
            doc.selection.select_single(h.entity, None);
            return Some(format!("Controls enabled on #{}", h.entity.0));
        }
        doc.selection.sub_target = None;
        return None;
    }
    match filter {
        PickFilter::Edges => hit.map(|h| {
            doc.selection.select_sub(h.entity, SubTarget::Edge(h.sub_id));
            format!("Selected Edge #{} on #{}", h.sub_id, h.entity.0)
        }),
        PickFilter::Faces => hit.map(|h| {
            doc.selection.select_sub(h.entity, SubTarget::Face(h.sub_id));
            format!("Selected Face #{} on #{}", h.sub_id, h.entity.0)
        }),
        PickFilter::Any => {
            match (hit, shift) {
                (Some(h), true) => doc.selection.toggle(h.entity),
                (Some(h), false) => doc.selection.select_single(h.entity, None),
                (None, false) => doc.selection.clear(),
                (None, true) => {}
            }
            None
        }
    }
}

/// Hit-test the active primary entity's `ControlNet` grips within `rad` screen points.
pub fn pick_control_point(
    doc: &Document,
    vp: egui::Rect,
    pos: egui::Pos2,
    rad: f32,
) -> Option<(EntityId, ControlId, [f64; 3])> {
    let primary = doc.selection.primary()?;
    let net = doc.control_net(primary)?;
    let vw = f64::from(vp.width().max(1.0));
    let vh = f64::from(vp.height().max(1.0));
    let anc = doc.camera.target_mm();
    let mvp = doc.camera.view_proj_anchored(vw / vh, anc);
    let mut best: Option<(f32, ControlId, [f64; 3])> = None;
    for &(cid, w) in &net.points {
        if let Some(s) = project_anchored_pixels(w, anc, &mvp, vw, vh) {
            let d = egui::pos2(vp.left() + s[0] as f32, vp.top() + s[1] as f32).distance(pos);
            if d <= rad && best.is_none_or(|(bd, _, _)| d < bd) {
                best = Some((d, cid, w));
            }
        }
    }
    best.map(|(_, cid, w)| (primary, cid, w))
}

/// Paint `F10` / `Controls` control-polygon links and square CV grips onto the viewport.
pub fn paint_control_net(painter: &egui::Painter, doc: &Document, vp: egui::Rect) {
    if doc.selection.mode != SelectionMode::Controls {
        return;
    }
    let Some(net) = doc.selection.primary().and_then(|id| doc.control_net(id)) else {
        return;
    };
    let vw = f64::from(vp.width().max(1.0));
    let vh = f64::from(vp.height().max(1.0));
    let anc = doc.camera.target_mm();
    let mvp = doc.camera.view_proj_anchored(vw / vh, anc);
    let pts: Vec<_> = net
        .points
        .iter()
        .map(|(_, p)| {
            project_anchored_pixels(*p, anc, &mvp, vw, vh)
                .map(|s| egui::pos2(vp.left() + s[0] as f32, vp.top() + s[1] as f32))
        })
        .collect();
    let link_c = egui::Color32::from_rgba_unmultiplied(70, 82, 96, 180);
    let link_pen = egui::Stroke::new(1.1_f32, link_c);
    for &[a, b] in &net.links {
        if let (Some(Some(pa)), Some(Some(pb))) = (pts.get(a), pts.get(b)) {
            painter.line_segment([*pa, *pb], link_pen);
        }
    }
    let border = egui::Stroke::new(1.4_f32, egui::Color32::from_rgb(26, 30, 36));
    for ((cid, _), sp) in net.points.iter().zip(pts) {
        if let Some(sp) = sp {
            let active = doc.selection.sub_target == Some(SubTarget::Control(*cid));
            let fill = if active {
                egui::Color32::from_rgb(240, 168, 24)
            } else {
                egui::Color32::WHITE
            };
            let r = egui::Rect::from_center_size(sp, egui::vec2(7.0, 7.0));
            painter.rect_filled(r, 0.0, fill);
            painter.rect_stroke(r, 0.0, border, egui::StrokeKind::Middle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_viewer_geometry::laika_rs::{Line, Point};

    #[test]
    fn sub_object_pick_filter_routes_ctrl_edge_ctrl_shift_face_and_f10_controls() {
        assert_eq!(effective_pick_filter(SelectionMode::Object, false, true), PickFilter::Edges);
        assert_eq!(effective_pick_filter(SelectionMode::Object, true, true), PickFilter::Faces);
        assert_eq!(effective_pick_filter(SelectionMode::Edge, false, false), PickFilter::Edges);

        let mut doc = Document::new();
        let id = doc.add_line(Line::from_points(&Point::new(0.0, 0.0, 0.0), &Point::new(90.0, 0.0, 0.0)), "L");
        let vp = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(640.0, 480.0));
        let hit = Some(PickHit { entity: id, sub_id: 3, distance_px_sq: 0, is_edge: true });
        apply_click_pick(&mut doc, vp, None, hit, PickFilter::Edges, false, true);
        assert_eq!(doc.selection.sub_target, Some(SubTarget::Edge(3)));
        apply_click_pick(&mut doc, vp, None, hit, PickFilter::Faces, true, true);
        assert_eq!(doc.selection.sub_target, Some(SubTarget::Face(3)));
    }
}

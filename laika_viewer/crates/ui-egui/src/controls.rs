//! Sub-object click routing (`Edge`, `Face`, `Controls`) and `F10` control-polygon
//! overlay & hit-testing.

use eframe::egui;
use laika_viewer_doc::{ControlId, Document, SelectionMode, SubTarget};
use laika_viewer_geometry::{Gizmo, project_anchored_pixels};
use laika_viewer_model::{CopyRef, EntityId, PickTarget};
use laika_viewer_render::{PickFilter, PickHit, ScenePacket};
use std::collections::HashSet;

pub(crate) fn compute_selection_gizmo(
    doc: &Document,
    pkt: &ScenePacket,
    enabled: bool,
) -> Option<Gizmo> {
    if !enabled {
        return None;
    }
    doc.active_gizmo_with_packet(pkt)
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
        if let Some(pos) = click_pos
            && let Some((eid, cid, _)) = pick_control_point(doc, vp, pos, 10.0)
        {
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
    if let Some(h) = hit
        && let Some(index) = h.index
    {
        let entity = h.entity;
        let copy = CopyRef { entity, index };
        if shift {
            doc.selection.toggle_copy(copy);
        } else {
            doc.selection.select_copy(copy);
        }
        return Some(format!(
            "Selected copy {index} of instance array #{}",
            entity.0
        ));
    }
    match filter {
        PickFilter::Edges => {
            let h = hit?;
            doc.selection
                .select_sub(h.entity, SubTarget::Edge(h.sub_id));
            Some(format!("Selected Edge #{} on #{}", h.sub_id, h.entity.0))
        }
        PickFilter::Faces => {
            let h = hit?;
            doc.selection
                .select_sub(h.entity, SubTarget::Face(h.sub_id));
            Some(format!("Selected Face #{} on #{}", h.sub_id, h.entity.0))
        }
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
    // One entry per grip, `None` when it does not project, so `net.links` indices stay valid.
    let mut pts = Vec::with_capacity(net.points.len());
    for (_, point_mm) in &net.points {
        let pixel = project_anchored_pixels(*point_mm, anc, &mvp, vw, vh);
        pts.push(pixel.map(|s| egui::pos2(vp.left() + s[0] as f32, vp.top() + s[1] as f32)));
    }
    let link_pen = egui::Stroke::new(1.1_f32, egui::Color32::from_rgb(70, 82, 96));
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

/// Apply `found` objects and array copies to `SelectionState` in `O(N)` (`Shift` adds, `Ctrl`
/// removes, plain replaces).
pub fn apply_selection_set(
    sel: &mut laika_viewer_doc::SelectionState,
    found: &[PickTarget],
    shift: bool,
    ctrl: bool,
) -> usize {
    let mut ids: Vec<EntityId> = Vec::new();
    let mut copies: Vec<CopyRef> = Vec::new();
    for target in found {
        match target.copy() {
            Some(copy) => copies.push(copy),
            None => ids.push(target.entity),
        }
    }
    if ctrl {
        let drop_ids: HashSet<EntityId> = ids.into_iter().collect();
        let drop_copies: HashSet<CopyRef> = copies.into_iter().collect();
        sel.selected.retain(|id| !drop_ids.contains(id));
        sel.copies.retain(|c| !drop_copies.contains(c));
    } else if shift {
        // `insert` returns `false` for a value the set already holds.
        let mut seen_ids: HashSet<EntityId> = sel.selected.iter().copied().collect();
        for id in ids {
            if seen_ids.insert(id) {
                sel.selected.push(id);
            }
        }
        let mut seen_copies: HashSet<CopyRef> = sel.copies.iter().copied().collect();
        for copy in copies {
            if seen_copies.insert(copy) {
                sel.copies.push(copy);
            }
        }
    } else {
        (sel.selected, sel.copies) = (ids, copies);
    }
    (sel.sub_target, sel.active_sub_id) = (None, None);
    sel.selected.len() + sel.copies.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_viewer_geometry::laika_rs::{Line, Point};

    #[test]
    fn sub_object_pick_filter_routes_ctrl_edge_ctrl_shift_face_and_f10_controls() {
        assert_eq!(
            effective_pick_filter(SelectionMode::Object, false, true),
            PickFilter::Edges
        );
        assert_eq!(
            effective_pick_filter(SelectionMode::Object, true, true),
            PickFilter::Faces
        );
        assert_eq!(
            effective_pick_filter(SelectionMode::Edge, false, false),
            PickFilter::Edges
        );

        let mut doc = Document::new();
        let id = doc.add_line(
            Line::from_points(&Point::new(0.0, 0.0, 0.0), &Point::new(90.0, 0.0, 0.0)),
            "L",
        );
        let vp = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(640.0, 480.0));
        let hit = Some(PickHit {
            entity: id,
            sub_id: 3,
            distance_px_sq: 0,
            is_edge: true,
            index: None,
        });
        apply_click_pick(&mut doc, vp, None, hit, PickFilter::Edges, false, true);
        assert_eq!(doc.selection.sub_target, Some(SubTarget::Edge(3)));
        apply_click_pick(&mut doc, vp, None, hit, PickFilter::Faces, true, true);
        assert_eq!(doc.selection.sub_target, Some(SubTarget::Face(3)));
    }
}

//! Floating 3D Gumball numeric input popup (`GizmoNumberBox`, `show_number_box`) and
//! single-undo / `Esc`-cancellable drag session state (`GizmoDragSession`).

use crate::picking::project_world_to_viewport;
use crate::state::UiState;
use eframe::egui::{
    self, Align2, Area, Color32, Frame, Id, Key, Modifiers, Order, Stroke, TextEdit,
};
use laika_viewer_doc::Document;
use laika_viewer_geometry::{
    Gizmo, GizmoDrag, GizmoHandle, RayMm,
    laika_rs::{Point, Xform},
    typed_value,
};
use laika_viewer_render::ScenePacket;
use serde::{Deserialize, Serialize};

/// Serializable floating prompt opened when clicking a Gumball handle without dragging.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GizmoNumberBox {
    pub handle: GizmoHandle,
    pub anchor_pos: [f32; 2],
    pub input: String,
    pub error: String,
    pub focus_pending: bool,
}

impl GizmoNumberBox {
    pub fn open(handle: GizmoHandle, anchor_pos: [f32; 2]) -> Self {
        Self {
            handle,
            anchor_pos,
            input: String::new(),
            error: String::new(),
            focus_pending: true,
        }
    }
}

/// Active Gumball drag capturing pre-drag entity transforms so N frames record 1 undo step without drift.
pub struct GizmoDragSession {
    pub drag: GizmoDrag,
    pub initial_xforms: Vec<(String, Xform)>,
    pub initial_custom_pivot: Option<[f64; 3]>,
    pub undo_pushed: bool,
}

impl GizmoDragSession {
    pub fn begin(
        doc: &Document,
        gizmo: &Gizmo,
        handle: GizmoHandle,
        ray: RayMm,
        vh: f64,
    ) -> Option<Self> {
        let drag = gizmo.begin_drag(handle, ray, gizmo.mm_per_px(&doc.camera, vh))?;
        let initial_xforms: Vec<(String, Xform)> = doc
            .selection
            .selected
            .iter()
            .filter_map(|&id| doc.record(id))
            .filter(|rec| !doc.is_layer_locked(rec.layer))
            .map(|rec| (rec.guid.clone(), doc.session.xform(&rec.guid)))
            .collect();
        (!initial_xforms.is_empty()).then_some(Self {
            drag,
            initial_xforms,
            initial_custom_pivot: doc.gizmo.custom_pivot_mm,
            undo_pushed: false,
        })
    }

    pub fn update(&mut self, doc: &mut Document, ray: RayMm, snap_shift: bool) -> bool {
        let Some(delta) = self.drag.update_delta(ray, snap_shift) else {
            return false;
        };
        if !self.undo_pushed {
            doc.snapshot_for_undo();
            self.undo_pushed = true;
        }
        for (guid, base_xf) in &self.initial_xforms {
            doc.session.set_xform(guid, &delta * base_xf);
        }
        if let Some(p) = self.initial_custom_pivot
            && matches!(
                self.drag.handle,
                GizmoHandle::Translate(_) | GizmoHandle::TranslatePlane(_)
            )
        {
            let tp = delta.transform_point(&Point::new(p[0], p[1], p[2]));
            doc.gizmo.custom_pivot_mm = Some([tp[0], tp[1], tp[2]]);
        }
        doc.bump_instance_revision();
        true
    }

    pub fn cancel(self, doc: &mut Document) {
        if self.undo_pushed {
            let _ = doc.cancel_last_undo();
        } else {
            for (guid, base_xf) in self.initial_xforms {
                doc.session.set_xform(&guid, base_xf);
            }
            doc.gizmo.custom_pivot_mm = self.initial_custom_pivot;
            doc.bump_instance_revision();
        }
    }
}

/// Apply the typed number in `state.gizmo_number_box` as 1 undo step (`Ok(None)` when empty/identity).
pub fn commit_number_box(
    doc: &mut Document,
    state: &mut UiState,
) -> Result<Option<String>, String> {
    let Some(nb) = state.gizmo_number_box.as_ref() else {
        return Ok(None);
    };
    let handle = nb.handle;
    let Some(val) = typed_value(handle, &nb.input)? else {
        close_number_box(state);
        return Ok(None);
    };
    let Some(gizmo) = doc.active_gizmo() else {
        close_number_box(state);
        return Ok(None);
    };
    let xf = gizmo.typed_transform(handle, val);
    let ids = doc.selection.selected.clone();
    doc.snapshot_for_undo();
    doc.transform_entities(&ids, &xf);
    if let Some(p) = doc.gizmo.custom_pivot_mm
        && matches!(
            handle,
            GizmoHandle::Translate(_) | GizmoHandle::TranslatePlane(_)
        )
    {
        let tp = xf.transform_point(&Point::new(p[0], p[1], p[2]));
        doc.gizmo.custom_pivot_mm = Some([tp[0], tp[1], tp[2]]);
    }
    close_number_box(state);
    let msg = format!("{} {val} {}", handle.title(), handle.labels().2);
    state.push_log(msg.clone());
    Ok(Some(msg))
}

pub fn close_number_box(state: &mut UiState) {
    state.gizmo_number_box = None;
    state.active_gizmo_handle = None;
}

/// Render the floating `Move X (mm): [____]` box beside its handle, returning its screen `Rect`.
pub fn show_number_box(
    ui: &egui::Ui,
    vp_rect: &egui::Rect,
    doc: &mut Document,
    pkt: &ScenePacket,
    state: &mut UiState,
) -> Option<egui::Rect> {
    if !state.show_gizmo || doc.selection.selected.is_empty() {
        if state.gizmo_number_box.is_some() {
            close_number_box(state);
        }
        return None;
    }
    let gizmo = doc.active_gizmo_with_packet(pkt)?;
    let nb = state.gizmo_number_box.as_mut()?;
    let s = gizmo.mm_per_px(&doc.camera, f64::from(vp_rect.height().max(1.0)));
    let pin = project_world_to_viewport(doc, vp_rect, gizmo.handle_point_mm(nb.handle, s))
        .unwrap_or_else(|| egui::pos2(nb.anchor_pos[0], nb.anchor_pos[1]));
    let pos = egui::pos2(
        (pin.x + 12.0).clamp(
            vp_rect.left() + 8.0,
            (vp_rect.right() - 276.0).max(vp_rect.left() + 8.0),
        ),
        (pin.y - 12.0).clamp(vp_rect.top() + 44.0, vp_rect.bottom() - 8.0),
    );
    let (edit_id, ctx) = (Id::new("laika-gizmo-number-edit"), ui.ctx());
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        close_number_box(state);
        return None;
    }
    let mut apply = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
    let mut dismiss = false;
    let (_, _, unit) = nb.handle.labels();
    let (hint, label) = (
        if unit == "factor" { "1" } else { "0" },
        format!("{} ({unit}):", nb.handle.title()),
    );
    let mut focus = std::mem::replace(&mut nb.focus_pending, false);
    let area = Area::new(Id::new("laika-gizmo-number-box"))
        .order(Order::Foreground)
        .pivot(Align2::LEFT_BOTTOM)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            let f = Frame::new()
                .fill(Color32::WHITE)
                .stroke(Stroke::new(1.0_f32, Color32::from_gray(205)))
                .corner_radius(0.0)
                .inner_margin(6.0);
            f.show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&label)
                            .strong()
                            .color(Color32::from_gray(32)),
                    );
                    let te = TextEdit::singleline(&mut nb.input)
                        .id(edit_id)
                        .hint_text(hint)
                        .char_limit(64);
                    let r = ui.add_sized([72.0, 24.0], te);
                    if std::mem::replace(&mut focus, false) {
                        r.request_focus();
                    }
                    apply |= ui
                        .add_sized([32.0, 24.0], egui::Button::new("OK"))
                        .clicked();
                    dismiss |= ui.add_sized([24.0, 24.0], egui::Button::new("×")).clicked();
                });
                if !nb.error.is_empty() {
                    ui.colored_label(Color32::from_rgb(175, 32, 32), &nb.error);
                }
            });
        });
    let rect = area.response.rect;
    if dismiss {
        close_number_box(state);
        return None;
    }
    if apply
        && let Err(err) = commit_number_box(doc, state)
        && let Some(nb) = state.gizmo_number_box.as_mut()
    {
        nb.error = err;
        ctx.memory_mut(|m| m.request_focus(edit_id));
    }
    state.gizmo_number_box.is_some().then_some(rect)
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_viewer_geometry::{GizmoAxis, laika_rs::BRep};

    #[test]
    fn multi_step_gizmo_drag_records_one_undo_and_esc_cancel_restores_cleanly() {
        let mut doc = Document::new();
        let id = doc
            .add_brep(BRep::create_box(100.0, 100.0, 100.0), "Blk")
            .unwrap();
        doc.selection.select_single(id, None);
        doc.camera.orthographic = true;
        let (g, dn, tx) = (
            doc.active_gizmo().unwrap(),
            [0.0, 0.0, -1.0],
            GizmoHandle::Translate(GizmoAxis::X),
        );
        let mut s = GizmoDragSession::begin(&doc, &g, tx, ([40.0, 0.0, 500.0], dn), 720.0).unwrap();
        for step in 1..=10 {
            assert!(s.update(
                &mut doc,
                ([40.0 + f64::from(step) * 5.0, 0.0, 500.0], dn),
                false
            ));
        }
        assert!((doc.active_gizmo().unwrap().origin_mm[0] - 50.0).abs() < 1e-6);
        assert!(doc.undo().unwrap() && doc.active_gizmo().unwrap().origin_mm[0].abs() < 1e-6);
        assert!(!doc.undo().unwrap());
        let (g2, ty) = (
            doc.active_gizmo().unwrap(),
            GizmoHandle::Translate(GizmoAxis::Y),
        );
        let mut esc =
            GizmoDragSession::begin(&doc, &g2, ty, ([0.0, 40.0, 500.0], dn), 720.0).unwrap();
        esc.update(&mut doc, ([0.0, 125.0, 500.0], dn), false);
        esc.cancel(&mut doc);
        assert!(doc.active_gizmo().unwrap().origin_mm[1].abs() < 1e-6 && !doc.undo().unwrap());
    }
}

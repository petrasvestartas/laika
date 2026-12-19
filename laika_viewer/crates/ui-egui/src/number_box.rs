//! Floating 3D Gumball numeric input popup (`GizmoNumberBox`, `show_number_box`,
//! `commit_number_box`) anchored beside the clicked handle.

pub use crate::gizmo_session::GizmoDragSession;
use crate::gizmo_session::xform_point3;
use crate::picking::project_world_to_viewport;
use crate::state::UiState;
use eframe::egui::{
    self, Align2, Area, Color32, Frame, Id, Key, Modifiers, Order, Stroke, TextEdit,
};
use laika_viewer_doc::Document;
use laika_viewer_geometry::{GizmoHandle, typed_value};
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
    let copies = doc.selection.copies.clone();
    doc.transform_copies(&copies, &xf);
    if let Some(p) = doc.gizmo.custom_pivot_mm
        && matches!(
            handle,
            GizmoHandle::Translate(_) | GizmoHandle::TranslatePlane(_)
        )
    {
        doc.gizmo.custom_pivot_mm = Some(xform_point3(&xf, p));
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
    state.gizmo_number_box.as_ref()?;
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

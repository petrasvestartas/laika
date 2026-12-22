//! Viewport gesture priority router: `Esc` cancel -> multi-touch -> 13-handle 3D Gumball
//! -> Lasso -> direct `CPlane`/CV drag -> Window/Crossing box select -> camera -> click/hover.

use crate::number_box::{GizmoDragSession, GizmoNumberBox, close_number_box};
use crate::picking::pointer_ray;
use crate::state::UiState;
use crate::touch::TouchAction;
use crate::viewport::ViewportTarget;
use eframe::egui::{self, CursorIcon, Key, PointerButton};
use laika_viewer_doc::Document;
use laika_viewer_engine::run_by_id;
use laika_viewer_geometry::Gizmo;
use serde_json::json;

impl ViewportTarget {
    pub(crate) fn handle_input(
        &mut self,
        (ui, rect, resp, ppp): (&egui::Ui, egui::Rect, &egui::Response, f32),
        doc: &mut Document,
        state: &mut UiState,
        gizmo: Option<&Gizmo>,
    ) {
        let nb_rect = self.last_nb_rect;
        let over_nb = move |p: egui::Pos2| nb_rect.is_some_and(|r| r.contains(p));
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            if let Some(drag) = self.gizmo_drag.take() {
                drag.cancel(doc);
                self.drag_cancelled = true;
            }
            close_number_box(state);
            self.box_select.cancel();
            self.lasso.cancel();
            self.object_drag.cancel(doc);
        }

        let (vw, vh) = (
            f64::from(rect.width().max(1.0)),
            f64::from(rect.height().max(1.0)),
        );
        let (aspect, mods, prim) = (vw / vh, ui.input(|i| i.modifiers), PointerButton::Primary);
        let ctrl = mods.ctrl || mods.command;

        let over_ui = |p: egui::Pos2| {
            over_nb(p)
                || ui.ctx().layer_id_at(p).is_some_and(|l| {
                    matches!(l.order, egui::Order::Foreground | egui::Order::Tooltip)
                })
        };
        let cam = doc.camera.clone();
        let g_touch = |p: egui::Pos2| {
            let nx = (f64::from(p.x - rect.left()) / vw) * 2.0 - 1.0;
            let ny = 1.0 - (f64::from(p.y - rect.top()) / vh) * 2.0;
            gizmo.and_then(|g| g.hit_handle_touch(cam.screen_ray_mm(nx, ny, aspect), &cam, vh))
        };
        let (saw_touch, touch_acts) =
            self.touch
                .handle_ui_touches_gizmo(ui, rect, &mut doc.camera, over_ui, g_touch);
        for act in touch_acts {
            match act {
                TouchAction::Moved => self.clear_hover(doc),
                TouchAction::DoubleTapFit(_) => {
                    close_number_box(state);
                    let _ = run_by_id(doc, "view.fit", &json!({}));
                }
                TouchAction::SingleTap(pos) => {
                    close_number_box(state);
                    self.queue_click(pos, rect, ppp, doc, false, false);
                }
                TouchAction::GizmoDown(_, h) => {
                    self.clear_hover(doc);
                    close_number_box(state);
                    state.active_gizmo_handle = Some(h);
                    (self.gizmo_drag, self.drag_cancelled) = (None, false);
                }
                TouchAction::GizmoMove { down, pos } => {
                    if self.gizmo_drag.is_none()
                        && pos.distance(down) > 4.0
                        && let (Some(g), Some(h)) = (gizmo, state.active_gizmo_handle)
                    {
                        let ray0 = pointer_ray(doc, &rect, down, vw, vh);
                        self.gizmo_drag = GizmoDragSession::begin(doc, g, h, ray0, vh);
                    }
                    if let Some(sess) = &mut self.gizmo_drag {
                        let _ = sess.update(doc, pointer_ray(doc, &rect, pos, vw, vh), mods.shift);
                    }
                }
                TouchAction::GizmoTap(pos) => {
                    if let Some(drag) = self.gizmo_drag.take() {
                        drag.cancel(doc);
                    }
                    if let Some(h) = state.active_gizmo_handle {
                        state.gizmo_number_box = Some(GizmoNumberBox::open(h, [pos.x, pos.y]));
                    }
                }
                TouchAction::GizmoEnd => {
                    if let Some(drag) = self.gizmo_drag.take() {
                        drag.finish(doc);
                    }
                    if state.gizmo_number_box.is_none() {
                        state.active_gizmo_handle = None;
                    }
                }
                TouchAction::GizmoCancel => {
                    if let Some(drag) = self.gizmo_drag.take() {
                        drag.cancel(doc);
                    }
                    state.active_gizmo_handle = None;
                }
                TouchAction::None => {}
            }
        }
        if saw_touch || self.touch.has_fingers() {
            return;
        }

        if self.gizmo_drag.is_some() || self.drag_cancelled {
            if resp.dragged_by(prim) {
                if let (Some(sess), Some(pos)) = (&mut self.gizmo_drag, resp.interact_pointer_pos())
                {
                    let _ = sess.update(doc, pointer_ray(doc, &rect, pos, vw, vh), mods.shift);
                    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                }
                return;
            }
            if resp.drag_stopped() {
                if let Some(drag) = self.gizmo_drag.take() {
                    drag.finish(doc);
                }
                self.drag_cancelled = false;
                if state.gizmo_number_box.is_none() {
                    state.active_gizmo_handle = None;
                }
                return;
            }
        }

        if resp.drag_started_by(prim)
            && !mods.alt
            && !doc.selection.lasso_armed
            && let Some(g) = gizmo
        {
            let p0 = ui
                .input(|i| i.pointer.press_origin())
                .or_else(|| resp.interact_pointer_pos());
            if let Some(p0) = p0
                && !over_nb(p0)
            {
                let ray0 = pointer_ray(doc, &rect, p0, vw, vh);
                if let Some(h) = g.hit_handle(ray0, &doc.camera, vh)
                    && let Some(sess) = GizmoDragSession::begin(doc, g, h, ray0, vh)
                {
                    self.clear_hover(doc);
                    close_number_box(state);
                    state.active_gizmo_handle = Some(h);
                    (self.gizmo_drag, self.drag_cancelled) = (Some(sess), false);
                    return;
                }
            }
        }

        if doc.selection.lasso_armed {
            let pkt = &self.cached_packet;
            if let Some(m) = self
                .lasso
                .handle_input(resp, rect, doc, pkt, mods.shift, ctrl)
            {
                state.push_log(m);
            }
            return;
        }

        if resp.drag_started_by(prim)
            && !mods.alt
            && let Some(pos) = resp.interact_pointer_pos()
            && !over_nb(pos - resp.drag_delta())
        {
            let down = pos - resp.drag_delta();
            self.clear_hover(doc);
            close_number_box(state);
            let pkt = &self.cached_packet;
            if !mods.shift && !ctrl && self.object_drag.try_start(down, rect, doc, pkt) {
                self.object_drag.drag(pos, rect, doc, pkt);
            } else {
                self.box_select.start(down, pos);
            }
            return;
        }
        if self.object_drag.is_active() {
            if let Some(m) = self
                .object_drag
                .handle_active(resp, rect, doc, &self.cached_packet)
            {
                state.push_log(m);
            }
            return;
        }
        if self.box_select.is_active() {
            let pkt = &self.cached_packet;
            if let Some(m) = self
                .box_select
                .handle_active(resp, rect, doc, pkt, mods.shift, ctrl)
            {
                state.push_log(m);
            }
            return;
        }

        if resp.hovered() {
            let sy = ui.input(|i| i.smooth_scroll_delta.y);
            if sy.abs() > 0.2
                && let Some(p) = ui.input(|i| i.pointer.hover_pos())
                && !over_nb(p)
            {
                let nx = (f64::from(p.x - rect.left()) / vw) * 2.0 - 1.0;
                let ny = 1.0 - (f64::from(p.y - rect.top()) / vh) * 2.0;
                let _ = doc
                    .camera
                    .zoom_at_ndc((-f64::from(sy) * 0.0025).exp(), nx, ny, aspect);
            }
        }

        let (d, sec) = (resp.drag_delta(), PointerButton::Secondary);
        if resp.dragged_by(PointerButton::Middle) || (resp.dragged_by(sec) && mods.shift) {
            self.clear_hover(doc);
            let _ = doc
                .camera
                .pan_pixels(f64::from(d.x), f64::from(d.y), vw, vh);
        } else if resp.dragged_by(sec) || (resp.dragged_by(prim) && mods.alt) {
            self.clear_hover(doc);
            let _ = doc
                .camera
                .orbit(-f64::from(d.x) * 0.007, f64::from(d.y) * 0.007);
        } else if resp.clicked_by(prim)
            && let Some(pos) = resp.interact_pointer_pos()
            && !over_nb(pos)
        {
            let ray = pointer_ray(doc, &rect, pos, vw, vh);
            if !ctrl
                && !mods.shift
                && let Some(h) = gizmo.and_then(|g| g.hit_handle(ray, &doc.camera, vh))
            {
                (state.gizmo_number_box, state.active_gizmo_handle) =
                    (Some(GizmoNumberBox::open(h, [pos.x, pos.y])), Some(h));
                return;
            }
            close_number_box(state);
            self.queue_click(pos, rect, ppp, doc, mods.shift, ctrl);
            self.last_click_whole = resp.double_clicked_by(prim);
        } else {
            let (hp, dn) = ui.input(|i| (i.pointer.hover_pos(), i.pointer.any_down()));
            if !dn {
                let mut hovered_handle = None;
                if let (Some(p), Some(g)) = (hp, gizmo)
                    && rect.contains(p)
                    && !over_nb(p)
                {
                    let ray = pointer_ray(doc, &rect, p, vw, vh);
                    hovered_handle = g.hit_handle(ray, &doc.camera, vh);
                }
                state.hovered_gizmo_handle = hovered_handle;
                if hovered_handle.is_some() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if doc.selection.hovered.is_some() || self.hover.active_osnap.is_some() {
                    self.clear_hover(doc);
                }
            }
        }
    }
}

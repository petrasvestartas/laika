//! Offscreen Reverse-Z `Rgba8Unorm` + `Depth32Float` 3D CAD viewport bound to an
//! `egui::TextureId`, orchestrating multi-touch, Gumball, Lasso, direct `CPlane` drag,
//! Window/Crossing box select, camera navigation, async `Rg32Uint` GPU picking, and hover.

use crate::box_select::BoxSelectState;
use crate::controls::{GizmoDragState, apply_click_pick, effective_pick_filter};
use crate::hover::{HoverState, apply_harvested_hover, paint_osnap_badge};
use crate::lasso::{LassoState, paint_sub_target_edge};
use crate::object_drag::ObjectDragState;
use crate::picking::{alloc_targets, compute_selection_gizmo};
use crate::state::UiState;
use crate::touch::{TouchAction, TouchState};
use eframe::egui::{self, PointerButton, Sense};
use egui_wgpu::RenderState;
use laika_viewer_doc::Document;
use laika_viewer_engine::run_by_id;
use laika_viewer_geometry::Gizmo;
use laika_viewer_render::{
    AsyncPicker, DisplayStyle, GizmoDrawState, PickKind, RenderDevice, SceneGpu, ScenePacket,
    SsaoPass, begin_cad_pass,
};
use serde_json::json;

/// Live GPU target and modular gesture state for the central 3D viewport.
pub struct ViewportTarget {
    rd: RenderDevice,
    scene_gpu: SceneGpu,
    ssao: SsaoPass,
    picker: AsyncPicker,
    color_tex: wgpu::Texture,
    depth_tex: wgpu::Texture,
    texture_id: egui::TextureId,
    size_px: [u32; 2],
    cached_packet: ScenePacket,
    cached_revision: u64,
    last_click_pos: Option<egui::Pos2>,
    gizmo_drag: GizmoDragState,
    box_select: BoxSelectState,
    lasso: LassoState,
    hover: HoverState,
    object_drag: ObjectDragState,
    touch: TouchState,
}

impl ViewportTarget {
    pub fn new(rs: &RenderState) -> Self {
        let rd = RenderDevice::from_parts(rs.device.clone(), rs.queue.clone());
        let fmt = wgpu::TextureFormat::Rgba8Unorm;
        let scene_gpu = SceneGpu::new(&rd, fmt);
        let picker = AsyncPicker::new(&rd, scene_gpu.bind_group_layout());
        let ssao = SsaoPass::new(&rd, fmt);
        let (color_tex, cv, depth_tex) = alloc_targets(&rd.device, 64, 64);
        let lin = wgpu::FilterMode::Linear;
        let texture_id = rs.renderer.write().register_native_texture(&rd.device, &cv, lin);
        Self {
            rd,
            scene_gpu,
            ssao,
            picker,
            color_tex,
            depth_tex,
            texture_id,
            size_px: [64, 64],
            cached_packet: ScenePacket::default(),
            cached_revision: 0,
            last_click_pos: None,
            gizmo_drag: GizmoDragState::default(),
            box_select: BoxSelectState::default(),
            lasso: LassoState::default(),
            hover: HoverState::default(),
            object_drag: ObjectDragState::default(),
            touch: TouchState::default(),
        }
    }

    pub fn draw(&mut self, ui: &mut egui::Ui, rs: &RenderState, doc: &mut Document, state: &mut UiState) {
        let (avail, ppp) = (ui.available_size(), ui.ctx().pixels_per_point().clamp(1.0, 5.0));
        let pw = ((avail.x.max(32.0)) * ppp).round().clamp(32.0, 8_192.0) as u32;
        let ph = ((avail.y.max(32.0)) * ppp).round().clamp(32.0, 8_192.0) as u32;
        if self.size_px != [pw, ph] {
            let (ct, cv, dt) = alloc_targets(&self.rd.device, pw, ph);
            let lin = wgpu::FilterMode::Linear;
            rs.renderer
                .write()
                .update_egui_texture_from_wgpu_texture(&self.rd.device, &cv, lin, self.texture_id);
            (self.color_tex, self.depth_tex, self.size_px) = (ct, dt, [pw, ph]);
        }

        let (rect, resp) = ui.allocate_exact_size(avail, Sense::click_and_drag());
        self.harvest_pick(rect, doc, state);
        self.sync_packet(doc);
        let mut gizmo = compute_selection_gizmo(doc, state.show_gizmo);
        self.handle_input(ui, rect, &resp, ppp, doc, state, gizmo.as_ref());
        if self.sync_packet(doc) {
            gizmo = compute_selection_gizmo(doc, state.show_gizmo);
        }
        self.scene_gpu.upload(&self.rd, &self.cached_packet, doc.camera.target_mm());

        let gd = gizmo.map(|gizmo| GizmoDrawState { gizmo, active_handle: state.active_gizmo_handle });
        let (st, op, sec) = (doc.display.style, doc.display.opacity, doc.display.section_plane);
        self.scene_gpu
            .prepare_frame(&self.rd, &doc.camera, &doc.cplane, pw, ph, st, op, sec, gd.as_ref());
        self.encode_and_submit(ui, doc, ppp, [pw, ph]);
        state.frames_rendered = state.frames_rendered.saturating_add(1);

        let painter = ui.painter_at(rect);
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        painter.image(self.texture_id, rect, uv, egui::Color32::WHITE);
        paint_sub_target_edge(&painter, doc, &self.cached_packet, rect);
        self.object_drag.paint(&painter, doc, rect);
        self.box_select.paint(&painter);
        self.lasso.paint(&painter);
        if !self.object_drag.is_active()
            && let Some((at, kind)) = self.hover.active_osnap
        {
            paint_osnap_badge(&painter, at, kind);
        }
        let osnap = self.object_drag.active_snap.or(self.hover.active_osnap);
        state.active_osnap = osnap.map(|(_, k)| k.badge_label().into());
        state.active_box_mode = self.box_select.mode().map(|m| format!("{m:?}"));
    }

    fn encode_and_submit(&mut self, ui: &egui::Ui, doc: &Document, ppp: f32, [pw, ph]: [u32; 2]) {
        let (st, op) = (doc.display.style, doc.display.opacity);
        let cv = self.color_tex.create_view(&Default::default());
        let dv = self.depth_tex.create_view(&Default::default());
        let bg = if st == DisplayStyle::Arctic { [0.949, 0.949, 0.941, 1.0] } else { doc.theme.viewport_bg.to_f32_array() };
        let clear = wgpu::Color { r: f64::from(bg[0]), g: f64::from(bg[1]), b: f64::from(bg[2]), a: 1.0 };
        let mut enc = self.rd.device.create_command_encoder(&Default::default());
        self.scene_gpu.draw_base_pass(&mut begin_cad_pass(&mut enc, &cv, &dv, Some(clear)), st, op, doc.display.show_grid);
        if doc.display.uses_ao() {
            self.ssao.outline_px = if st == DisplayStyle::Arctic { doc.display.outline_px * ppp } else { 0.0 };
            self.ssao.ground = doc.display.ground_shadow;
            let anc = self.scene_gpu.rebase.anchor_mm;
            self.ssao.encode(&self.rd, &mut enc, &dv, &cv, &doc.camera, &doc.cplane, anc, [pw, ph], st);
        }
        self.scene_gpu.draw_overlay_pass(&mut begin_cad_pass(&mut enc, &cv, &dv, None), st);
        self.picker.encode_if_pending(&self.rd, &mut enc, &self.scene_gpu, [pw, ph]);
        self.rd.queue.submit(Some(enc.finish()));
        self.picker.begin_map_after_submit(&self.rd);
        if self.picker.is_busy() {
            ui.ctx().request_repaint();
        }
    }

    fn sync_packet(&mut self, doc: &Document) -> bool {
        if doc.revision != self.cached_revision
            && let Ok((pkt, _, _)) = doc.build_scene_packet()
        {
            (self.cached_packet, self.cached_revision) = (pkt, doc.revision);
            return true;
        }
        false
    }

    fn clear_hover(&mut self, doc: &mut Document) {
        self.hover.clear(doc, &mut self.cached_packet, &self.rd, &self.scene_gpu);
    }

    fn harvest_pick(&mut self, rect: egui::Rect, doc: &mut Document, state: &mut UiState) {
        let Some(h) = self.picker.poll_harvest(&self.rd) else { return };
        match h.kind {
            PickKind::Hover => {
                apply_harvested_hover(doc, &mut self.cached_packet, &self.rd, &self.scene_gpu, h.hit);
            }
            PickKind::Click { shift, ctrl } => {
                if let Some(m) = apply_click_pick(doc, rect, self.last_click_pos, h.hit, h.filter, shift, ctrl) {
                    state.push_log(m);
                }
                doc.refresh_packet_flags(&mut self.cached_packet);
                self.scene_gpu.write_instances(&self.rd, &self.cached_packet.instances);
                doc.bump_revision();
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_input(
        &mut self,
        ui: &egui::Ui,
        rect: egui::Rect,
        resp: &egui::Response,
        ppp: f32,
        doc: &mut Document,
        state: &mut UiState,
        gizmo: Option<&Gizmo>,
    ) {
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.gizmo_drag.cancel(state);
            self.box_select.cancel();
            self.lasso.cancel();
            self.object_drag.cancel(doc);
        }
        let (vw, vh) = (f64::from(rect.width().max(1.0)), f64::from(rect.height().max(1.0)));
        let (aspect, mods) = (vw / vh, ui.input(|i| i.modifiers));
        let ctrl = mods.ctrl || mods.command;

        match self.touch.handle_ui_touches(ui, rect, &mut doc.camera) {
            TouchAction::Moved => return self.clear_hover(doc),
            TouchAction::DoubleTapFit(_) => {
                let _ = run_by_id(doc, "view.fit", &json!({}));
                return;
            }
            TouchAction::SingleTap(pos) => return self.queue_click(pos, rect, ppp, doc, false, false),
            TouchAction::None if self.touch.has_fingers() => return,
            TouchAction::None => {}
        }

        // 1. Gizmo -> 2. Lasso -> 3. Direct object/control drag -> 4. Box select.
        if self.gizmo_drag.handle(rect, resp, mods, doc, state, gizmo) {
            return;
        }
        if doc.selection.lasso_armed {
            if let Some(m) = self.lasso.handle_input(resp, rect, doc, &self.cached_packet, mods.shift, ctrl) {
                state.push_log(m);
            }
            return;
        }
        if resp.drag_started_by(PointerButton::Primary)
            && !mods.alt
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let down = pos - resp.drag_delta();
            self.clear_hover(doc);
            if !mods.shift && !ctrl && self.object_drag.try_start(down, rect, doc, &self.cached_packet) {
                self.object_drag.drag(pos, rect, doc, &self.cached_packet);
            } else {
                self.box_select.start(down, pos);
            }
            return;
        }
        if self.object_drag.is_active() {
            if let Some(m) = self.object_drag.handle_active(resp, rect, doc, &self.cached_packet) {
                state.push_log(m);
            }
            return;
        }
        if self.box_select.is_active() {
            if let Some(m) = self.box_select.handle_active(resp, rect, doc, &self.cached_packet, mods.shift, ctrl) {
                state.push_log(m);
            }
            return;
        }

        // 5. Camera orbit / pan / zoom -> 6. Click pick -> 7. Hover pre-selection.
        if resp.hovered()
            && let Some((sy, Some(p))) = ui.input(|i| (i.smooth_scroll_delta.y.abs() > 0.2).then(|| (i.smooth_scroll_delta.y, i.pointer.hover_pos())))
        {
            let (nx, ny) = ((f64::from(p.x - rect.left()) / vw) * 2.0 - 1.0, 1.0 - (f64::from(p.y - rect.top()) / vh) * 2.0);
            let _ = doc.camera.zoom_at_ndc((-f64::from(sy) * 0.0025).exp(), nx, ny, aspect);
        }
        let d = resp.drag_delta();
        if resp.dragged_by(PointerButton::Middle) || (resp.dragged_by(PointerButton::Secondary) && mods.shift) {
            self.clear_hover(doc);
            let _ = doc.camera.pan_pixels(f64::from(d.x), f64::from(d.y), vw, vh);
        } else if resp.dragged_by(PointerButton::Secondary) || (resp.dragged_by(PointerButton::Primary) && mods.alt) {
            self.clear_hover(doc);
            let _ = doc.camera.orbit(-f64::from(d.x) * 0.007, f64::from(d.y) * 0.007);
        } else if resp.clicked_by(PointerButton::Primary) && let Some(pos) = resp.interact_pointer_pos() {
            self.queue_click(pos, rect, ppp, doc, mods.shift, ctrl);
        } else {
            let (hp, dn, ms) = ui.input(|i| (i.pointer.hover_pos(), i.pointer.any_down(), i.time * 1_000.0));
            if !dn {
                let pkt = &mut self.cached_packet;
                self.hover.update(hp, ms, rect, ppp, doc, pkt, &self.rd, &self.scene_gpu, &mut self.picker);
            }
        }
    }

    fn queue_click(&mut self, pos: egui::Pos2, rect: egui::Rect, ppp: f32, doc: &Document, shift: bool, ctrl: bool) {
        self.last_click_pos = Some(pos);
        let px = ((pos.x - rect.left()).max(0.0) * ppp).round() as u32;
        let py = ((pos.y - rect.top()).max(0.0) * ppp).round() as u32;
        let f = effective_pick_filter(doc.selection.mode, shift, ctrl);
        self.picker.request_click([px, py], f, shift, ctrl);
    }
}

//! Offscreen Reverse-Z `Rgba8Unorm` + `Depth32Float` 3D CAD viewport bound to an
//! `egui::TextureId`, handling orbit, pan, cursor-pinned zoom, click picking, and
//! 13-handle 3D Gumball hover/drag/number-box gestures on desktop and browser WebGPU.

use crate::number_box::{GizmoDragSession, GizmoNumberBox, close_number_box, show_number_box};
use crate::picking::{alloc_targets, compute_selection_gizmo, pointer_ray, ray_pick_packet};
use crate::state::UiState;
use eframe::egui::{self, CursorIcon, Key, PointerButton, Sense};
use egui_wgpu::RenderState;
use laika_viewer_doc::Document;
use laika_viewer_geometry::Gizmo;
use laika_viewer_render::{
    DisplayStyle, GizmoDrawState, RenderDevice, SceneGpu, ScenePacket, SsaoPass, begin_cad_pass,
};

/// Live GPU target and pointer-drag state for the central 3D viewport.
pub struct ViewportTarget {
    rd: RenderDevice,
    scene_gpu: SceneGpu,
    ssao: SsaoPass,
    targets: (wgpu::Texture, wgpu::Texture, [u32; 2]),
    texture_id: egui::TextureId,
    cached: (ScenePacket, u64),
    gizmo_drag: Option<GizmoDragSession>,
    drag_cancelled: bool,
    last_nb_rect: Option<egui::Rect>,
}

impl ViewportTarget {
    pub fn new(rs: &RenderState) -> Self {
        let rd = RenderDevice::from_parts(rs.device.clone(), rs.queue.clone());
        let fmt = wgpu::TextureFormat::Rgba8Unorm;
        let (scene_gpu, ssao) = (SceneGpu::new(&rd, fmt), SsaoPass::new(&rd, fmt));
        let (ct, cv, dt) = alloc_targets(&rd.device, 64, 64);
        let lin = wgpu::FilterMode::Linear;
        let texture_id = rs
            .renderer
            .write()
            .register_native_texture(&rd.device, &cv, lin);
        Self {
            rd,
            scene_gpu,
            ssao,
            targets: (ct, dt, [64, 64]),
            texture_id,
            cached: (ScenePacket::default(), 0),
            gizmo_drag: None,
            drag_cancelled: false,
            last_nb_rect: None,
        }
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        rs: &RenderState,
        doc: &mut Document,
        state: &mut UiState,
    ) {
        let avail = ui.available_size();
        let ppp = ui.ctx().pixels_per_point().clamp(1.0, 5.0);
        let pw = ((avail.x.max(32.0)) * ppp).round().clamp(32.0, 8_192.0) as u32;
        let ph = ((avail.y.max(32.0)) * ppp).round().clamp(32.0, 8_192.0) as u32;
        if self.targets.2 != [pw, ph] {
            let (ct, cv, dt) = alloc_targets(&self.rd.device, pw, ph);
            let (lin, mut r) = (wgpu::FilterMode::Linear, rs.renderer.write());
            r.update_egui_texture_from_wgpu_texture(&self.rd.device, &cv, lin, self.texture_id);
            self.targets = (ct, dt, [pw, ph]);
        }

        let (rect, response) = ui.allocate_exact_size(avail, Sense::click_and_drag());
        self.sync_packet(doc);
        let mut active_gizmo = compute_selection_gizmo(doc, state.show_gizmo);
        self.handle_input((ui, &rect, &response), doc, state, active_gizmo.as_ref());
        if self.sync_packet(doc) {
            active_gizmo = compute_selection_gizmo(doc, state.show_gizmo);
        }
        self.scene_gpu
            .upload(&self.rd, &self.cached.0, doc.camera.target_mm());
        self.scene_gpu.set_pixels_per_point(ppp);
        let gs = active_gizmo.map(|gizmo| GizmoDrawState {
            gizmo,
            active_handle: state.highlighted_gizmo_handle(),
        });
        let (d, cam, cp) = (&doc.display, &doc.camera, &doc.cplane);
        let (st, op, sec) = (d.style, d.opacity, d.section_plane);
        self.scene_gpu
            .prepare_frame(&self.rd, cam, cp, pw, ph, st, op, sec, gs.as_ref());

        let (cv, dv) = (
            self.targets.0.create_view(&Default::default()),
            self.targets.1.create_view(&Default::default()),
        );
        let bg = if st == DisplayStyle::Arctic {
            [0.949, 0.949, 0.941, 1.0]
        } else {
            doc.theme.viewport_bg.to_f32_array()
        };
        let [r, g, b, _] = bg.map(f64::from);
        let clear = wgpu::Color { r, g, b, a: 1.0 };
        let mut enc = self.rd.device.create_command_encoder(&Default::default());
        {
            let mut pass = begin_cad_pass(&mut enc, &cv, &dv, Some(clear));
            self.scene_gpu
                .draw_base_pass(&mut pass, st, op, d.show_grid);
        }
        if d.uses_ao() {
            let arctic = st == DisplayStyle::Arctic;
            self.ssao.outline_px = if arctic { d.outline_px * ppp } else { 0.0 };
            self.ssao.ground = d.ground_shadow;
            self.ssao.ppp = ppp;
            let anc = self.scene_gpu.rebase.anchor_mm;
            self.ssao
                .encode(&self.rd, &mut enc, &dv, &cv, cam, cp, anc, [pw, ph]);
        }
        {
            let mut pass = begin_cad_pass(&mut enc, &cv, &dv, None);
            self.scene_gpu.draw_overlay_pass(&mut pass, st);
        }
        self.scene_gpu.draw_gizmo_pass(&mut enc, &cv);
        self.rd.queue.submit(Some(enc.finish()));
        state.frames_rendered = state.frames_rendered.saturating_add(1);

        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter()
            .image(self.texture_id, rect, uv, egui::Color32::WHITE);
        self.last_nb_rect = show_number_box(ui, &rect, doc, state);
    }

    fn sync_packet(&mut self, doc: &Document) -> bool {
        if doc.revision != self.cached.1
            && let Ok((pkt, _, _)) = doc.build_scene_packet()
        {
            self.ssao.ambient = pkt.ambient();
            self.cached = (pkt, doc.revision);
            return true;
        }
        false
    }

    fn handle_input(
        &mut self,
        (ui, rect, resp): (&egui::Ui, &egui::Rect, &egui::Response),
        doc: &mut Document,
        state: &mut UiState,
        gizmo: Option<&Gizmo>,
    ) {
        let (vw, vh) = (
            f64::from(rect.width().max(1.0)),
            f64::from(rect.height().max(1.0)),
        );
        let (mods, prim) = (ui.input(|i| i.modifiers), PointerButton::Primary);
        let over_nb = |p: egui::Pos2| self.last_nb_rect.is_some_and(|r| r.contains(p));

        if self.gizmo_drag.is_some() && ui.input(|i| i.key_pressed(Key::Escape)) {
            if let Some(drag) = self.gizmo_drag.take() {
                drag.cancel(doc);
            }
            (state.active_gizmo_handle, self.drag_cancelled) = (None, true);
            return;
        }
        if resp.hovered() {
            let sy = ui.input(|i| i.smooth_scroll_delta.y);
            if sy.abs() > 0.2
                && let Some(p) = ui.input(|i| i.pointer.hover_pos())
                && !over_nb(p)
            {
                let (nx, ny) = (
                    (f64::from(p.x - rect.left()) / vw) * 2.0 - 1.0,
                    1.0 - (f64::from(p.y - rect.top()) / vh) * 2.0,
                );
                let _ = doc
                    .camera
                    .zoom_at_ndc((-f64::from(sy) * 0.0025).exp(), nx, ny, vw / vh);
            }
        }
        if resp.drag_started_by(prim)
            && !mods.alt
            && let Some(g) = gizmo
        {
            let p0 = ui
                .input(|i| i.pointer.press_origin())
                .or_else(|| resp.interact_pointer_pos());
            if let Some(p0) = p0
                && !over_nb(p0)
            {
                let ray0 = pointer_ray(doc, rect, p0, vw, vh);
                if let Some(h) = g.hit_handle(ray0, &doc.camera, vh)
                    && let Some(sess) = GizmoDragSession::begin(doc, g, h, ray0, vh)
                {
                    close_number_box(state);
                    (
                        state.active_gizmo_handle,
                        self.gizmo_drag,
                        self.drag_cancelled,
                    ) = (Some(h), Some(sess), false);
                }
            }
        }
        if resp.dragged_by(prim) {
            if self.drag_cancelled {
                return;
            }
            if let (Some(sess), Some(pos)) = (&mut self.gizmo_drag, resp.interact_pointer_pos()) {
                let _ = sess.update(doc, pointer_ray(doc, rect, pos, vw, vh), mods.shift);
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                return;
            }
        }
        if resp.drag_stopped() {
            (self.gizmo_drag, self.drag_cancelled) = (None, false);
            if state.gizmo_number_box.is_none() {
                state.active_gizmo_handle = None;
            }
        }
        let (d, sec) = (resp.drag_delta(), PointerButton::Secondary);
        if resp.dragged_by(PointerButton::Middle) || (resp.dragged_by(sec) && mods.shift) {
            let _ = doc
                .camera
                .pan_pixels(f64::from(d.x), f64::from(d.y), vw, vh);
        } else if resp.dragged_by(sec) || (resp.dragged_by(prim) && mods.alt) {
            let _ = doc
                .camera
                .orbit(-f64::from(d.x) * 0.007, f64::from(d.y) * 0.007);
        } else if resp.clicked_by(prim)
            && let Some(p) = resp.interact_pointer_pos()
            && !over_nb(p)
        {
            let ray = pointer_ray(doc, rect, p, vw, vh);
            if let Some(h) = gizmo.and_then(|g| g.hit_handle(ray, &doc.camera, vh)) {
                (state.gizmo_number_box, state.active_gizmo_handle) =
                    (Some(GizmoNumberBox::open(h, [p.x, p.y])), Some(h));
                return;
            }
            close_number_box(state);
            let tol = ((2.0 * doc.camera.ortho_half_height_mm()) / vh) * 9.0;
            match (
                ray_pick_packet(doc, &self.cached.0, ray.0, ray.1, tol),
                mods.shift,
            ) {
                (Some(id), true) => doc.selection.toggle(id),
                (Some(id), false) => doc.selection.select_single(id, None),
                (None, false) => doc.selection.clear(),
                (None, true) => {}
            }
            doc.bump_revision();
        }
        if self.gizmo_drag.is_none() {
            let hp = ui
                .input(|i| i.pointer.hover_pos())
                .filter(|p| rect.contains(*p) && !over_nb(*p));
            state.hovered_gizmo_handle = hp.and_then(|p| {
                gizmo?.hit_handle(pointer_ray(doc, rect, p, vw, vh), &doc.camera, vh)
            });
            if state.hovered_gizmo_handle.is_some() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
        }
    }
}

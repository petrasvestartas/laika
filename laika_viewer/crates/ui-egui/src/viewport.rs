//! Offscreen Reverse-Z `Rgba8Unorm` + `Depth32Float` 3D CAD viewport bound to an
//! `egui::TextureId`, handling orbit, pan, cursor-pinned zoom, click picking, and
//! 13-handle Gumball axis drags identically on desktop and browser WebGPU.

use crate::picking::{alloc_targets, compute_selection_gizmo, pointer_ray, ray_pick_packet};
use crate::state::UiState;
use eframe::egui::{self, PointerButton, Sense};
use egui_wgpu::RenderState;
use laika_viewer_doc::Document;
use laika_viewer_geometry::{Gizmo, GizmoHandle};
use laika_viewer_render::{
    DisplayStyle, GizmoDrawState, RenderDevice, SceneGpu, ScenePacket, SsaoPass, begin_cad_pass,
};

/// Live GPU target and pointer-drag state for the central 3D viewport.
pub struct ViewportTarget {
    rd: RenderDevice,
    scene_gpu: SceneGpu,
    ssao: SsaoPass,
    color_tex: wgpu::Texture,
    depth_tex: wgpu::Texture,
    texture_id: egui::TextureId,
    size_px: [u32; 2],
    cached_packet: ScenePacket,
    cached_revision: u64,
    drag_start_ray: Option<([f64; 3], [f64; 3])>,
    undo_recorded_for_drag: bool,
}

impl ViewportTarget {
    pub fn new(render_state: &RenderState) -> Self {
        let rd = RenderDevice::from_parts(render_state.device.clone(), render_state.queue.clone());
        let fmt = wgpu::TextureFormat::Rgba8Unorm;
        let scene_gpu = SceneGpu::new(&rd, fmt);
        let ssao = SsaoPass::new(&rd, fmt);
        let (color_tex, color_view, depth_tex) = alloc_targets(&rd.device, 64, 64);
        let texture_id = render_state.renderer.write().register_native_texture(
            &rd.device,
            &color_view,
            wgpu::FilterMode::Linear,
        );
        Self {
            rd,
            scene_gpu,
            ssao,
            color_tex,
            depth_tex,
            texture_id,
            size_px: [64, 64],
            cached_packet: ScenePacket::default(),
            cached_revision: 0,
            drag_start_ray: None,
            undo_recorded_for_drag: false,
        }
    }

    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        render_state: &RenderState,
        doc: &mut Document,
        state: &mut UiState,
    ) {
        let avail = ui.available_size();
        // the docs' screenshots run at a pixel ratio of 3 and more: render at the page's own resolution up to 8K
        let ppp = ui.ctx().pixels_per_point().clamp(1.0, 5.0);
        let pw = ((avail.x.max(32.0)) * ppp).round().clamp(32.0, 8_192.0) as u32;
        let ph = ((avail.y.max(32.0)) * ppp).round().clamp(32.0, 8_192.0) as u32;

        if self.size_px != [pw, ph] {
            let (ct, cv, dt) = alloc_targets(&self.rd.device, pw, ph);
            render_state
                .renderer
                .write()
                .update_egui_texture_from_wgpu_texture(
                    &self.rd.device,
                    &cv,
                    wgpu::FilterMode::Linear,
                    self.texture_id,
                );
            self.color_tex = ct;
            self.depth_tex = dt;
            self.size_px = [pw, ph];
        }

        let (rect, response) = ui.allocate_exact_size(avail, Sense::click_and_drag());
        if doc.revision != self.cached_revision
            && let Ok((pkt, _, _)) = doc.build_scene_packet()
        {
            self.ssao.ambient = pkt.ambient();
            self.cached_packet = pkt;
            self.cached_revision = doc.revision;
        }
        let mut active_gizmo = compute_selection_gizmo(doc, state.show_gizmo);
        self.handle_input(ui, &rect, &response, doc, state, active_gizmo.as_ref());

        if doc.revision != self.cached_revision
            && let Ok((pkt, _, _)) = doc.build_scene_packet()
        {
            self.ssao.ambient = pkt.ambient();
            self.cached_packet = pkt;
            self.cached_revision = doc.revision;
            active_gizmo = compute_selection_gizmo(doc, state.show_gizmo);
        }
        self.scene_gpu
            .upload(&self.rd, &self.cached_packet, doc.camera.target_mm());

        let gizmo_draw = active_gizmo.map(|gizmo| GizmoDrawState {
            gizmo,
            active_handle: state.active_gizmo_handle,
        });
        self.scene_gpu.prepare_frame(
            &self.rd,
            &doc.camera,
            &doc.cplane,
            pw,
            ph,
            doc.display.style,
            doc.display.opacity,
            doc.display.section_plane,
            gizmo_draw.as_ref(),
        );

        let color_view = self.color_tex.create_view(&Default::default());
        let depth_view = self.depth_tex.create_view(&Default::default());
        let bg = if doc.display.style == DisplayStyle::Arctic {
            [0.949, 0.949, 0.941, 1.0]
        } else {
            doc.theme.viewport_bg.to_f32_array()
        };
        let clear = wgpu::Color {
            r: f64::from(bg[0]),
            g: f64::from(bg[1]),
            b: f64::from(bg[2]),
            a: 1.0,
        };
        let mut enc = self.rd.device.create_command_encoder(&Default::default());
        {
            let mut pass = begin_cad_pass(&mut enc, &color_view, &depth_view, Some(clear));
            self.scene_gpu.draw_base_pass(
                &mut pass,
                doc.display.style,
                doc.display.opacity,
                doc.display.show_grid,
            );
        }
        if doc.display.uses_ao() {
            let arctic = doc.display.style == DisplayStyle::Arctic;
            self.ssao.outline_px = if arctic { doc.display.outline_px * ppp } else { 0.0 };
            self.ssao.ground = doc.display.ground_shadow;
            self.ssao.ppp = ppp;
            self.ssao.encode(
                &self.rd,
                &mut enc,
                &depth_view,
                &color_view,
                &doc.camera,
                &doc.cplane,
                self.scene_gpu.rebase.anchor_mm,
                [pw, ph],
            );
        }
        {
            let mut pass = begin_cad_pass(&mut enc, &color_view, &depth_view, None);
            self.scene_gpu
                .draw_overlay_pass(&mut pass, doc.display.style);
        }
        self.rd.queue.submit(Some(enc.finish()));
        state.frames_rendered = state.frames_rendered.saturating_add(1);

        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter()
            .image(self.texture_id, rect, uv, egui::Color32::WHITE);
    }

    fn handle_input(
        &mut self,
        ui: &egui::Ui,
        rect: &egui::Rect,
        response: &egui::Response,
        doc: &mut Document,
        state: &mut UiState,
        gizmo: Option<&Gizmo>,
    ) {
        let (vw, vh) = (
            f64::from(rect.width().max(1.0)),
            f64::from(rect.height().max(1.0)),
        );
        let aspect = vw / vh;
        let mods = ui.input(|i| i.modifiers);

        if response.hovered() {
            let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll_y.abs() > 0.2
                && let Some(pos) = ui.input(|i| i.pointer.hover_pos())
            {
                let ndc_x = (f64::from(pos.x - rect.left()) / vw) * 2.0 - 1.0;
                let ndc_y = 1.0 - (f64::from(pos.y - rect.top()) / vh) * 2.0;
                let _ = doc.camera.zoom_at_ndc(
                    (-f64::from(scroll_y) * 0.0025).exp(),
                    ndc_x,
                    ndc_y,
                    aspect,
                );
            }
        }

        if response.drag_started_by(PointerButton::Primary)
            && !mods.alt
            && let (Some(g), Some(pos)) = (gizmo, response.interact_pointer_pos())
        {
            let ray = pointer_ray(doc, rect, pos, vw, vh, aspect);
            if let Some(handle) = g.hit_translate_axis(ray.0, ray.1, &doc.camera, vh) {
                state.active_gizmo_handle = Some(handle);
                self.drag_start_ray = Some(ray);
                self.undo_recorded_for_drag = false;
            }
        }

        if response.dragged_by(PointerButton::Primary)
            && let (Some(GizmoHandle::Translate(axis)), Some(g), Some(prev_ray), Some(pos)) = (
                state.active_gizmo_handle,
                gizmo,
                self.drag_start_ray,
                response.interact_pointer_pos(),
            )
        {
            let curr_ray = pointer_ray(doc, rect, pos, vw, vh, aspect);
            if let Some(xf) = g.axis_drag_translation(axis, prev_ray, curr_ray) {
                if !self.undo_recorded_for_drag {
                    doc.snapshot_for_undo();
                    self.undo_recorded_for_drag = true;
                }
                let sel = doc.selection.selected.clone();
                doc.transform_entities(&sel, &xf);
                self.drag_start_ray = Some(curr_ray);
            }
            return;
        }

        if response.drag_stopped() {
            state.active_gizmo_handle = None;
            self.drag_start_ray = None;
            self.undo_recorded_for_drag = false;
        }

        let delta = response.drag_delta();
        if response.dragged_by(PointerButton::Middle)
            || (response.dragged_by(PointerButton::Secondary) && mods.shift)
        {
            let _ = doc
                .camera
                .pan_pixels(f64::from(delta.x), f64::from(delta.y), vw, vh);
        } else if response.dragged_by(PointerButton::Secondary)
            || (response.dragged_by(PointerButton::Primary) && mods.alt)
        {
            let _ = doc
                .camera
                .orbit(-f64::from(delta.x) * 0.007, f64::from(delta.y) * 0.007);
        } else if response.clicked_by(PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
        {
            let ray = pointer_ray(doc, rect, pos, vw, vh, aspect);
            let tol_mm = ((2.0 * doc.camera.ortho_half_height_mm()) / vh) * 9.0;
            match (
                ray_pick_packet(doc, &self.cached_packet, ray.0, ray.1, tol_mm),
                mods.shift,
            ) {
                (Some(id), true) => doc.selection.toggle(id),
                (Some(id), false) => doc.selection.select_single(id, None),
                (None, false) => doc.selection.clear(),
                (None, true) => {}
            }
            doc.bump_revision();
        }
    }
}

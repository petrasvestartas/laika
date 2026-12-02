//! Offscreen Reverse-Z `Rgba8Unorm` + `Depth32Float` 3D CAD viewport bound to an
//! `egui::TextureId`, with dirty-frame render caching, `O(records)` transform updates,
//! half-res Arctic GTAO + floor shadows, `4x MSAA` 3D Gumball, and cropped `19x19` picking.

use crate::box_select::BoxSelectState;
use crate::controls::effective_pick_filter;
use crate::hover::HoverState;
use crate::lasso::{LassoState, paint_sub_target_edge};
use crate::number_box::{GizmoDragSession, show_number_box};
use crate::object_drag::ObjectDragState;
use crate::picking::{alloc_targets, compute_selection_gizmo};
use crate::stage_ext::frame_signature;
use crate::state::UiState;
use crate::touch::TouchState;
use eframe::egui::{self, Sense};
use egui_wgpu::RenderState;
use laika_viewer_doc::Document;
use laika_viewer_render::{
    AsyncPicker, DisplayStyle, GizmoDrawState, RenderDevice, RenderOptions, SceneGpu, ScenePacket,
    SectionPass, SsaoPass, begin_cad_pass,
};

/// Live GPU target and modular gesture state for the central 3D viewport.
pub struct ViewportTarget {
    pub(crate) rd: RenderDevice,
    pub(crate) scene_gpu: SceneGpu,
    pub(crate) section: SectionPass,
    pub(crate) ssao: SsaoPass,
    pub(crate) picker: AsyncPicker,
    pub(crate) color_tex: wgpu::Texture,
    pub(crate) color_view: wgpu::TextureView,
    pub(crate) depth_tex: wgpu::Texture,
    pub(crate) depth_view: wgpu::TextureView,
    pub(crate) texture_id: egui::TextureId,
    pub(crate) size_px: [u32; 2],
    pub cached_packet: ScenePacket,
    pub(crate) cached_revision: u64,
    pub(crate) cached_geom_revision: u64,
    pub(crate) last_render_sig: u64,
    pub(crate) last_click_pos: Option<egui::Pos2>,
    pub(crate) gizmo_drag: Option<GizmoDragSession>,
    pub(crate) drag_cancelled: bool,
    pub(crate) last_nb_rect: Option<egui::Rect>,
    pub(crate) box_select: BoxSelectState,
    pub(crate) lasso: LassoState,
    pub(crate) hover: HoverState,
    pub(crate) object_drag: ObjectDragState,
    pub(crate) touch: TouchState,
}

impl ViewportTarget {
    pub fn new(rs: &RenderState) -> Self {
        let rd = RenderDevice::from_parts(rs.device.clone(), rs.queue.clone());
        let fmt = wgpu::TextureFormat::Rgba8Unorm;
        let scene_gpu = SceneGpu::new(&rd, fmt);
        let section = SectionPass::new(&rd, fmt, scene_gpu.bind_group_layout());
        let picker = AsyncPicker::new(
            &rd,
            scene_gpu.bind_group_layout(),
            scene_gpu.nurbs_bind_group_layout(),
        );
        let ssao = SsaoPass::new(&rd, fmt);
        let (color_tex, color_view, depth_tex, depth_view) = alloc_targets(&rd.device, 64, 64);
        let lin = wgpu::FilterMode::Linear;
        let texture_id = rs
            .renderer
            .write()
            .register_native_texture(&rd.device, &color_view, lin);
        Self {
            rd,
            scene_gpu,
            section,
            ssao,
            picker,
            color_tex,
            color_view,
            depth_tex,
            depth_view,
            texture_id,
            size_px: [64, 64],
            cached_packet: ScenePacket::default(),
            cached_revision: 0,
            cached_geom_revision: 0,
            last_render_sig: 0,
            last_click_pos: None,
            gizmo_drag: None,
            drag_cancelled: false,
            last_nb_rect: None,
            box_select: BoxSelectState::default(),
            lasso: LassoState::default(),
            hover: HoverState::default(),
            object_drag: ObjectDragState::default(),
            touch: TouchState::default(),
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
        doc.display.viewport_aspect = f64::from(pw) / f64::from(ph.max(1));
        self.ensure_size(rs, [pw, ph]);

        let (rect, resp) = ui.allocate_exact_size(avail, Sense::click_and_drag());
        self.harvest_pick(rect, doc, state);
        self.sync_packet(doc);
        let mut gizmo = compute_selection_gizmo(doc, &self.cached_packet, state.show_gizmo);
        self.handle_input((ui, rect, &resp, ppp), doc, state, gizmo.as_ref());
        if self.sync_packet(doc) {
            gizmo = compute_selection_gizmo(doc, &self.cached_packet, state.show_gizmo);
        }

        let gs = gizmo.map(|gizmo| GizmoDrawState {
            gizmo,
            active_handle: state.highlighted_gizmo_handle(),
        });
        let opts = doc.display.to_render_options();
        let sig = frame_signature(doc, [pw, ph], ppp, &opts, gs.as_ref());
        if sig != self.last_render_sig || self.picker.has_pending() {
            self.scene_gpu
                .upload(&self.rd, &self.cached_packet, doc.camera.target_mm());
            self.scene_gpu.set_pixels_per_point(ppp);
            self.scene_gpu.prepare_frame_opts(
                &self.rd,
                &doc.camera,
                &doc.cplane,
                [pw, ph],
                &opts,
                gs.as_ref(),
            );
            self.encode_and_submit(ui, doc, &opts, ppp, [pw, ph]);
            self.last_render_sig = sig;
            state.frames_rendered = state.frames_rendered.saturating_add(1);
        } else if self.picker.is_busy() {
            ui.ctx().request_repaint();
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(12));
        }

        let painter = ui.painter_at(rect);
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        painter.image(self.texture_id, rect, uv, egui::Color32::WHITE);
        paint_sub_target_edge(&painter, doc, &self.cached_packet, rect);
        self.object_drag.paint(&painter, doc, rect);
        self.box_select.paint(&painter);
        self.lasso.paint(&painter);
        state.active_osnap = self
            .object_drag
            .active_snap
            .map(|(_, k)| k.badge_label().into());
        state.active_box_mode = self.box_select.mode().map(|m| format!("{m:?}"));
        self.last_nb_rect = show_number_box(ui, &rect, doc, &self.cached_packet, state);
    }

    pub(crate) fn encode_and_submit(
        &mut self,
        ui: &egui::Ui,
        doc: &Document,
        opts: &RenderOptions,
        ppp: f32,
        [pw, ph]: [u32; 2],
    ) {
        let (cam, cp) = (&doc.camera, &doc.cplane);
        let bg = if opts.style == DisplayStyle::Arctic {
            [0.949, 0.949, 0.941, 1.0]
        } else {
            doc.theme.viewport_bg.to_f32_array()
        };
        let [r, g, b, _] = bg.map(f64::from);
        let clear = wgpu::Color { r, g, b, a: 1.0 };
        let mut enc = self.rd.device.create_command_encoder(&Default::default());
        {
            let mut pass =
                begin_cad_pass(&mut enc, &self.color_view, &self.depth_view, Some(clear));
            self.scene_gpu
                .draw_base_pass(&mut pass, opts.style, opts.opacity, opts.show_grid);
        }
        self.section.encode_caps(
            &self.rd,
            &mut enc,
            &self.scene_gpu,
            &self.color_view,
            &self.depth_view,
            cam,
            [pw, ph],
            opts,
        );
        if opts.uses_post_pass() {
            let use_ao = opts.uses_ao();
            self.ssao.outline_px = if opts.outlines {
                opts.outline_px * ppp
            } else {
                0.0
            };
            (self.ssao.ground, self.ssao.ppp) = (use_ao && opts.ground_shadow, ppp);
            if !use_ao {
                self.ssao.ambient = [0.0; 3];
            } else if self.ssao.ambient[0] <= 0.0 && !self.cached_packet.instances.is_empty() {
                (self.ssao.ambient, self.ssao.footprint) =
                    self.cached_packet.ambient_and_footprint();
            }
            let anc = self.scene_gpu.rebase.anchor_mm;
            self.ssao.encode(
                &self.rd,
                &mut enc,
                &self.depth_view,
                &self.color_view,
                cam,
                cp,
                anc,
                [pw, ph],
            );
        } else {
            self.ssao.release_if_idle(&self.rd.device);
        }
        self.section.encode_points_edl(
            &self.rd,
            &mut enc,
            &self.scene_gpu,
            &self.color_view,
            &self.depth_view,
            cam,
            [pw, ph],
            opts.edl_strength,
        );
        self.scene_gpu.encode_overlay_pass(
            &self.rd.device,
            &mut enc,
            &self.color_view,
            &self.depth_view,
        );
        self.scene_gpu.draw_gizmo_pass(&mut enc, &self.color_view);
        self.picker
            .encode_if_pending(&self.rd, &mut enc, &self.scene_gpu, [pw, ph]);
        self.rd.queue.submit(Some(enc.finish()));
        let ctx = ui.ctx().clone();
        self.picker
            .begin_map_after_submit(&self.rd, move || ctx.request_repaint());
        if self.picker.is_busy() {
            ui.ctx().request_repaint();
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(12));
        }
    }

    pub(crate) fn clear_hover(&mut self, doc: &mut Document) {
        self.hover
            .clear(doc, &mut self.cached_packet, &self.rd, &self.scene_gpu);
    }

    pub(crate) fn queue_click(
        &mut self,
        pos: egui::Pos2,
        rect: egui::Rect,
        ppp: f32,
        doc: &Document,
        shift: bool,
        ctrl: bool,
    ) {
        self.last_click_pos = Some(pos);
        let px = ((pos.x - rect.left()).max(0.0) * ppp).round() as u32;
        let py = ((pos.y - rect.top()).max(0.0) * ppp).round() as u32;
        self.picker.request_click(
            [px, py],
            effective_pick_filter(doc.selection.mode, shift, ctrl),
            shift,
            ctrl,
        );
    }
}

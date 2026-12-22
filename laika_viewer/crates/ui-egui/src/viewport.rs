//! Offscreen Reverse-Z `Rgba8Unorm` + `Depth32Float` 3D CAD viewport bound to an
//! `egui::TextureId`, orchestrated by `FrameComposer` + cropped `19x19` `AsyncPicker`.

use crate::box_select::BoxSelectState;
use crate::controls::{compute_selection_gizmo, effective_pick_filter};
use crate::hover::HoverState;
use crate::lasso::{LassoState, paint_sub_target_edge};
use crate::number_box::{GizmoDragSession, show_number_box};
use crate::object_drag::ObjectDragState;
use crate::state::UiState;
use crate::theme::to_color32;
use crate::touch::TouchState;
use crate::viewport_sync::{alloc_targets, frame_signature};
use eframe::egui::{self, Sense};
use egui_wgpu::RenderState;
use laika_viewer_doc::Document;
use laika_viewer_render::{
    AsyncPicker, FrameComposer, GizmoDrawState, GpuPath, RenderDevice, RenderOptions, ScenePacket,
};

/// Live GPU target (`FrameComposer` + `AsyncPicker`) and gesture state for the central 3D viewport.
pub struct ViewportTarget {
    pub(crate) rd: RenderDevice,
    pub(crate) composer: FrameComposer,
    pub(crate) picker: AsyncPicker,
    pub(crate) color_tex: wgpu::Texture,
    pub(crate) color_view: wgpu::TextureView,
    pub(crate) depth_tex: wgpu::Texture,
    pub(crate) depth_view: wgpu::TextureView,
    pub(crate) texture_id: egui::TextureId,
    pub(crate) size_px: [u32; 2],
    /// Picture pixels per screen point; the plain GPU path draws fewer than the screen has.
    pub(crate) pixels_per_point: f32,
    pub cached_packet: ScenePacket,
    pub(crate) cached_revision: u64,
    pub(crate) cached_geom_revision: u64,
    pub(crate) last_render_sig: u64,
    pub(crate) last_click_pos: Option<egui::Pos2>,
    /// The queued click was a double-click: a copy hit selects its whole array.
    pub(crate) last_click_whole: bool,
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
        let mut composer = FrameComposer::new(&rd, fmt);
        composer.apply_path(GpuPath::current());
        let picker = AsyncPicker::new(
            &rd,
            composer.gpu.bind_group_layout(),
            composer.gpu.nurbs_bind_group_layout(),
        );
        let (color_tex, color_view, depth_tex, depth_view) = alloc_targets(&rd.device, 64, 64);
        let lin = wgpu::FilterMode::Linear;
        let texture_id = rs
            .renderer
            .write()
            .register_native_texture(&rd.device, &color_view, lin);
        Self {
            rd,
            composer,
            picker,
            color_tex,
            color_view,
            depth_tex,
            depth_view,
            texture_id,
            size_px: [64, 64],
            pixels_per_point: 1.0,
            cached_packet: ScenePacket::default(),
            cached_revision: 0,
            cached_geom_revision: 0,
            last_render_sig: 0,
            last_click_pos: None,
            last_click_whole: false,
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
        let ppp = GpuPath::current().pixels_per_point(ui.pixels_per_point(), avail.into());
        let pw = ((avail.x.max(32.0)) * ppp).round().clamp(32.0, 8_192.0) as u32;
        let ph = ((avail.y.max(32.0)) * ppp).round().clamp(32.0, 8_192.0) as u32;
        doc.display.viewport_aspect = f64::from(pw) / f64::from(ph.max(1));
        self.pixels_per_point = ppp;
        self.ensure_size(rs, [pw, ph]);

        let (rect, resp) = ui.allocate_exact_size(avail, Sense::click_and_drag());
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        if state.preparing_scene {
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 0.0, to_color32(doc.theme.viewport_bg));
            painter.image(self.texture_id, rect, uv, egui::Color32::WHITE);
            return;
        }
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
            self.encode_and_submit(ui, doc, &opts, ppp, [pw, ph], gs.as_ref());
            self.last_render_sig = sig;
            state.frames_rendered = state.frames_rendered.saturating_add(1);
        } else if self.picker.is_busy() {
            ui.ctx().request_repaint();
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(12));
        }

        let painter = ui.painter_at(rect);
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
        gizmo: Option<&GizmoDrawState>,
    ) {
        let mut enc = self.rd.device.create_command_encoder(&Default::default());
        self.composer.encode_cad_frame(
            &self.rd,
            &mut enc,
            &self.cached_packet,
            &self.color_view,
            &self.depth_view,
            &doc.camera,
            &doc.cplane,
            [pw, ph],
            ppp,
            doc.theme.viewport_bg,
            opts,
            gizmo,
        );
        self.picker
            .encode_if_pending(&self.rd, &mut enc, &self.composer.gpu, [pw, ph]);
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
            .clear(doc, &mut self.cached_packet, &self.rd, &self.composer.gpu);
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
        (self.last_click_pos, self.last_click_whole) = (Some(pos), false);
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

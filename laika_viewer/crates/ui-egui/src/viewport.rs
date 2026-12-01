//! Offscreen Reverse-Z `Rgba8Unorm` + `Depth32Float` 3D CAD viewport bound to an
//! `egui::TextureId`, compositing multi-plane section caps, Session Viewer Arctic GTAO +
//! ground shadows, EDL point clouds, `4x MSAA` 3D Gumball, and async `Rg32Uint` picking.

use crate::box_select::BoxSelectState;
use crate::controls::{apply_click_pick, effective_pick_filter};
use crate::hover::{HoverState, apply_harvested_hover, paint_osnap_badge};
use crate::lasso::{LassoState, paint_sub_target_edge};
use crate::number_box::{GizmoDragSession, show_number_box};
use crate::object_drag::ObjectDragState;
use crate::picking::{alloc_targets, compute_selection_gizmo};
use crate::state::UiState;
use crate::touch::TouchState;
use eframe::egui::{self, Sense};
use egui_wgpu::RenderState;
use laika_viewer_doc::Document;
use laika_viewer_render::{
    AsyncPicker, DisplayStyle, GizmoDrawState, PickKind, RenderDevice, RenderOptions, SceneGpu,
    ScenePacket, SectionPass, SsaoPass, begin_cad_pass,
};

/// Live GPU target and modular gesture state for the central 3D viewport.
pub struct ViewportTarget {
    pub(crate) rd: RenderDevice,
    pub(crate) scene_gpu: SceneGpu,
    pub(crate) section: SectionPass,
    pub(crate) ssao: SsaoPass,
    pub(crate) picker: AsyncPicker,
    color_tex: wgpu::Texture,
    depth_tex: wgpu::Texture,
    texture_id: egui::TextureId,
    pub(crate) size_px: [u32; 2],
    pub(crate) cached_packet: ScenePacket,
    cached_revision: u64,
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
        let picker = AsyncPicker::new(&rd, scene_gpu.bind_group_layout());
        let ssao = SsaoPass::new(&rd, fmt);
        let (color_tex, cv, depth_tex) = alloc_targets(&rd.device, 64, 64);
        let lin = wgpu::FilterMode::Linear;
        let texture_id = rs
            .renderer
            .write()
            .register_native_texture(&rd.device, &cv, lin);
        Self {
            rd,
            scene_gpu,
            section,
            ssao,
            picker,
            color_tex,
            depth_tex,
            texture_id,
            size_px: [64, 64],
            cached_packet: ScenePacket::default(),
            cached_revision: 0,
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
        self.handle_input((ui, rect, &resp, ppp), doc, state, gizmo.as_ref());
        if self.sync_packet(doc) {
            gizmo = compute_selection_gizmo(doc, state.show_gizmo);
        }
        self.scene_gpu
            .upload(&self.rd, &self.cached_packet, doc.camera.target_mm());
        self.scene_gpu.set_pixels_per_point(ppp);

        let gs = gizmo.map(|gizmo| GizmoDrawState {
            gizmo,
            active_handle: state.highlighted_gizmo_handle(),
        });
        let opts = doc.display.to_render_options();
        self.scene_gpu.prepare_frame_opts(
            &self.rd,
            &doc.camera,
            &doc.cplane,
            [pw, ph],
            &opts,
            gs.as_ref(),
        );
        self.encode_and_submit(ui, doc, &opts, ppp, [pw, ph]);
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
        self.last_nb_rect = show_number_box(ui, &rect, doc, state);
    }

    fn encode_and_submit(
        &mut self,
        ui: &egui::Ui,
        doc: &Document,
        opts: &RenderOptions,
        ppp: f32,
        [pw, ph]: [u32; 2],
    ) {
        let (cam, cp) = (&doc.camera, &doc.cplane);
        let cv = self.color_tex.create_view(&Default::default());
        let dv = self.depth_tex.create_view(&Default::default());
        let bg = if opts.style == DisplayStyle::Arctic {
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
                .draw_base_pass(&mut pass, opts.style, opts.opacity, opts.show_grid);
        }
        self.section
            .encode_caps(&self.rd, &mut enc, &self.scene_gpu, &cv, &dv, cam, [pw, ph], opts);
        if opts.uses_post_pass() {
            self.ssao.ambient = if opts.uses_ao() {
                self.cached_packet.ambient()
            } else {
                [0.0; 3]
            };
            self.ssao.outline_px = if opts.outlines { opts.outline_px * ppp } else { 0.0 };
            self.ssao.ground = opts.uses_ao() && opts.ground_shadow;
            self.ssao.ppp = ppp;
            let anc = self.scene_gpu.rebase.anchor_mm;
            self.ssao
                .encode(&self.rd, &mut enc, &dv, &cv, cam, cp, anc, [pw, ph]);
        }
        self.section.encode_points_edl(
            &self.rd,
            &mut enc,
            &self.scene_gpu,
            &cv,
            &dv,
            cam,
            [pw, ph],
            opts.edl_strength,
        );
        {
            let mut pass = begin_cad_pass(&mut enc, &cv, &dv, None);
            self.scene_gpu.draw_overlay_pass(&mut pass, opts.style);
        }
        self.scene_gpu.draw_gizmo_pass(&mut enc, &cv);
        self.picker
            .encode_if_pending(&self.rd, &mut enc, &self.scene_gpu, [pw, ph]);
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
            self.ssao.ambient = pkt.ambient();
            (self.cached_packet, self.cached_revision) = (pkt, doc.revision);
            return true;
        }
        false
    }

    pub(crate) fn clear_hover(&mut self, doc: &mut Document) {
        self.hover
            .clear(doc, &mut self.cached_packet, &self.rd, &self.scene_gpu);
    }

    fn harvest_pick(&mut self, rect: egui::Rect, doc: &mut Document, state: &mut UiState) {
        let Some(h) = self.picker.poll_harvest(&self.rd) else {
            return;
        };
        match h.kind {
            PickKind::Hover => {
                apply_harvested_hover(doc, &mut self.cached_packet, &self.rd, &self.scene_gpu, h.hit);
            }
            PickKind::Click { shift, ctrl } => {
                if let Some(m) =
                    apply_click_pick(doc, rect, self.last_click_pos, h.hit, h.filter, shift, ctrl)
                {
                    state.push_log(m);
                }
                doc.refresh_packet_flags(&mut self.cached_packet);
                self.scene_gpu
                    .write_instances(&self.rd, &self.cached_packet.instances);
                doc.bump_revision();
            }
        }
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
        let f = effective_pick_filter(doc.selection.mode, shift, ctrl);
        self.picker.request_click([px, py], f, shift, ctrl);
    }
}

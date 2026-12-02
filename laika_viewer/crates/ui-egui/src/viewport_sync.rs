//! Offscreen `ViewportTarget` attachment allocation (`alloc_targets`), dirty-frame
//! `frame_signature`, `O(records)` `sync_packet`, passive Stage `draw_passive_rect`, and
//! asynchronous `Rg32Uint` `harvest_pick`.

use crate::controls::apply_click_pick;
use crate::hover::apply_harvested_hover;
use crate::state::UiState;
use crate::viewport::ViewportTarget;
use eframe::egui;
use egui_wgpu::RenderState;
use laika_viewer_doc::Document;
use laika_viewer_render::{
    DEPTH_FORMAT, DisplayStyle, FrameUniform, GizmoDrawState, PickKind, RenderOptions,
};
use std::hash::{DefaultHasher, Hash, Hasher};

pub(crate) fn alloc_targets(
    dev: &wgpu::Device,
    w: u32,
    h: u32,
) -> (
    wgpu::Texture,
    wgpu::TextureView,
    wgpu::Texture,
    wgpu::TextureView,
) {
    let size = wgpu::Extent3d {
        width: w,
        height: h,
        depth_or_array_layers: 1,
    };
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    let mk = |lbl, format| {
        dev.create_texture(&wgpu::TextureDescriptor {
            label: Some(lbl),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
    };
    let color = mk("viewport-rgba8", wgpu::TextureFormat::Rgba8Unorm);
    let cv = color.create_view(&Default::default());
    let depth = mk("viewport-depth32f", DEPTH_FORMAT);
    let dv = depth.create_view(&Default::default());
    (color, cv, depth, dv)
}

pub(crate) fn frame_signature(
    doc: &Document,
    [pw, ph]: [u32; 2],
    ppp: f32,
    opts: &RenderOptions,
    gs: Option<&GizmoDrawState>,
) -> u64 {
    let mut h = DefaultHasher::new();
    (doc.revision, doc.geom_revision, pw, ph, ppp.to_bits()).hash(&mut h);
    let bg = doc.theme.viewport_bg;
    [bg.r, bg.g, bg.b, bg.a].hash(&mut h);
    let ubo = FrameUniform::from_options(&doc.camera, &doc.cplane, [0.0; 3], [pw, ph], opts);
    ubo.as_bytes().hash(&mut h);
    (
        opts.style as u8,
        opts.outlines,
        opts.outline_px.to_bits(),
        opts.ground_shadow,
        opts.shadows,
        opts.edl_strength.to_bits(),
    )
        .hash(&mut h);
    if let Some(g) = gs {
        1_u8.hash(&mut h);
        for v in g.gizmo.origin_mm {
            v.to_bits().hash(&mut h);
        }
        for ax in g.gizmo.axes {
            for v in ax {
                v.to_bits().hash(&mut h);
            }
        }
        core::mem::discriminant(&g.gizmo.align).hash(&mut h);
        g.active_handle
            .map_or(u32::MAX, |ah| ah.shader_id())
            .hash(&mut h);
    } else {
        0_u8.hash(&mut h);
    }
    h.finish().max(1)
}

impl ViewportTarget {
    pub(crate) fn ensure_size(&mut self, rs: &RenderState, [pw, ph]: [u32; 2]) {
        if self.size_px != [pw, ph] {
            let (ct, cv, dt, dv) = alloc_targets(&self.rd.device, pw, ph);
            rs.renderer.write().update_egui_texture_from_wgpu_texture(
                &self.rd.device,
                &cv,
                wgpu::FilterMode::Linear,
                self.texture_id,
            );
            (
                self.color_tex,
                self.color_view,
                self.depth_tex,
                self.depth_view,
            ) = (ct, cv, dt, dv);
            (self.size_px, self.last_render_sig) = ([pw, ph], 0);
        }
    }

    pub(crate) fn sync_packet(&mut self, doc: &Document) -> bool {
        if doc.revision == self.cached_revision {
            return false;
        }
        let want_ao = doc.display.style == DisplayStyle::Arctic || doc.display.shadows;
        if doc.geom_revision == self.cached_geom_revision
            && self.cached_geom_revision != 0
            && doc.refresh_packet_instances(&mut self.cached_packet)
        {
            (self.composer.ssao.ambient, self.composer.ssao.footprint) = if want_ao {
                self.cached_packet.ambient_and_footprint()
            } else {
                ([0.0; 3], [0.0; 3])
            };
            self.cached_revision = doc.revision;
            return true;
        }
        if let Ok((pkt, _, _)) = doc.build_scene_packet() {
            (self.composer.ssao.ambient, self.composer.ssao.footprint) = if want_ao {
                pkt.ambient_and_footprint()
            } else {
                ([0.0; 3], [0.0; 3])
            };
            (
                self.cached_packet,
                self.cached_revision,
                self.cached_geom_revision,
            ) = (pkt, doc.revision, doc.geom_revision);
            return true;
        }
        false
    }

    /// Render `doc` passively into `rect` without CAD picking/gizmo overlays (used by Stage `Scene3`).
    pub fn draw_passive_rect(
        &mut self,
        ui: &egui::Ui,
        rs: &RenderState,
        rect: egui::Rect,
        doc: &Document,
    ) {
        let ppp = ui.ctx().pixels_per_point().clamp(1.0, 5.0);
        let pw = (rect.width().max(32.0) * ppp).round().clamp(32.0, 8_192.0) as u32;
        let ph = (rect.height().max(32.0) * ppp).round().clamp(32.0, 8_192.0) as u32;
        self.ensure_size(rs, [pw, ph]);
        let _ = self.sync_packet(doc);
        let opts = doc.display.to_render_options();
        let sig = frame_signature(doc, [pw, ph], ppp, &opts, None);
        if sig != self.last_render_sig {
            self.encode_and_submit(ui, doc, &opts, ppp, [pw, ph], None);
            self.last_render_sig = sig;
        }
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter()
            .with_clip_rect(rect)
            .image(self.texture_id, rect, uv, egui::Color32::WHITE);
    }

    pub(crate) fn harvest_pick(
        &mut self,
        rect: egui::Rect,
        doc: &mut Document,
        state: &mut UiState,
    ) {
        let Some(h) = self.picker.poll_harvest(&self.rd) else {
            return;
        };
        match h.kind {
            PickKind::Hover => {
                if apply_harvested_hover(
                    doc,
                    &mut self.cached_packet,
                    &self.rd,
                    &self.composer.gpu,
                    h.hit,
                ) {
                    self.last_render_sig = 0;
                }
            }
            PickKind::Click { shift, ctrl } => {
                if let Some(m) =
                    apply_click_pick(doc, rect, self.last_click_pos, h.hit, h.filter, shift, ctrl)
                {
                    state.push_log(m);
                }
                doc.refresh_packet_flags(&mut self.cached_packet);
                self.composer
                    .gpu
                    .write_instances(&self.rd, &self.cached_packet.instances);
                doc.bump_instance_revision();
            }
        }
    }
}

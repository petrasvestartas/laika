//! Decoupled `StageIntegration` extension trait, dirty-cached `ViewportTarget` helpers
//! (`ensure_size`, `sync_packet`, `draw_passive_rect`), and fallback 3D CAD text painter.

use crate::controls::apply_click_pick;
use crate::hover::apply_harvested_hover;
use crate::picking::alloc_targets;
use crate::state::UiState;
use crate::theme::to_color32;
use crate::viewport::ViewportTarget;
use eframe::egui::{self, Align2, FontId};
use egui_wgpu::RenderState;
use laika_viewer_doc::Document;
use laika_viewer_render::{FrameUniform, GizmoDrawState, PickKind, RenderOptions};
use std::hash::{DefaultHasher, Hash, Hasher};

/// Optional L6 bridge attached by `laika_viewer` (`StageHost`) without coupling `ui-egui` to `stage`.
pub trait StageIntegration {
    /// Render the full-window 3D-Left / 2D-Right Stage presentation; returns `true` while animating.
    fn show_stage(
        &mut self,
        ui: &mut egui::Ui,
        frame: &mut eframe::Frame,
        state: &mut UiState,
    ) -> bool;

    /// Paint 3D `Text` annotations (`$TeX$` & prose) and `View Names` over the CAD viewport.
    fn paint_cad_text(&mut self, painter: &egui::Painter, rect: egui::Rect, doc: &Document);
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
        format!("{:?}", g.active_handle).hash(&mut h);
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
        if doc.geom_revision == self.cached_geom_revision
            && self.cached_geom_revision != 0
            && doc.refresh_packet_instances(&mut self.cached_packet)
        {
            let amb = self.cached_packet.ambient();
            (self.ssao.ambient, self.ssao.footprint) =
                (amb, self.cached_packet.floor_footprint(amb[1]));
            self.cached_revision = doc.revision;
            return true;
        }
        if let Ok((pkt, _, _)) = doc.build_scene_packet() {
            let amb = pkt.ambient();
            (self.ssao.ambient, self.ssao.footprint) = (amb, pkt.floor_footprint(amb[1]));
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
            self.scene_gpu
                .upload(&self.rd, &self.cached_packet, doc.camera.target_mm());
            self.scene_gpu.set_pixels_per_point(ppp);
            self.scene_gpu.prepare_frame_opts(
                &self.rd,
                &doc.camera,
                &doc.cplane,
                [pw, ph],
                &opts,
                None,
            );
            self.encode_and_submit(ui, doc, &opts, ppp, [pw, ph]);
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
                    &self.scene_gpu,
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
                self.scene_gpu
                    .write_instances(&self.rd, &self.cached_packet.instances);
                doc.bump_instance_revision();
            }
        }
    }
}

/// Fallback 3D `Text` & `View Names` overlay when `StageHost` is not attached (e.g. Stage 09 binary).
pub fn paint_fallback_cad_text(painter: &egui::Painter, rect: egui::Rect, doc: &Document) {
    let (ink, halo) = (
        to_color32(doc.theme.ink_primary),
        to_color32(doc.theme.panel_bg),
    );
    for rec in &doc.records {
        if !rec.visible || !doc.is_layer_visible(rec.layer) {
            continue;
        }
        let Some(txt) = rec
            .text
            .as_deref()
            .or_else(|| doc.display.view_names.then_some(rec.name.as_str()))
        else {
            continue;
        };
        let Some(anchor_mm) = entity_label_anchor_mm(doc, rec.id) else {
            continue;
        };
        let Some(pt) = project_mm_to_rect(doc, rect, anchor_mm) else {
            continue;
        };
        let font = FontId::proportional(rec.text_size_pt.unwrap_or(13.5));
        for [dx, dy] in [[-1.0_f32, 0.0], [1.0, 0.0], [0.0, -1.0], [0.0, 1.0]] {
            painter.text(
                pt + egui::vec2(dx, dy),
                Align2::CENTER_CENTER,
                txt,
                font.clone(),
                halo,
            );
        }
        painter.text(pt, Align2::CENTER_CENTER, txt, font, ink);
    }
}

/// Project a world-space `[x, y, z]` mm coordinate onto `rect` in logical `egui` points.
pub fn project_mm_to_rect(doc: &Document, rect: egui::Rect, p_mm: [f64; 3]) -> Option<egui::Pos2> {
    let (vw, vh) = (
        f64::from(rect.width().max(1.0)),
        f64::from(rect.height().max(1.0)),
    );
    let anc = doc.camera.target_mm();
    let mvp = doc.camera.view_proj_anchored(vw / vh, anc);
    let [sx, sy] = laika_viewer_geometry::project_anchored_pixels(p_mm, anc, &mvp, vw, vh)?;
    let pt = egui::pos2(rect.left() + sx as f32, rect.top() + sy as f32);
    rect.contains(pt).then_some(pt)
}

/// World-space `[x, y, z]` mm anchor for an entity's 3D `Text` or `View Names` label.
pub fn entity_label_anchor_mm(
    doc: &Document,
    id: laika_viewer_model::EntityId,
) -> Option<[f64; 3]> {
    let rec = doc.record(id)?;
    let geo = doc.session.get_object(&rec.guid)?;
    if let laika_viewer_geometry::laika_rs::Geometry::Point(pt) = geo {
        let wp = pt.transformed(&doc.world_xform(&rec.guid));
        return Some([wp[0], wp[1], wp[2]]);
    }
    let wb = doc.entity_world_bounds(id)?;
    let c = wb.center();
    Some([c[0], c[1], c[2]])
}

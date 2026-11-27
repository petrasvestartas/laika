//! Offscreen Reverse-Z `Rgba8Unorm` + `Depth32Float` 3D CAD viewport bound to an
//! `egui::TextureId`, handling orbit, pan, cursor-pinned zoom, click picking, and
//! 13-handle Gumball axis drags identically on desktop and browser WebGPU.

use crate::state::UiState;
use eframe::egui::{self, PointerButton, Sense};
use egui_wgpu::RenderState;
use laika_viewer_doc::Document;
use laika_viewer_geometry::laika_rs::AABB;
use laika_viewer_geometry::{Gizmo, GizmoHandle};
use laika_viewer_mesh::{ExtractLimits, extract_geometry};
use laika_viewer_model::EntityId;
use laika_viewer_render::{GizmoDrawState, RenderDevice, SceneGpu, ScenePacket};

/// Live GPU target and pointer-drag state for the central 3D viewport.
pub struct ViewportTarget {
    rd: RenderDevice,
    scene_gpu: SceneGpu,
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
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let scene_gpu = SceneGpu::new(&rd, format);
        let (color_tex, color_view, depth_tex) = alloc_targets(&rd.device, 64, 64);
        let texture_id = render_state.renderer.write().register_native_texture(
            &rd.device,
            &color_view,
            wgpu::FilterMode::Linear,
        );
        Self {
            rd,
            scene_gpu,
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
        let ppp = ui.ctx().pixels_per_point().clamp(1.0, 2.5);
        let pw = ((avail.x.max(32.0)) * ppp).round().clamp(32.0, 3_840.0) as u32;
        let ph = ((avail.y.max(32.0)) * ppp).round().clamp(32.0, 2_160.0) as u32;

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
        let active_gizmo = compute_selection_gizmo(doc, state.show_gizmo);
        self.handle_input(ui, &rect, &response, doc, state, active_gizmo.as_ref());

        if doc.revision != self.cached_revision
            && let Ok((pkt, _, _)) = doc.build_scene_packet()
        {
            self.cached_packet = pkt;
            self.cached_revision = doc.revision;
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
        let bg = doc.theme.viewport_bg.to_f32_array();
        let mut enc = self.rd.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("laika-ui-viewport"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: f64::from(bg[0]),
                            g: f64::from(bg[1]),
                            b: f64::from(bg[2]),
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.scene_gpu
                .draw_into_pass(&mut pass, doc.display.style, doc.display.show_grid);
        }
        self.rd.queue.submit(Some(enc.finish()));
        state.frames_rendered = state.frames_rendered.saturating_add(1);

        ui.painter().image(
            self.texture_id,
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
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
        let vw = f64::from(rect.width().max(1.0));
        let vh = f64::from(rect.height().max(1.0));
        let aspect = vw / vh;
        let mods = ui.input(|i| i.modifiers);

        if response.hovered() {
            let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll_y.abs() > 0.2
                && let Some(pos) = ui.input(|i| i.pointer.hover_pos())
            {
                let ndc_x = (f64::from(pos.x - rect.left()) / vw) * 2.0 - 1.0;
                let ndc_y = 1.0 - (f64::from(pos.y - rect.top()) / vh) * 2.0;
                let factor = (-f64::from(scroll_y) * 0.0025).exp();
                let _ = doc.camera.zoom_at_ndc(factor, ndc_x, ndc_y, aspect);
            }
        }

        // Begin or continue a 3D Gumball handle drag with Primary mouse button!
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

        // Camera orbit (Right-drag or Alt+Left-drag) and pan (Middle-drag or Shift+Right-drag).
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
            let hit = ray_pick_entity(doc, ray.0, ray.1);
            match (hit, mods.shift) {
                (Some(id), true) => doc.selection.toggle(id),
                (Some(id), false) => doc.selection.select_single(id, None),
                (None, false) => doc.selection.clear(),
                (None, true) => {}
            }
            doc.bump_revision();
        }
    }
}

fn pointer_ray(
    doc: &Document,
    rect: &egui::Rect,
    pos: egui::Pos2,
    vw: f64,
    vh: f64,
    aspect: f64,
) -> ([f64; 3], [f64; 3]) {
    let ndc_x = (f64::from(pos.x - rect.left()) / vw) * 2.0 - 1.0;
    let ndc_y = 1.0 - (f64::from(pos.y - rect.top()) / vh) * 2.0;
    doc.camera.screen_ray_mm(ndc_x, ndc_y, aspect)
}

fn compute_selection_gizmo(doc: &Document, enabled: bool) -> Option<Gizmo> {
    if !enabled || doc.selection.selected.is_empty() {
        return None;
    }
    let bounds = doc.selection_or_scene_bounds();
    if !bounds.is_valid() {
        return None;
    }
    let c = bounds.center();
    Some(Gizmo::world_at([c[0], c[1], c[2]]))
}

/// Deterministic slab ray-box picker working identically on native desktop and WASM.
fn ray_pick_entity(doc: &Document, origin: [f64; 3], dir: [f64; 3]) -> Option<EntityId> {
    let world_xforms = doc.session.world_xforms();
    let mut best: Option<(f64, EntityId)> = None;
    for rec in &doc.records {
        if !doc.is_layer_visible(rec.layer) {
            continue;
        }
        let Some(geo) = doc.session.get_object(&rec.guid) else {
            continue;
        };
        let Ok(batch) = extract_geometry(geo, 0, [1.0; 4], [0.0; 4], ExtractLimits::default())
        else {
            continue;
        };
        if !batch.local_bounds.is_valid() {
            continue;
        }
        let mut wb = batch.local_bounds;
        if let Some(xf) = world_xforms.get(&rec.guid) {
            wb.transform(xf);
        }
        if let Some(t) = intersect_ray_aabb(origin, dir, &wb)
            && best.is_none_or(|(bt, _)| t < bt)
        {
            best = Some((t, rec.id));
        }
    }
    best.map(|(_, id)| id)
}

fn intersect_ray_aabb(o: [f64; 3], d: [f64; 3], b: &AABB) -> Option<f64> {
    let min = [b.cx - b.hx - 4.0, b.cy - b.hy - 4.0, b.cz - b.hz - 4.0];
    let max = [b.cx + b.hx + 4.0, b.cy + b.hy + 4.0, b.cz + b.hz + 4.0];
    let mut t_min = 0.0_f64;
    let mut t_max = f64::INFINITY;
    for i in 0..3 {
        if d[i].abs() < 1.0e-12 {
            if o[i] < min[i] || o[i] > max[i] {
                return None;
            }
        } else {
            let inv = 1.0 / d[i];
            let mut t1 = (min[i] - o[i]) * inv;
            let mut t2 = (max[i] - o[i]) * inv;
            if t1 > t2 {
                core::mem::swap(&mut t1, &mut t2);
            }
            t_min = t_min.max(t1);
            t_max = t_max.min(t2);
            if t_min > t_max {
                return None;
            }
        }
    }
    Some(t_min)
}

fn alloc_targets(
    device: &wgpu::Device,
    w: u32,
    h: u32,
) -> (wgpu::Texture, wgpu::TextureView, wgpu::Texture) {
    let color = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("viewport-rgba8"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = color.create_view(&Default::default());
    let depth = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("viewport-depth32f"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    (color, view, depth)
}

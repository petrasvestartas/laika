//! `SceneGpu` frame-uniform preparation and Reverse-Z base, point, ribbon, and gizmo draw passes.

use crate::device::{DisplayStyle, FrameUniform, GRID_INSTANCE_COUNT, RenderDevice, RenderOptions};
use crate::overlay_chunks::{KIND_CURVE, KIND_MARKER, KIND_STROKE};
use crate::packet::GizmoDrawState;
use crate::pass_util::begin_color_pass;
use crate::scene_gpu::SceneGpu;
use laika_viewer_geometry::{CPlane, OrbitCamera};
use laika_viewer_mesh::InstanceRow;

impl SceneGpu {
    pub fn target_format(&self) -> wgpu::TextureFormat {
        self.target_format
    }

    pub fn bind_group_layout(&self) -> &wgpu::BindGroupLayout {
        &self.bind_layout
    }

    pub fn frame_bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
    }

    pub fn set_pixels_per_point(&mut self, ppp: f32) {
        self.pixels_per_point = ppp.clamp(0.5, 8.0);
    }

    pub fn nurbs_bind_group_layout(&self) -> &wgpu::BindGroupLayout {
        self.nurbs.bgl()
    }

    pub(crate) fn opaque_index_count(&self) -> u32 {
        self.opaque_index_count
    }

    pub(crate) fn marker_count(&self) -> u32 {
        self.marker_count
    }

    pub(crate) fn has_point_cloud(&self) -> bool {
        self.has_cloud
    }

    pub fn write_instances(&self, rd: &RenderDevice, rows: &[InstanceRow]) {
        let bytes: &[u8] = bytemuck::cast_slice(rows);
        if !bytes.is_empty() && self.instance_buf.size() >= bytes.len() as u64 {
            rd.queue.write_buffer(&self.instance_buf, 0, bytes);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prepare_frame(
        &mut self,
        rd: &RenderDevice,
        cam: &OrbitCamera,
        cp: &CPlane,
        vw: u32,
        vh: u32,
        style: DisplayStyle,
        opacity: f32,
        sec: Option<[f64; 4]>,
        gizmo: Option<&GizmoDrawState>,
    ) {
        let opts = RenderOptions::from_legacy(style, opacity, sec, true, false);
        self.prepare_frame_opts(rd, cam, cp, [vw, vh], &opts, gizmo);
    }

    pub fn prepare_frame_opts(
        &mut self,
        rd: &RenderDevice,
        cam: &OrbitCamera,
        cp: &CPlane,
        sz: [u32; 2],
        opts: &RenderOptions,
        gs: Option<&GizmoDrawState>,
    ) {
        self.rebase.update(cam.target_mm());
        let (anc, ppp) = (self.rebase.anchor_mm, self.pixels_per_point);
        let ubo = FrameUniform::from_options_ppp(cam, cp, anc, sz, opts, ppp);
        rd.queue
            .write_buffer(&self.frame_buf, 0, bytemuck::bytes_of(&ubo));
        self.gizmo.prepare(rd, gs, cam, anc, sz, ppp);
    }

    pub fn draw_base_pass<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        style: DisplayStyle,
        opacity: f32,
        show_grid: bool,
    ) {
        pass.set_bind_group(0, &self.bind_group, &[]);
        if show_grid {
            self.draw_grid(pass);
        }
        if !style.draws_solids() {
            return;
        }
        let xray = style == DisplayStyle::XRay;
        let trans_pipe = if xray {
            &self.xray_pipe
        } else {
            &self.translucent_pipe
        };
        let opaque_pipe = if xray || opacity < 0.999 {
            trans_pipe
        } else {
            &self.mesh_pipe
        };
        let pulled = self.scene2.pipes.as_ref().map(|p| {
            pass.set_bind_group(1, &p.empty_bg, &[]);
            &p.mesh[if xray {
                2
            } else {
                usize::from(opacity < 0.999)
            }]
        });
        self.draw_solids(pass, [opaque_pipe, trans_pipe], pulled, xray, opacity);
    }

    pub fn draw_grid<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_pipeline(&self.grid_pipe);
        pass.draw(0..6, 0..GRID_INSTANCE_COUNT);
    }

    /// Draw opaque then translucent triangles with `[opaque_pipe, trans_pipe]`, then NURBS surfaces;
    /// with GPU scene v2 the pool's opaque triangles come first, through `pulled`.
    pub fn draw_solids<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        [opaque_pipe, trans_pipe]: [&'a wgpu::RenderPipeline; 2],
        pulled: Option<&'a wgpu::RenderPipeline>,
        xray: bool,
        opacity: f32,
    ) {
        if let Some(pipe) = pulled {
            self.draw_pulled(pass, pipe);
        }
        pass.set_bind_group(0, &self.bind_group, &[]);
        let (total, opaque) = (self.index_count, self.opaque_index_count);
        if total > 0 && self.cull.active() {
            // The cull pass zeroes one pair: compacted survivors, or the full buffer when most survive.
            let args = &self.cull.args_buf;
            pass.set_vertex_buffer(0, self.vertex_buf.slice(..));
            for (ibo, at) in [(&self.cull.out_buf, 0), (&self.index_buf, 40)] {
                pass.set_index_buffer(ibo.slice(..), wgpu::IndexFormat::Uint32);
                if opaque > 0 {
                    pass.set_pipeline(opaque_pipe);
                    pass.draw_indexed_indirect(args, at);
                }
                if total > opaque {
                    pass.set_pipeline(trans_pipe);
                    pass.draw_indexed_indirect(args, at + 20);
                }
            }
        } else if total > 0 {
            pass.set_vertex_buffer(0, self.vertex_buf.slice(..));
            pass.set_index_buffer(self.index_buf.slice(..), wgpu::IndexFormat::Uint32);
            if opaque > 0 {
                pass.set_pipeline(opaque_pipe);
                pass.draw_indexed(0..opaque, 0, 0..1);
            }
            if total > opaque {
                pass.set_pipeline(trans_pipe);
                pass.draw_indexed(opaque..total, 0, 0..1);
            }
        }
        self.nurbs
            .draw_surfaces(pass, &self.bind_group, xray, opacity);
    }

    pub fn draw_opaque_triangles<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        if self.opaque_index_count > 0 {
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.vertex_buf.slice(..));
            pass.set_index_buffer(self.index_buf.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.opaque_index_count, 0, 0..1);
        }
    }

    pub fn draw_points_pass<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        if self.marker_count > 0 {
            pass.set_bind_group(0, &self.bind_group, &[]);
            if self.draw_culled(pass, KIND_MARKER, 1, &self.point_pipe) {
                return;
            }
            pass.set_pipeline(&self.point_pipe);
            for (buf, cnt) in &self.marker_chunks {
                if *cnt > 0 {
                    pass.set_vertex_buffer(0, buf.slice(..));
                    pass.draw(0..4, 0..*cnt);
                }
            }
        }
    }

    /// Encode screen-space AA strokes and NURBS curves, caching `"rib-depth-bg"` across frames.
    pub fn encode_overlay_pass(
        &mut self,
        dev: &wgpu::Device,
        enc: &mut wgpu::CommandEncoder,
        color_view: &wgpu::TextureView,
        depth_view: &wgpu::TextureView,
    ) {
        if self.stroke_count == 0 && self.nurbs.curve_segs() == 0 {
            return;
        }
        if self
            .depth_bg
            .as_ref()
            .is_none_or(|(cached, _)| cached != depth_view)
        {
            let bg = dev.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("rib-depth-bg"),
                layout: &self.depth_bgl,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(depth_view),
                }],
            });
            self.depth_bg = Some((depth_view.clone(), bg));
        }
        let Some((_, dbg)) = &self.depth_bg else {
            return;
        };
        let mut pass = begin_color_pass(enc, "ribbon-overlay", color_view, false);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_bind_group(1, dbg, &[]);
        if self.stroke_count > 0 && !self.draw_culled(&mut pass, KIND_STROKE, 2, &self.ribbon_pipe)
        {
            pass.set_pipeline(&self.ribbon_pipe);
            for (buf, cnt) in &self.stroke_chunks {
                if *cnt > 0 {
                    pass.set_vertex_buffer(0, buf.slice(..));
                    pass.draw(0..9, 0..*cnt);
                }
            }
        }
        if self.overlay.live[2] {
            self.nurbs.bind_curves(&mut pass, &self.bind_group, dbg);
            self.draw_culled(&mut pass, KIND_CURVE, 3, self.nurbs.curve_pipe());
        } else {
            self.nurbs.draw_curves(&mut pass, &self.bind_group, dbg);
        }
    }

    pub fn draw_gizmo_pass(&self, enc: &mut wgpu::CommandEncoder, color_view: &wgpu::TextureView) {
        self.gizmo.draw(enc, &self.bind_group, color_view);
    }
}

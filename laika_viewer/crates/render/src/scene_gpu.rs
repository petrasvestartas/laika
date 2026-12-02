//! `SceneGpu`: paged `wgpu` geometry buffers, shader NURBS (`NurbsGpuPass`), Reverse-Z CAD passes, and Gumball overlay.

use crate::device::{DisplayStyle, FrameUniform, GRID_INSTANCE_COUNT, RenderDevice, RenderOptions};
use crate::nurbs_pass::NurbsGpuPass;
use crate::packet::GizmoOverlayGpu;
pub use crate::packet::{GizmoDrawState, ScenePacket};
use crate::pass_util::tex_bgl_entry;
pub use crate::pipelines::DEPTH_FORMAT;
use crate::pipelines::{
    bgl_entry, build_pipeline, empty_buf, make_bind_group, marker_vbo_layout, mesh_vbo_layout,
    stroke_vbo_layout, upload_or_dummy,
};
use crate::shaders::{GRID_WGSL, MESH_WGSL, POINT_WGSL, RIBBON_WGSL};
use bytemuck::Zeroable;
use laika_viewer_geometry::{CPlane, OrbitCamera};
use laika_viewer_mesh::{AnchorRebase, InstanceRow};

/// GPU-resident buffers and cached pipelines for a `wgpu::TextureFormat`.
pub struct SceneGpu {
    target_format: wgpu::TextureFormat,
    frame_buf: wgpu::Buffer,
    pub(crate) instance_buf: wgpu::Buffer,
    translation_buf: wgpu::Buffer,
    pub(crate) vertex_buf: wgpu::Buffer,
    pub(crate) index_buf: wgpu::Buffer,
    pub(crate) stroke_chunks: Vec<(wgpu::Buffer, u32)>,
    pub(crate) marker_chunks: Vec<(wgpu::Buffer, u32)>,
    pub(crate) nurbs: NurbsGpuPass,
    bind_layout: wgpu::BindGroupLayout,
    pub(crate) depth_bgl: wgpu::BindGroupLayout,
    pub(crate) bind_group: wgpu::BindGroup,
    grid_pipe: wgpu::RenderPipeline,
    mesh_pipe: wgpu::RenderPipeline,
    translucent_pipe: wgpu::RenderPipeline,
    xray_pipe: wgpu::RenderPipeline,
    pub(crate) ribbon_pipe: wgpu::RenderPipeline,
    pub(crate) point_pipe: wgpu::RenderPipeline,
    pub(crate) gizmo: GizmoOverlayGpu,
    caps: [usize; 2],
    pub(crate) counts: [u32; 4], // [index_count, opaque_index_count, stroke_count, marker_count]
    revs: [u64; 3],              // [revision, geom_revision, doc_id]
    pixels_per_point: f32,
    pub(crate) has_cloud: bool,
    world_translations_mm: Vec<[f64; 3]>,
    pub solid_min_z_mm: Option<f64>,
    pub rebase: AnchorRebase,
}

impl SceneGpu {
    pub fn new(rd: &RenderDevice, fmt: wgpu::TextureFormat) -> Self {
        let dev = &rd.device;
        let ro = wgpu::BufferBindingType::Storage { read_only: true };
        let entries = [
            bgl_entry(0, wgpu::BufferBindingType::Uniform),
            bgl_entry(1, ro),
            bgl_entry(2, ro),
        ];
        let bind_layout = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bgl"),
            entries: &entries,
        });
        let depth_bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rib-depth-bgl"),
            entries: &[tex_bgl_entry(0, wgpu::TextureSampleType::Depth)],
        });
        let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pipe-layout"),
            bind_group_layouts: &[Some(&bind_layout)],
            immediate_size: 0,
        });
        let rib_pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("rib-layout"),
            bind_group_layouts: &[Some(&bind_layout), Some(&depth_bgl)],
            immediate_size: 0,
        });
        let ssbo = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
        let ubo_u = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
        let frame_buf = upload_or_dummy(dev, "frame-ubo", &[FrameUniform::zeroed()], ubo_u, 304);
        let instance_buf =
            upload_or_dummy(dev, "instances-ssbo", &[InstanceRow::default()], ssbo, 112);
        let translation_buf = upload_or_dummy(dev, "translations-ssbo", &[[0.0_f32; 4]], ssbo, 16);
        let bind_group = make_bind_group(
            dev,
            &bind_layout,
            &frame_buf,
            &instance_buf,
            &translation_buf,
        );
        let gizmo = GizmoOverlayGpu::new(dev, &bind_layout, fmt);
        let nurbs = NurbsGpuPass::new(dev, &bind_layout, &depth_bgl, fmt);
        let (vbo, mv, sv, pv) = (
            wgpu::BufferUsages::VERTEX,
            [mesh_vbo_layout()],
            [stroke_vbo_layout()],
            [marker_vbo_layout()],
        );
        let bp = |l, w, b: &[wgpu::VertexBufferLayout<'_>], dw, ab| {
            build_pipeline(dev, &pl, l, w, b, fmt, dw, ab)
        };
        let ribbon_pipe =
            build_pipeline(dev, &rib_pl, "ribbon", RIBBON_WGSL, &sv, fmt, false, true);
        Self {
            target_format: fmt,
            frame_buf,
            instance_buf,
            translation_buf,
            vertex_buf: empty_buf(dev, "mesh-vbo", vbo, 24),
            index_buf: empty_buf(dev, "mesh-ibo", wgpu::BufferUsages::INDEX, 16),
            stroke_chunks: vec![(empty_buf(dev, "stroke-vbo", vbo, 48), 0)],
            marker_chunks: vec![(empty_buf(dev, "marker-vbo", vbo, 32), 0)],
            nurbs,
            bind_layout,
            depth_bgl,
            bind_group,
            grid_pipe: bp("grid", GRID_WGSL, &[], false, true),
            mesh_pipe: bp("mesh", MESH_WGSL, &mv, true, false),
            translucent_pipe: bp("trans", MESH_WGSL, &mv, false, true),
            xray_pipe: bp("xray", MESH_WGSL, &mv, false, true),
            ribbon_pipe,
            point_pipe: bp("point", POINT_WGSL, &pv, true, false),
            gizmo,
            caps: [1, 1],
            counts: [0; 4],
            revs: [0; 3],
            pixels_per_point: 1.0,
            has_cloud: false,
            world_translations_mm: Vec::new(),
            solid_min_z_mm: None,
            rebase: AnchorRebase::default(),
        }
    }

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

    pub fn upload(&mut self, rd: &RenderDevice, pkt: &ScenePacket, camera_target_mm: [f64; 3]) {
        let dev = &rd.device;
        let same_doc = pkt.doc_id == self.revs[2];
        let inst_changed = !same_doc || pkt.revision != self.revs[0] || pkt.revision == 0;
        let geom_changed = !same_doc
            || pkt.geom_revision != self.revs[1]
            || (pkt.geom_revision == 0 && inst_changed)
            || pkt.instances.len() > self.caps[0];
        let anchor_changed = self.rebase.update(camera_target_mm);
        let mut rebind = false;
        if geom_changed {
            let up = pkt.upload_buffers(dev);
            (self.instance_buf, self.vertex_buf, self.index_buf) =
                (up.instance_buf, up.vertex_buf, up.index_buf);
            (self.stroke_chunks, self.marker_chunks, self.caps[0]) =
                (up.stroke_chunks, up.marker_chunks, up.instance_cap);
            self.nurbs.upload(dev, &pkt.nurbs);
            self.counts = up.counts;
            self.has_cloud =
                pkt.has_point_cloud || pkt.markers.first().is_some_and(|m| m.radius_px < 0.0);
            (self.revs[1], self.revs[2], rebind) = (pkt.geom_revision, pkt.doc_id, true);
        } else if inst_changed {
            self.write_instances(rd, &pkt.instances);
        }
        if geom_changed || inst_changed {
            (self.revs[0], self.solid_min_z_mm) = (pkt.revision, pkt.solid_min_z_mm);
            self.world_translations_mm
                .clone_from(&pkt.world_translations_mm);
        }
        if geom_changed || inst_changed || anchor_changed {
            let reb = if self.world_translations_mm.is_empty() {
                vec![[0.0_f32; 4]]
            } else {
                self.rebase.rebase_translations(&self.world_translations_mm)
            };
            if reb.len() == self.caps[1] && !rebind {
                rd.queue
                    .write_buffer(&self.translation_buf, 0, bytemuck::cast_slice(&reb));
            } else {
                let ssbo = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
                self.translation_buf = upload_or_dummy(dev, "translations-ssbo", &reb, ssbo, 16);
                (self.caps[1], rebind) = (reb.len(), true);
            }
            if rebind {
                self.bind_group = make_bind_group(
                    dev,
                    &self.bind_layout,
                    &self.frame_buf,
                    &self.instance_buf,
                    &self.translation_buf,
                );
            }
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
            pass.set_pipeline(&self.grid_pipe);
            pass.draw(0..6, 0..GRID_INSTANCE_COUNT);
        }
        if !style.draws_solids() {
            return;
        }
        let xray = style == DisplayStyle::XRay;
        let tp = if xray {
            &self.xray_pipe
        } else {
            &self.translucent_pipe
        };
        let [total, opaque, _, _] = self.counts;
        if total > 0 {
            pass.set_vertex_buffer(0, self.vertex_buf.slice(..));
            pass.set_index_buffer(self.index_buf.slice(..), wgpu::IndexFormat::Uint32);
            if opaque > 0 {
                pass.set_pipeline(if xray || opacity < 0.999 {
                    tp
                } else {
                    &self.mesh_pipe
                });
                pass.draw_indexed(0..opaque, 0, 0..1);
            }
            if total > opaque {
                pass.set_pipeline(tp);
                pass.draw_indexed(opaque..total, 0, 0..1);
            }
        }
        self.nurbs
            .draw_surfaces(pass, &self.bind_group, xray, opacity);
    }
}

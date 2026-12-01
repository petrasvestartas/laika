//! `SceneGpu`: manages `wgpu` uniform/storage/vertex buffers, camera-rebased `[f32; 4]`
//! translations, Reverse-Z CAD passes, and `4x MSAA` 3D Gumball overlay compositing.

use crate::device::{DisplayStyle, FrameUniform, GRID_INSTANCE_COUNT, RenderDevice};
use crate::packet::GizmoOverlayGpu;
pub use crate::packet::{GizmoDrawState, ScenePacket};
pub use crate::pipelines::DEPTH_FORMAT;
use crate::pipelines::{
    bgl_entry, build_pipeline, empty_buf, make_bind_group, marker_vbo_layout, mesh_vbo_layout,
    stroke_vbo_layout, upload_or_dummy,
};
use crate::shaders::{GRID_WGSL, MESH_WGSL, POINT_WGSL, RIBBON_WGSL};
use bytemuck::Zeroable;
use laika_viewer_geometry::{CPlane, OrbitCamera};
use laika_viewer_mesh::{AnchorRebase, InstanceRow};
use wgpu::util::DeviceExt;

/// GPU-resident buffers and cached pipelines for a `wgpu::TextureFormat`.
pub struct SceneGpu {
    target_format: wgpu::TextureFormat,
    frame_buf: wgpu::Buffer,
    instance_buf: wgpu::Buffer,
    translation_buf: wgpu::Buffer,
    vertex_buf: wgpu::Buffer,
    index_buf: wgpu::Buffer,
    stroke_buf: wgpu::Buffer,
    marker_buf: wgpu::Buffer,
    bind_layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    grid_pipe: wgpu::RenderPipeline,
    mesh_pipe: wgpu::RenderPipeline,
    translucent_pipe: wgpu::RenderPipeline,
    xray_pipe: wgpu::RenderPipeline,
    ribbon_pipe: wgpu::RenderPipeline,
    point_pipe: wgpu::RenderPipeline,
    gizmo: GizmoOverlayGpu,
    index_count: u32,
    stroke_count: u32,
    marker_count: u32,
    pixels_per_point: f32,
    uploaded_revision: u64,
    world_translations_mm: Vec<[f64; 3]>,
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
        let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pipe-layout"),
            bind_group_layouts: &[Some(&bind_layout)],
            immediate_size: 0,
        });

        let init = |label, bytes: &[u8], usage| {
            dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytes,
                usage,
            })
        };
        let ssbo = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
        let ubo_usage = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
        let frame_buf = init("frame-ubo", bytemuck::bytes_of(&FrameUniform::zeroed()), ubo_usage);
        let def_row = [InstanceRow::default()];
        let instance_buf = init("instances-ssbo", bytemuck::cast_slice(&def_row), ssbo);
        let translation_buf = init("trans-ssbo", bytemuck::cast_slice(&[[0.0_f32; 4]]), ssbo);
        let bgl = &bind_layout;
        let bind_group = make_bind_group(dev, bgl, &frame_buf, &instance_buf, &translation_buf);
        let gizmo = GizmoOverlayGpu::new(dev, &bind_layout, fmt);
        let (vbo, mv, sv, pv) = (
            wgpu::BufferUsages::VERTEX,
            [mesh_vbo_layout()],
            [stroke_vbo_layout()],
            [marker_vbo_layout()],
        );

        Self {
            target_format: fmt,
            frame_buf,
            instance_buf,
            translation_buf,
            vertex_buf: empty_buf(dev, "mesh-vbo", vbo, 24),
            index_buf: empty_buf(dev, "mesh-ibo", wgpu::BufferUsages::INDEX, 16),
            stroke_buf: empty_buf(dev, "stroke-vbo", vbo, 48),
            marker_buf: empty_buf(dev, "marker-vbo", vbo, 32),
            bind_layout,
            bind_group,
            grid_pipe: build_pipeline(dev, &pl, "grid", GRID_WGSL, &[], fmt, false, true),
            mesh_pipe: build_pipeline(dev, &pl, "mesh", MESH_WGSL, &mv, fmt, true, false),
            translucent_pipe: build_pipeline(dev, &pl, "trans", MESH_WGSL, &mv, fmt, true, true),
            xray_pipe: build_pipeline(dev, &pl, "xray", MESH_WGSL, &mv, fmt, false, true),
            ribbon_pipe: build_pipeline(dev, &pl, "ribbon", RIBBON_WGSL, &sv, fmt, false, true),
            point_pipe: build_pipeline(dev, &pl, "point", POINT_WGSL, &pv, fmt, false, true),
            gizmo,
            index_count: 0,
            stroke_count: 0,
            marker_count: 0,
            pixels_per_point: 1.0,
            uploaded_revision: 0,
            world_translations_mm: Vec::new(),
            rebase: AnchorRebase::default(),
        }
    }

    pub fn target_format(&self) -> wgpu::TextureFormat {
        self.target_format
    }

    pub fn set_pixels_per_point(&mut self, ppp: f32) {
        self.pixels_per_point = ppp.clamp(0.5, 8.0);
    }

    pub fn upload(&mut self, rd: &RenderDevice, pkt: &ScenePacket, camera_target_mm: [f64; 3]) {
        let dev = &rd.device;
        let rev_changed = pkt.revision != self.uploaded_revision || pkt.revision == 0;
        let anchor_changed = self.rebase.update(camera_target_mm);
        if rev_changed {
            self.uploaded_revision = pkt.revision;
            self.world_translations_mm
                .clone_from(&pkt.world_translations_mm);
            let up = pkt.upload_buffers(dev);
            (self.instance_buf, self.vertex_buf, self.index_buf) =
                (up.instance_buf, up.vertex_buf, up.index_buf);
            (self.stroke_buf, self.marker_buf) = (up.stroke_buf, up.marker_buf);
            (self.index_count, self.stroke_count, self.marker_count) =
                (up.index_count, up.stroke_count, up.marker_count);
        }
        if rev_changed || anchor_changed {
            let reb = if self.world_translations_mm.is_empty() {
                vec![[0.0_f32; 4]]
            } else {
                self.rebase.rebase_translations(&self.world_translations_mm)
            };
            let ssbo = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
            self.translation_buf = upload_or_dummy(dev, "translations-ssbo", &reb, ssbo, 16);
            let (fb, ib, tb) = (&self.frame_buf, &self.instance_buf, &self.translation_buf);
            self.bind_group = make_bind_group(dev, &self.bind_layout, fb, ib, tb);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prepare_frame(
        &mut self,
        rd: &RenderDevice,
        cam: &OrbitCamera,
        cplane: &CPlane,
        vw: u32,
        vh: u32,
        style: DisplayStyle,
        opacity: f32,
        sec: Option<[f64; 4]>,
        gizmo_state: Option<&GizmoDrawState>,
    ) {
        self.rebase.update(cam.target_mm());
        let ubo = FrameUniform::from_camera(
            cam,
            cplane,
            self.rebase.anchor_mm,
            [vw, vh],
            style,
            opacity,
            sec,
        );
        rd.queue
            .write_buffer(&self.frame_buf, 0, bytemuck::bytes_of(&ubo));
        self.gizmo.prepare(
            rd,
            gizmo_state,
            cam,
            self.rebase.anchor_mm,
            [vw, vh],
            self.pixels_per_point,
        );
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
        if style.draws_solids() && self.index_count > 0 {
            let pipe = match (style == DisplayStyle::XRay, opacity < 0.999) {
                (true, _) => &self.xray_pipe,
                (false, true) => &self.translucent_pipe,
                (false, false) => &self.mesh_pipe,
            };
            pass.set_pipeline(pipe);
            pass.set_vertex_buffer(0, self.vertex_buf.slice(..));
            pass.set_index_buffer(self.index_buf.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.index_count, 0, 0..1);
        }
    }

    pub fn draw_overlay_pass<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, style: DisplayStyle) {
        pass.set_bind_group(0, &self.bind_group, &[]);
        if (style.draws_edges() || self.index_count == 0) && self.stroke_count > 0 {
            pass.set_pipeline(&self.ribbon_pipe);
            pass.set_vertex_buffer(0, self.stroke_buf.slice(..));
            pass.draw(0..9, 0..self.stroke_count);
        }
        if self.marker_count > 0 {
            pass.set_pipeline(&self.point_pipe);
            pass.set_vertex_buffer(0, self.marker_buf.slice(..));
            pass.draw(0..6, 0..self.marker_count);
        }
    }

    /// Render the 3D Gumball into its `4x MSAA` depth-cleared (`0.0`) tile and composite on top.
    pub fn draw_gizmo_pass(&self, enc: &mut wgpu::CommandEncoder, color_view: &wgpu::TextureView) {
        self.gizmo.draw(enc, &self.bind_group, color_view);
    }

    pub fn write_instances(&self, rd: &RenderDevice, rows: &[InstanceRow]) {
        if !rows.is_empty() {
            rd.queue
                .write_buffer(&self.instance_buf, 0, bytemuck::cast_slice(rows));
        }
    }

    pub fn buffers_for_pick(&self) -> (&wgpu::BindGroup, [&wgpu::Buffer; 4], [u32; 3]) {
        let (vb, ib, sb, mb) = (
            &self.vertex_buf,
            &self.index_buf,
            &self.stroke_buf,
            &self.marker_buf,
        );
        let cnts = [self.index_count, self.stroke_count, self.marker_count];
        (&self.bind_group, [vb, ib, sb, mb], cnts)
    }

    pub fn bind_group_layout(&self) -> &wgpu::BindGroupLayout {
        &self.bind_layout
    }
}

//! CPU-to-GPU scene batch (`ScenePacket`), GPU buffer upload helpers (`UploadedGeometry`),
//! and constant-screen-size 3D Gumball handle segment builder (`GizmoDrawState`).

use crate::pipelines::upload_or_dummy;
use laika_viewer_geometry::{Gizmo, GizmoAxis, GizmoHandle, OrbitCamera};
use laika_viewer_mesh::{
    AnchorRebase, GpuVertex, InstanceRow, MarkerDot, NO_FACING, StrokeSegment, pack_rgba8,
};
use wgpu::util::DeviceExt;

/// CPU-side scene batch assembled by `Document` and synchronized to `SceneGpu`.
#[derive(Clone, Debug, Default)]
pub struct ScenePacket {
    pub revision: u64,
    pub vertices: Vec<GpuVertex>,
    pub indices: Vec<u32>,
    pub opaque_index_count: u32,
    pub has_translucent: bool,
    pub solid_min_z_mm: Option<f64>,
    pub strokes: Vec<StrokeSegment>,
    pub markers: Vec<MarkerDot>,
    pub instances: Vec<InstanceRow>,
    pub world_translations_mm: Vec<[f64; 3]>,
}

/// Optional 3D Gumball overlay state for the current frame.
#[derive(Clone, Debug)]
pub struct GizmoDrawState {
    pub gizmo: Gizmo,
    pub active_handle: Option<GizmoHandle>,
}

pub(crate) struct UploadedGeometry {
    pub instance_buf: wgpu::Buffer,
    pub vertex_buf: wgpu::Buffer,
    pub index_buf: wgpu::Buffer,
    pub stroke_buf: wgpu::Buffer,
    pub marker_buf: wgpu::Buffer,
    pub index_count: u32,
    pub opaque_index_count: u32,
    pub stroke_count: u32,
    pub marker_count: u32,
}

impl ScenePacket {
    pub(crate) fn upload_buffers(&self, dev: &wgpu::Device) -> UploadedGeometry {
        let rows = if self.instances.is_empty() {
            vec![InstanceRow::default()]
        } else {
            self.instances.clone()
        };
        let instance_buf = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("instances-ssbo"),
            contents: bytemuck::cast_slice(&rows),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });
        let vbo = wgpu::BufferUsages::VERTEX;
        let ibo = wgpu::BufferUsages::INDEX;
        let total_idx = self.indices.len() as u32;
        let opaque_idx = if self.has_translucent || self.opaque_index_count > 0 {
            self.opaque_index_count.min(total_idx)
        } else {
            total_idx
        };
        UploadedGeometry {
            instance_buf,
            vertex_buf: upload_or_dummy(dev, "mesh-vbo", &self.vertices, vbo, 24),
            index_buf: upload_or_dummy(dev, "mesh-ibo", &self.indices, ibo, 16),
            stroke_buf: upload_or_dummy(dev, "stroke-vbo", &self.strokes, vbo, 48),
            marker_buf: upload_or_dummy(dev, "marker-vbo", &self.markers, vbo, 32),
            index_count: total_idx,
            opaque_index_count: opaque_idx,
            stroke_count: self.strokes.len() as u32,
            marker_count: self.markers.len() as u32,
        }
    }
}

pub(crate) fn upload_rebased_translations(
    dev: &wgpu::Device,
    rebase: &AnchorRebase,
    world_translations_mm: &[[f64; 3]],
) -> wgpu::Buffer {
    let rebased = if world_translations_mm.is_empty() {
        vec![[0.0_f32; 4]]
    } else {
        rebase.rebase_translations(world_translations_mm)
    };
    dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("translations-ssbo"),
        contents: bytemuck::cast_slice(&rebased),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
    })
}

pub(crate) fn build_gizmo_segments(
    gs: &GizmoDrawState,
    camera: &OrbitCamera,
    vh: f64,
    anchor_mm: [f64; 3],
) -> Vec<StrokeSegment> {
    let arm = gs.gizmo.arm_length_mm(camera, vh);
    let o = [
        (gs.gizmo.origin_mm[0] - anchor_mm[0]) as f32,
        (gs.gizmo.origin_mm[1] - anchor_mm[1]) as f32,
        (gs.gizmo.origin_mm[2] - anchor_mm[2]) as f32,
    ];
    let palette = [
        [0.84, 0.22, 0.20, 1.0],
        [0.15, 0.62, 0.31, 1.0],
        [0.18, 0.44, 0.84, 1.0],
    ];
    let mut out = Vec::with_capacity(3);
    for axis in GizmoAxis::ALL {
        let dir = gs.gizmo.axes[axis.index()];
        let tip = [
            o[0] + (dir[0] * arm) as f32,
            o[1] + (dir[1] * arm) as f32,
            o[2] + (dir[2] * arm) as f32,
        ];
        let h = GizmoHandle::Translate(axis);
        out.push(StrokeSegment {
            p0: o,
            width_px: 3.0,
            p1: tip,
            object_row: h.shader_id(),
            color_rgba: pack_rgba8(palette[axis.index()]),
            head_kind: 1,
            sub_id: u32::from(gs.active_handle == Some(h)),
            facing_oct: NO_FACING,
        });
    }
    out
}

pub(crate) fn tex_bgl_entry(
    binding: u32,
    sample_type: wgpu::TextureSampleType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

pub(crate) fn create_tex_2d(
    dev: &wgpu::Device,
    label: &str,
    w: u32,
    h: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    dev.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

pub(crate) fn begin_color_pass<'a>(
    enc: &'a mut wgpu::CommandEncoder,
    label: &'a str,
    view: &'a wgpu::TextureView,
    clear_zero: bool,
) -> wgpu::RenderPass<'a> {
    let load = if clear_zero {
        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
    } else {
        wgpu::LoadOp::Load
    };
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_entry_pipeline(
    dev: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    vs: &str,
    fs: &str,
    buffers: &[wgpu::VertexBufferLayout<'_>],
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
    use_depth: bool,
) -> wgpu::RenderPipeline {
    dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fs),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vs),
            buffers,
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fs),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: use_depth.then_some(wgpu::DepthStencilState {
            format: crate::pipelines::DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

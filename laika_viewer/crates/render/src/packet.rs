//! CPU-to-GPU scene batch (`ScenePacket`), `ambient` radius estimation, GPU buffer upload
//! (`UploadedGeometry`), and `SectionPass` pipeline helpers.

pub(crate) use crate::gizmo_gpu::GizmoOverlayGpu;
use crate::pipelines::upload_or_dummy;
use laika_viewer_geometry::{Gizmo, GizmoHandle};
use laika_viewer_mesh::{FLAG_HIDDEN, GpuVertex, InstanceRow, MarkerDot, StrokeSegment};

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

impl ScenePacket {
    /// The Session Viewer's contact shading scale: every solid's radius is 5% of its world box's half-diagonal. Returns
    /// `[radius the solids covering half the area have (creases), largest radius (ground shadow), lowest point]`, in mm:
    /// one radius for the whole picture, weighted by area so that many small pins do not set the members' shading.
    pub fn ambient(&self) -> [f64; 3] {
        let mut boxes = vec![([f64::MAX; 3], [f64::MIN; 3]); self.instances.len()];
        for v in &self.vertices {
            let row = v.object_row as usize;
            let (Some(inst), Some(t)) = (
                self.instances.get(row),
                self.world_translations_mm.get(row),
            ) else {
                continue;
            };
            if inst.flags & FLAG_HIDDEN != 0 {
                continue;
            }
            let (m, p) = (&inst.model, v.position);
            for k in 0..3 {
                let w = f64::from(m[k] * p[0] + m[4 + k] * p[1] + m[8 + k] * p[2]) + t[k];
                boxes[row].0[k] = boxes[row].0[k].min(w);
                boxes[row].1[k] = boxes[row].1[k].max(w);
            }
        }
        let placed = boxes.iter().filter(|(lo, hi)| lo[0] <= hi[0]);
        let mut radii: Vec<f64> = placed
            .clone()
            .map(|(lo, hi)| {
                (0.025 * (0..3).map(|k| (hi[k] - lo[k]).powi(2)).sum::<f64>().sqrt()).max(0.01)
            })
            .collect();
        if radii.is_empty() {
            return [0.0; 3];
        }
        radii.sort_by(f64::total_cmp);
        let floor = placed.map(|(lo, _)| lo[2]).fold(f64::MAX, f64::min);
        let half = 0.5 * radii.iter().map(|r| r * r).sum::<f64>();
        let mut area = 0.0;
        let crease = radii.iter().find(|r| {
            area += *r * *r;
            area >= half
        });
        [*crease.unwrap_or(&radii[0]), radii[radii.len() - 1], floor]
    }

    pub(crate) fn upload_buffers(&self, dev: &wgpu::Device) -> UploadedGeometry {
        let rows = if self.instances.is_empty() {
            vec![InstanceRow::default()]
        } else {
            self.instances.clone()
        };
        let ssbo = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
        let (vbo, ibo) = (wgpu::BufferUsages::VERTEX, wgpu::BufferUsages::INDEX);
        let total_idx = self.indices.len() as u32;
        let opaque_idx = if self.has_translucent || self.opaque_index_count > 0 {
            self.opaque_index_count.min(total_idx)
        } else {
            total_idx
        };
        UploadedGeometry {
            instance_buf: upload_or_dummy(dev, "instances-ssbo", &rows, ssbo, 112),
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

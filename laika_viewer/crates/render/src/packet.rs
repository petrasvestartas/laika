//! CPU-to-GPU scene batch (`ScenePacket`), `O(instances)` `ambient` radius & XY footprint
//! estimation, GPU buffer upload (`UploadedGeometry`), and `SectionPass` pipeline helpers.

pub(crate) use crate::gizmo_gpu::GizmoOverlayGpu;
use crate::pipelines::upload_or_dummy;
use laika_viewer_geometry::{Gizmo, GizmoHandle};
use laika_viewer_mesh::{
    FLAG_CLIPPING_PLANE, FLAG_HIDDEN, GpuVertex, InstanceRow, MarkerDot, StrokeSegment,
};

#[derive(Clone, Debug, Default)]
pub struct ScenePacket {
    pub revision: u64,
    pub geom_revision: u64,
    pub vertices: Vec<GpuVertex>,
    pub indices: Vec<u32>,
    pub opaque_index_count: u32,
    pub has_translucent: bool,
    pub solid_min_z_mm: Option<f64>,
    pub strokes: Vec<StrokeSegment>,
    pub markers: Vec<MarkerDot>,
    pub instances: Vec<InstanceRow>,
    pub world_translations_mm: Vec<[f64; 3]>,
    pub local_bounds: Vec<Option<([f64; 3], [f64; 3])>>,
    pub solid_rows: Vec<bool>,
}

impl ScenePacket {
    /// Arvo exact `O(1)` affine transformation of `local_bounds[row]` into world space (`mm`).
    pub fn row_world_bounds(&self, row: usize) -> Option<([f64; 3], [f64; 3])> {
        let ([x0, y0, z0], [x1, y1, z1]) = (*self.local_bounds.get(row)?)?;
        let (inst, &t) = (
            self.instances.get(row)?,
            self.world_translations_mm.get(row)?,
        );
        let m = &inst.model;
        let (mut lo, mut hi) = ([0.0_f64; 3], [0.0_f64; 3]);
        for k in 0..3 {
            let (ax0, ax1) = (f64::from(m[k]) * x0, f64::from(m[k]) * x1);
            let (ay0, ay1) = (f64::from(m[4 + k]) * y0, f64::from(m[4 + k]) * y1);
            let (az0, az1) = (f64::from(m[8 + k]) * z0, f64::from(m[8 + k]) * z1);
            lo[k] = ax0.min(ax1) + ay0.min(ay1) + az0.min(az1) + t[k];
            hi[k] = ax0.max(ax1) + ay0.max(ay1) + az0.max(az1) + t[k];
        }
        (lo[0] <= hi[0]).then_some((lo, hi))
    }

    fn visible_solid_boxes(&self) -> Vec<([f64; 3], [f64; 3])> {
        if self.local_bounds.len() == self.instances.len()
            && self.solid_rows.len() == self.instances.len()
        {
            return (0..self.instances.len())
                .filter(|&r| {
                    self.solid_rows[r]
                        && (self.instances[r].flags & (FLAG_HIDDEN | FLAG_CLIPPING_PLANE)) == 0
                })
                .filter_map(|r| self.row_world_bounds(r))
                .collect();
        }
        let mut boxes = vec![([f64::MAX; 3], [f64::MIN; 3]); self.instances.len()];
        for v in &self.vertices {
            let r = v.object_row as usize;
            if let (Some(inst), Some(t)) =
                (self.instances.get(r), self.world_translations_mm.get(r))
                && inst.flags & FLAG_HIDDEN == 0
            {
                let (m, p) = (&inst.model, v.position);
                for k in 0..3 {
                    let w = f64::from(m[k] * p[0] + m[4 + k] * p[1] + m[8 + k] * p[2]) + t[k];
                    (boxes[r].0[k], boxes[r].1[k]) = (boxes[r].0[k].min(w), boxes[r].1[k].max(w));
                }
            }
        }
        boxes
            .into_iter()
            .filter(|(lo, hi)| lo[0] <= hi[0])
            .collect()
    }

    /// Session Viewer contact shading scale (`O(instances)` when `local_bounds` are present):
    /// `[area-median crease radius, max ground-shadow radius, lowest solid Z]` in `mm`.
    pub fn ambient(&self) -> [f64; 3] {
        let placed = self.visible_solid_boxes();
        let mut radii: Vec<f64> = placed
            .iter()
            .map(|(lo, hi)| {
                (0.025 * (0..3).map(|k| (hi[k] - lo[k]).powi(2)).sum::<f64>().sqrt()).max(0.01)
            })
            .collect();
        if radii.is_empty() {
            return [0.0; 3];
        }
        radii.sort_by(f64::total_cmp);
        let floor = placed.iter().map(|(lo, _)| lo[2]).fold(f64::MAX, f64::min);
        let (half, mut area) = (0.5 * radii.iter().map(|r| r * r).sum::<f64>(), 0.0);
        let crease = radii.iter().find(|r| {
            area += *r * *r;
            area >= half
        });
        [*crease.unwrap_or(&radii[0]), radii[radii.len() - 1], floor]
    }

    /// XY bounding circle `[cx_mm, cy_mm, reach_mm]` of visible solids padded by `6.5 * r_gnd`.
    pub fn floor_footprint(&self, r_gnd_mm: f64) -> [f64; 3] {
        let placed = self.visible_solid_boxes();
        if placed.is_empty() {
            return [0.0; 3];
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (lo, hi) in &placed {
            (x0, y0) = (x0.min(lo[0]), y0.min(lo[1]));
            (x1, y1) = (x1.max(hi[0]), y1.max(hi[1]));
        }
        let (cx, cy) = (0.5 * (x0 + x1), 0.5 * (y0 + y1));
        let half_diag = 0.5 * ((x1 - x0).hypot(y1 - y0));
        [cx, cy, half_diag + 6.5 * r_gnd_mm.max(0.0)]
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
            instance_cap: rows.len(),
            index_count: total_idx,
            opaque_index_count: opaque_idx,
            stroke_count: self.strokes.len() as u32,
            marker_count: self.markers.len() as u32,
        }
    }
}

/// Optional 3D Gumball overlay state for the current frame.
#[derive(Clone, Debug, PartialEq)]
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
    pub instance_cap: usize,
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

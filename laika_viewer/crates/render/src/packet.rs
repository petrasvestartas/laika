//! CPU-to-GPU scene batch (`ScenePacket`), `ambient` radius estimation, and GPU buffer upload (`UploadedGeometry`).

pub(crate) use crate::gizmo_gpu::GizmoOverlayGpu;
use crate::pipelines::upload_or_dummy;
use laika_viewer_geometry::{Gizmo, GizmoHandle};
use laika_viewer_mesh::{FLAG_HIDDEN, GpuVertex, InstanceRow, MarkerDot, StrokeSegment};

#[derive(Clone, Debug, Default)]
pub struct ScenePacket {
    pub revision: u64,
    pub vertices: Vec<GpuVertex>,
    pub indices: Vec<u32>,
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
        UploadedGeometry {
            instance_buf: upload_or_dummy(dev, "instances-ssbo", &rows, ssbo, 80),
            vertex_buf: upload_or_dummy(dev, "mesh-vbo", &self.vertices, vbo, 24),
            index_buf: upload_or_dummy(dev, "mesh-ibo", &self.indices, ibo, 16),
            stroke_buf: upload_or_dummy(dev, "stroke-vbo", &self.strokes, vbo, 48),
            marker_buf: upload_or_dummy(dev, "marker-vbo", &self.markers, vbo, 32),
            index_count: self.indices.len() as u32,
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
    pub stroke_count: u32,
    pub marker_count: u32,
}

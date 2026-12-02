//! CPU-to-GPU scene batch (`ScenePacket`), `O(instances)` ambient radius and XY footprint
//! estimation, and GPU buffer upload (`UploadedGeometry`).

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
        let inst = self.instances.get(row)?;
        let trans = *self.world_translations_mm.get(row)?;
        let m = &inst.model;
        let mut lo = [0.0_f64; 3];
        let mut hi = [0.0_f64; 3];
        for k in 0..3 {
            let ax0 = f64::from(m[k]) * x0;
            let ax1 = f64::from(m[k]) * x1;
            let ay0 = f64::from(m[4 + k]) * y0;
            let ay1 = f64::from(m[4 + k]) * y1;
            let az0 = f64::from(m[8 + k]) * z0;
            let az1 = f64::from(m[8 + k]) * z1;
            lo[k] = ax0.min(ax1) + ay0.min(ay1) + az0.min(az1) + trans[k];
            hi[k] = ax0.max(ax1) + ay0.max(ay1) + az0.max(az1) + trans[k];
        }
        (lo[0] <= hi[0]).then_some((lo, hi))
    }

    fn visible_solid_boxes(&self) -> Vec<([f64; 3], [f64; 3])> {
        let count = self.instances.len();
        if self.local_bounds.len() == count && self.solid_rows.len() == count {
            return (0..count)
                .filter(|&r| {
                    self.solid_rows[r]
                        && (self.instances[r].flags & (FLAG_HIDDEN | FLAG_CLIPPING_PLANE)) == 0
                })
                .filter_map(|r| self.row_world_bounds(r))
                .collect();
        }
        let mut boxes = vec![([f64::MAX; 3], [f64::MIN; 3]); count];
        for v in &self.vertices {
            let row = v.object_row as usize;
            if let (Some(inst), Some(trans)) =
                (self.instances.get(row), self.world_translations_mm.get(row))
                && inst.flags & FLAG_HIDDEN == 0
            {
                let m = &inst.model;
                let p = v.position;
                for k in 0..3 {
                    let w = f64::from(m[k] * p[0] + m[4 + k] * p[1] + m[8 + k] * p[2]) + trans[k];
                    boxes[row].0[k] = boxes[row].0[k].min(w);
                    boxes[row].1[k] = boxes[row].1[k].max(w);
                }
            }
        }
        boxes
            .into_iter()
            .filter(|(lo, hi)| lo[0] <= hi[0])
            .collect()
    }

    /// Contact shading scale (`[area-median crease radius, max ground radius, lowest solid Z]` in `mm`).
    pub fn ambient(&self) -> [f64; 3] {
        let placed = self.visible_solid_boxes();
        let mut radii: Vec<f64> = placed
            .iter()
            .map(|(lo, hi)| {
                let diag_sq: f64 = (0..3).map(|k| (hi[k] - lo[k]).powi(2)).sum();
                (0.025 * diag_sq.sqrt()).max(0.01)
            })
            .collect();
        if radii.is_empty() {
            return [0.0; 3];
        }
        radii.sort_by(f64::total_cmp);
        let floor = placed.iter().map(|(lo, _)| lo[2]).fold(f64::MAX, f64::min);
        let half_area = 0.5 * radii.iter().map(|r| r * r).sum::<f64>();
        let mut accum = 0.0;
        let crease = radii.iter().find(|&&r| {
            accum += r * r;
            accum >= half_area
        });
        [*crease.unwrap_or(&radii[0]), radii[radii.len() - 1], floor]
    }

    /// XY bounding circle `[cx_mm, cy_mm, reach_mm]` of visible solids padded by `6.5 * r_gnd`.
    pub fn floor_footprint(&self, r_gnd_mm: f64) -> [f64; 3] {
        let placed = self.visible_solid_boxes();
        if placed.is_empty() {
            return [0.0; 3];
        }
        let mut x0 = f64::MAX;
        let mut y0 = f64::MAX;
        let mut x1 = f64::MIN;
        let mut y1 = f64::MIN;
        for (lo, hi) in &placed {
            x0 = x0.min(lo[0]);
            y0 = y0.min(lo[1]);
            x1 = x1.max(hi[0]);
            y1 = y1.max(hi[1]);
        }
        let cx = 0.5 * (x0 + x1);
        let cy = 0.5 * (y0 + y1);
        let half_diag = 0.5 * (x1 - x0).hypot(y1 - y0);
        [cx, cy, half_diag + 6.5 * r_gnd_mm.max(0.0)]
    }

    pub(crate) fn upload_buffers(&self, device: &wgpu::Device) -> UploadedGeometry {
        let rows = if self.instances.is_empty() {
            vec![InstanceRow::default()]
        } else {
            self.instances.clone()
        };
        let ssbo = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
        let vbo = wgpu::BufferUsages::VERTEX;
        let ibo = wgpu::BufferUsages::INDEX;
        let total_idx = self.indices.len() as u32;
        let opaque_idx = if self.has_translucent || self.opaque_index_count > 0 {
            self.opaque_index_count.min(total_idx)
        } else {
            total_idx
        };
        UploadedGeometry {
            instance_buf: upload_or_dummy(device, "instances-ssbo", &rows, ssbo, 112),
            vertex_buf: upload_or_dummy(device, "mesh-vbo", &self.vertices, vbo, 24),
            index_buf: upload_or_dummy(device, "mesh-ibo", &self.indices, ibo, 16),
            stroke_buf: upload_or_dummy(device, "stroke-vbo", &self.strokes, vbo, 48),
            marker_buf: upload_or_dummy(device, "marker-vbo", &self.markers, vbo, 32),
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

//! CPU-to-GPU scene batch (`ScenePacket`), per-row primitive spans (`RowSpan`),
//! single-pass `ambient_and_footprint`, and paged GPU buffer upload (`UploadedGeometry`).

pub(crate) use crate::gizmo_gpu::GizmoOverlayGpu;
use crate::nurbs_pass::upload_vbo_chunks;
use crate::pipelines::upload_or_dummy;
use laika_viewer_geometry::{Gizmo, GizmoHandle};
use laika_viewer_mesh::{
    FLAG_CLIPPING_PLANE, FLAG_HIDDEN, GpuVertex, InstanceRow, MarkerDot, NurbsGpuTable,
    StrokeSegment,
};

/// Per-instance `[start, end)` primitive ranges inside `ScenePacket` for `O(hit)` CPU culling.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RowSpan {
    pub vtx: [u32; 2],
    pub idx: [u32; 2],
    pub strk: [u32; 2],
    pub mrk: [u32; 2],
    pub nurbs_crv: [u32; 2],
    pub nurbs_srf: [u32; 2],
}

impl RowSpan {
    pub fn vertices(&self) -> core::ops::Range<usize> {
        self.vtx[0] as usize..self.vtx[1] as usize
    }
    pub fn indices(&self) -> core::ops::Range<usize> {
        self.idx[0] as usize..self.idx[1] as usize
    }
    pub fn strokes(&self) -> core::ops::Range<usize> {
        self.strk[0] as usize..self.strk[1] as usize
    }
    pub fn markers(&self) -> core::ops::Range<usize> {
        self.mrk[0] as usize..self.mrk[1] as usize
    }
    pub fn nurbs_curves(&self) -> core::ops::Range<usize> {
        self.nurbs_crv[0] as usize..self.nurbs_crv[1] as usize
    }
    pub fn nurbs_surfaces(&self) -> core::ops::Range<usize> {
        self.nurbs_srf[0] as usize..self.nurbs_srf[1] as usize
    }
}

#[derive(Clone, Debug, Default)]
pub struct ScenePacket {
    pub doc_id: u64,
    pub revision: u64,
    pub geom_revision: u64,
    pub vertices: Vec<GpuVertex>,
    pub indices: Vec<u32>,
    pub opaque_index_count: u32,
    pub has_translucent: bool,
    pub has_point_cloud: bool,
    pub solid_min_z_mm: Option<f64>,
    pub strokes: Vec<StrokeSegment>,
    pub markers: Vec<MarkerDot>,
    pub nurbs: NurbsGpuTable,
    pub instances: Vec<InstanceRow>,
    pub world_translations_mm: Vec<[f64; 3]>,
    pub local_origins_mm: Vec<[f64; 3]>,
    pub local_bounds: Vec<Option<([f64; 3], [f64; 3])>>,
    pub solid_rows: Vec<bool>,
    pub row_spans: Vec<RowSpan>,
}

impl ScenePacket {
    /// Arvo exact `O(1)` affine transformation of `local_bounds[row]` into world space (`mm`).
    pub fn row_world_bounds(&self, row: usize) -> Option<([f64; 3], [f64; 3])> {
        let ([x0, y0, z0], [x1, y1, z1]) = (*self.local_bounds.get(row)?)?;
        let (inst, trans) = (
            self.instances.get(row)?,
            *self.world_translations_mm.get(row)?,
        );
        let m = &inst.model;
        let (mut lo, mut hi) = ([0.0_f64; 3], [0.0_f64; 3]);
        for k in 0..3 {
            let (ax0, ax1) = (f64::from(m[k]) * x0, f64::from(m[k]) * x1);
            let (ay0, ay1) = (f64::from(m[4 + k]) * y0, f64::from(m[4 + k]) * y1);
            let (az0, az1) = (f64::from(m[8 + k]) * z0, f64::from(m[8 + k]) * z1);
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
                let (m, p) = (&inst.model, v.position);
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

    /// Compute both `ambient()` and `floor_footprint()` in a single `O(instances)` pass.
    pub fn ambient_and_footprint(&self) -> ([f64; 3], [f64; 3]) {
        let placed = self.visible_solid_boxes();
        if placed.is_empty() {
            return ([0.0; 3], [0.0; 3]);
        }
        let mut radii: Vec<f64> = Vec::with_capacity(placed.len());
        let (mut x0, mut y0, mut x1, mut y1, mut floor) =
            (f64::MAX, f64::MAX, f64::MIN, f64::MIN, f64::MAX);
        for (lo, hi) in &placed {
            let diag_sq: f64 = (0..3).map(|k| (hi[k] - lo[k]).powi(2)).sum();
            radii.push((0.025 * diag_sq.sqrt()).max(0.01));
            x0 = x0.min(lo[0]);
            y0 = y0.min(lo[1]);
            x1 = x1.max(hi[0]);
            y1 = y1.max(hi[1]);
            floor = floor.min(lo[2]);
        }
        radii.sort_unstable_by(f64::total_cmp);
        let half_area = 0.5 * radii.iter().map(|r| r * r).sum::<f64>();
        let mut accum = 0.0;
        let crease = *radii
            .iter()
            .find(|&&r| {
                accum += r * r;
                accum >= half_area
            })
            .unwrap_or(&radii[0]);
        let r_gnd = radii[radii.len() - 1];
        let amb = [crease, r_gnd, floor];
        let foot = [
            0.5 * (x0 + x1),
            0.5 * (y0 + y1),
            0.5 * (x1 - x0).hypot(y1 - y0) + 6.5 * r_gnd.max(0.0),
        ];
        (amb, foot)
    }

    pub fn ambient(&self) -> [f64; 3] {
        self.ambient_and_footprint().0
    }

    pub fn floor_footprint(&self, r_gnd_mm: f64) -> [f64; 3] {
        let placed = self.visible_solid_boxes();
        if placed.is_empty() {
            return [0.0; 3];
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (lo, hi) in &placed {
            x0 = x0.min(lo[0]);
            y0 = y0.min(lo[1]);
            x1 = x1.max(hi[0]);
            y1 = y1.max(hi[1]);
        }
        [
            0.5 * (x0 + x1),
            0.5 * (y0 + y1),
            0.5 * (x1 - x0).hypot(y1 - y0) + 6.5 * r_gnd_mm.max(0.0),
        ]
    }

    pub(crate) fn upload_buffers(&self, device: &wgpu::Device) -> UploadedGeometry {
        let ssbo = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
        let (vbo, ibo) = (wgpu::BufferUsages::VERTEX, wgpu::BufferUsages::INDEX);
        let (instance_buf, instance_cap) = if self.instances.is_empty() {
            (
                upload_or_dummy(
                    device,
                    "instances-ssbo",
                    &[InstanceRow::default()],
                    ssbo,
                    112,
                ),
                1,
            )
        } else {
            (
                upload_or_dummy(device, "instances-ssbo", &self.instances, ssbo, 112),
                self.instances.len(),
            )
        };
        let total_idx = self.indices.len() as u32;
        let opaque_idx = if self.has_translucent || self.opaque_index_count > 0 {
            self.opaque_index_count.min(total_idx)
        } else {
            total_idx
        };
        UploadedGeometry {
            instance_buf,
            vertex_buf: upload_or_dummy(device, "mesh-vbo", &self.vertices, vbo, 24),
            index_buf: upload_or_dummy(device, "mesh-ibo", &self.indices, ibo, 16),
            stroke_chunks: upload_vbo_chunks(device, "stroke-vbo", &self.strokes, 48),
            marker_chunks: upload_vbo_chunks(device, "marker-vbo", &self.markers, 32),
            instance_cap,
            counts: [
                total_idx,
                opaque_idx,
                self.strokes.len() as u32,
                self.markers.len() as u32,
            ],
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
    pub stroke_chunks: Vec<(wgpu::Buffer, u32)>,
    pub marker_chunks: Vec<(wgpu::Buffer, u32)>,
    pub instance_cap: usize,
    pub counts: [u32; 4],
}

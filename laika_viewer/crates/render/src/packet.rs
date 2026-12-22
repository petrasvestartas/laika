//! CPU-to-GPU scene batch (`ScenePacket`), per-row primitive spans (`RowSpan`), changed-row
//! ranges, single-pass `ambient_and_footprint`, and `GizmoDrawState`.

use crate::dirty_rows::{Box3, SolidBlocks};
pub(crate) use crate::gizmo_gpu::GizmoOverlayGpu;
use laika_viewer_geometry::{Gizmo, GizmoHandle};
use laika_viewer_mesh::{
    CloudNode, FLAG_CLIPPING_PLANE, FLAG_HIDDEN, GpuVertex, InstanceRow, MarkerDot, MeshPool,
    NO_MESH, NurbsGpuTable, StrokeSegment,
};
use laika_viewer_model::{ArrayRows, PickTarget};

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
    /// Revision of the last change to a row's placement or visibility (`0`: use `revision`);
    /// selection, hover and colour edits leave it, so shadows and scene bounds stay cached.
    pub placement_revision: u64,
    /// Rows changed since `dirty_base` as `[start, end)` ranges; `dirty_base == 0` means all rows.
    pub dirty_rows: Vec<[u32; 2]>,
    pub dirty_base: u64,
    pub solid_blocks: SolidBlocks,
    pub vertices: Vec<GpuVertex>,
    pub indices: Vec<u32>,
    pub opaque_index_count: u32,
    pub has_translucent: bool,
    pub has_point_cloud: bool,
    pub solid_min_z_mm: Option<f64>,
    pub strokes: Vec<StrokeSegment>,
    pub markers: Vec<MarkerDot>,
    /// Octree nodes over `markers` (global `first`/`parent`) for the GPU point LOD.
    pub cloud_nodes: Vec<CloudNode>,
    pub nurbs: NurbsGpuTable,
    pub instances: Vec<InstanceRow>,
    pub world_translations_mm: Vec<[f64; 3]>,
    pub local_origins_mm: Vec<[f64; 3]>,
    pub local_bounds: Vec<Option<([f64; 3], [f64; 3])>>,
    pub solid_rows: Vec<bool>,
    pub row_spans: Vec<RowSpan>,
    /// Rows drawing instance-array copies; their pick slots carry `COPY_SLOT_TAG | row`.
    pub array_rows: ArrayRows,
    /// GPU scene v2: shared meshes, and each row's mesh (`NO_MESH`: its triangles, if any, are
    /// in `vertices`/`indices`). Empty `row_mesh` is a v1 packet.
    pub pool: MeshPool,
    pub row_mesh: Vec<u32>,
}

impl ScenePacket {
    /// The object or array copy a pick slot (`InstanceRow::entity_slot`) names.
    pub fn pick_target(&self, slot: u32) -> Option<PickTarget> {
        self.array_rows.target(slot)
    }

    /// Pool mesh of `row`, or `NO_MESH`.
    pub fn mesh_of(&self, row: usize) -> u32 {
        self.row_mesh.get(row).copied().unwrap_or(NO_MESH)
    }

    /// Mesh-local vertex positions of `row`, from its pool mesh or its vertex span.
    pub fn row_points(&self, row: usize) -> impl Iterator<Item = [f32; 3]> + '_ {
        let span = self.row_spans.get(row).map_or(0..0, RowSpan::vertices);
        let own = self.vertices.get(span).unwrap_or(&[]).iter();
        own.map(|v| v.position)
            .chain(self.pool.mesh_points(self.mesh_of(row)))
    }

    /// Mesh-local triangles of `row` in draw order, from its pool mesh or its index span.
    pub fn row_tris(&self, row: usize) -> impl Iterator<Item = [[f32; 3]; 3]> + '_ {
        let span = self.row_spans.get(row).map_or(0..0, RowSpan::indices);
        let idx = self.indices.get(span).unwrap_or(&[]);
        let at = |i: u32| self.vertices.get(i as usize).map(|v| v.position);
        let own = (idx.as_chunks::<3>().0.iter())
            .filter_map(move |t| Some([at(t[0])?, at(t[1])?, at(t[2])?]));
        own.chain(self.pool.mesh_tris(self.mesh_of(row)))
    }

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

    /// World box of `row` when it is a shown solid, else `None`.
    pub fn visible_solid_box(&self, row: usize) -> Option<Box3> {
        let flags = self.instances.get(row)?.flags;
        (*self.solid_rows.get(row)? && flags & (FLAG_HIDDEN | FLAG_CLIPPING_PLANE) == 0)
            .then(|| self.row_world_bounds(row))?
    }

    /// `placement_revision`, or `revision` for a packet that does not track placements.
    pub fn placement_key(&self) -> u64 {
        if self.placement_revision == 0 {
            self.revision
        } else {
            self.placement_revision
        }
    }

    fn visible_solid_boxes(&self) -> Vec<([f64; 3], [f64; 3])> {
        let count = self.instances.len();
        if self.local_bounds.len() == count && self.solid_rows.len() == count {
            return (0..count)
                .filter_map(|r| self.visible_solid_box(r))
                .collect();
        }
        let mut boxes = vec![([f64::MAX; 3], [f64::MIN; 3]); count];
        let mut grow_row_box = |row: usize, p: [f32; 3]| {
            if let (Some(inst), Some(trans)) =
                (self.instances.get(row), self.world_translations_mm.get(row))
                && inst.flags & FLAG_HIDDEN == 0
            {
                let m = &inst.model;
                for k in 0..3 {
                    let w = f64::from(m[k] * p[0] + m[4 + k] * p[1] + m[8 + k] * p[2]) + trans[k];
                    boxes[row].0[k] = boxes[row].0[k].min(w);
                    boxes[row].1[k] = boxes[row].1[k].max(w);
                }
            }
        };
        for vertex in &self.vertices {
            grow_row_box(vertex.object_row as usize, vertex.position);
        }
        for row in 0..self.row_mesh.len() {
            for point in self.pool.mesh_points(self.mesh_of(row)) {
                grow_row_box(row, point);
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

    /// World `AABB` (`mm`) of the visible solid rows, or `None` when no solid is shown.
    pub fn solid_bounds(&self) -> Option<([f64; 3], [f64; 3])> {
        if self.solid_blocks.matches(self) {
            return self.solid_blocks.total();
        }
        self.visible_solid_boxes()
            .into_iter()
            .reduce(|(a, b), (c, d)| {
                let lo = core::array::from_fn(|k| a[k].min(c[k]));
                (lo, core::array::from_fn(|k| b[k].max(d[k])))
            })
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
}

/// Optional 3D Gumball overlay state for the current frame.
#[derive(Clone, Debug, PartialEq)]
pub struct GizmoDrawState {
    pub gizmo: Gizmo,
    pub active_handle: Option<GizmoHandle>,
}

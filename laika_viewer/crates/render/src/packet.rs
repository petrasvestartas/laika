//! CPU-to-GPU scene batch (`ScenePacket`), GPU buffer upload helpers (`UploadedGeometry`),
//! and constant-screen-size 3D Gumball handle segment builder (`GizmoDrawState`).

use crate::pipelines::upload_or_dummy;
use laika_viewer_geometry::{Gizmo, GizmoAxis, GizmoHandle, OrbitCamera};
use laika_viewer_mesh::{
    AnchorRebase, FLAG_HIDDEN, GpuVertex, InstanceRow, MarkerDot, NO_FACING, StrokeSegment, pack_rgba8,
};
use wgpu::util::DeviceExt;

/// CPU-side scene batch assembled by `Document` and synchronized to `SceneGpu`.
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
            let (Some(inst), Some(t)) = (self.instances.get(row), self.world_translations_mm.get(row)) else {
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
        let mut radii: Vec<f64> = placed.clone().map(|(lo, hi)| (0.025 * (0..3).map(|k| (hi[k] - lo[k]).powi(2)).sum::<f64>().sqrt()).max(0.01)).collect();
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
        UploadedGeometry {
            instance_buf,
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

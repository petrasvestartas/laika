//! `Scene2`: GPU scene v2. The packet's `MeshPool` is uploaded once (shared vertices, triangle
//! words, clusters, meshes) and each row adds a `32 B` `InstanceCull` (its box relative to its
//! translation, mesh and first `(row, cluster)` pair) to the `112 B` shading `InstanceRow`. Row
//! edits rewrite only their `InstanceCull`s; vertices are never uploaded again.

use crate::pipelines::empty_buf;
use crate::scene2_pipes::{Scene2Pipes, compute_bgl, pull_bgl};
use bytemuck::{Pod, Zeroable};
use laika_viewer_mesh::{
    FLAG_CLIPPING_PLANE, FLAG_HIDDEN, FLAG_WIREFRAME_ONLY, GpuMesh, InstanceRow, NO_MESH,
};
use std::cell::Cell;
use wgpu::BufferUsages as U;

/// A row's world box relative to its translation (`mm`), its mesh (`NO_MESH` while hidden) and
/// the index of its first `(row, cluster)` pair in the occlusion history.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct InstanceCull {
    pub lo: [f32; 3],
    pub mesh: u32,
    pub hi: [f32; 3],
    pub pair_base: u32,
}

const _: () = assert!(core::mem::size_of::<InstanceCull>() == 32);

const CULLED: u32 = FLAG_HIDDEN | FLAG_WIREFRAME_ONLY | FLAG_CLIPPING_PLANE;
pub(crate) const ARGS_BYTES: u64 = 128;
pub(crate) const STORE: U = U::STORAGE.union(U::COPY_DST);
pub(crate) const SCRATCH: U = U::STORAGE.union(U::INDEX);

pub struct Scene2 {
    /// The uploaded packet is pooled and fits: opaque triangles are drawn from the pool.
    pub(crate) live: bool,
    pub(crate) rows: u32,
    pub(crate) pairs: u32,
    pub(crate) tri_cap: u32,
    /// Word offset of the draw list in `work`.
    pub(crate) list_at: u32,
    /// The draw list no longer holds every drawable row (`MODE_ALL`): rows changed or another
    /// mode rebuilt it.
    pub(crate) stale: Cell<bool>,
    pub(crate) row_mesh: Vec<u32>,
    pub(crate) pair_base: Vec<u32>,
    pub(crate) meshes: Vec<GpuMesh>,
    pub(crate) cull: Vec<InstanceCull>,
    pub(crate) bufs: Scene2Bufs,
    pub(crate) pull_bgl: wgpu::BindGroupLayout,
    pub(crate) pull_bg: Option<wgpu::BindGroup>,
    pub(crate) bgl: wgpu::BindGroupLayout,
    pub(crate) bgs: Option<(wgpu::BindGroup, wgpu::BindGroup)>,
    pub(crate) pipes: Option<Scene2Pipes>,
    /// GPU bytes of the pool and of the per-row `InstanceCull`s.
    pub pool_bytes: u64,
    pub cull_bytes: u64,
}

pub(crate) struct Scene2Bufs {
    pub vertices: wgpu::Buffer,
    pub words: wgpu::Buffer,
    pub clusters: wgpu::Buffer,
    pub meshes: wgpu::Buffer,
    pub cull: wgpu::Buffer,
    /// Scans, occlusion history and, from word `Scene2::list_at`, the draw list; also the
    /// index buffer of the pulled draw.
    pub work: wgpu::Buffer,
    pub args: wgpu::Buffer,
    pub dispatch: wgpu::Buffer,
    pub params: wgpu::Buffer,
    pub pull_params: wgpu::Buffer,
    pub modes: wgpu::Buffer,
}

/// `InstanceCull` of a row: the Arvo box of its mesh box under the row's rotation and scale,
/// widened by `2⁻²⁰` of its size so the `f32` box encloses every transformed vertex.
pub fn instance_cull(
    inst: &InstanceRow,
    mesh: u32,
    meshes: &[GpuMesh],
    pair_base: u32,
) -> InstanceCull {
    let Some(m) = meshes
        .get(mesh as usize)
        .filter(|_| inst.flags & CULLED == 0)
    else {
        return InstanceCull {
            mesh: NO_MESH,
            pair_base,
            ..InstanceCull::default()
        };
    };
    let (c, e): ([f64; 3], [f64; 3]) = (
        core::array::from_fn(|k| 0.5 * (f64::from(m.lo[k]) + f64::from(m.hi[k]))),
        core::array::from_fn(|k| 0.5 * (f64::from(m.hi[k]) - f64::from(m.lo[k]))),
    );
    let md = &inst.model;
    let (mut lo, mut hi) = ([0.0_f32; 3], [0.0_f32; 3]);
    for k in 0..3 {
        let col = |j: usize| f64::from(md[4 * j + k]);
        let ck = (0..3).map(|j| col(j) * c[j]).sum::<f64>();
        let ek = (0..3).map(|j| col(j).abs() * e[j]).sum::<f64>();
        let pad = (ck.abs() + ek) / f64::from(1_u32 << 20) + 1.0e-6;
        (lo[k], hi[k]) = ((ck - ek - pad) as f32, (ck + ek + pad) as f32);
    }
    InstanceCull {
        lo,
        mesh,
        hi,
        pair_base,
    }
}

impl Scene2 {
    pub fn new(dev: &wgpu::Device) -> Self {
        let buf = |label, usage, size| empty_buf(dev, label, usage, size);
        let modes: [u32; 6] = [0, 1, 2, 3, 4, 5];
        let ind = U::INDIRECT;
        let bufs = Scene2Bufs {
            vertices: buf("pool-vertices", STORE, 16),
            words: buf("pool-words", STORE, 16),
            clusters: buf("pool-clusters", STORE, 48),
            meshes: buf("pool-meshes", STORE, 32),
            cull: buf("instance-cull", STORE | U::COPY_SRC, 32),
            work: buf("scene2-work", SCRATCH, 16),
            args: buf("scene2-args", STORE | ind | U::COPY_SRC, ARGS_BYTES),
            dispatch: buf("scene2-dispatch", ind, 24),
            params: buf("scene2-params", U::UNIFORM, 32),
            pull_params: buf("pull-params", U::UNIFORM, 16),
            modes: crate::pipelines::upload_or_dummy(dev, "scene2-modes", &modes, U::COPY_SRC, 24),
        };
        Self {
            live: false,
            rows: 0,
            pairs: 0,
            tri_cap: 0,
            list_at: 0,
            stale: Cell::new(true),
            row_mesh: Vec::new(),
            pair_base: Vec::new(),
            meshes: Vec::new(),
            cull: Vec::new(),
            bufs,
            pull_bgl: pull_bgl(dev),
            pull_bg: None,
            bgl: compute_bgl(dev),
            bgs: None,
            pipes: None,
            pool_bytes: 0,
            cull_bytes: 0,
        }
    }

    /// `packet_pool::chain_pays` for the uploaded pool.
    pub(crate) fn chain_pays(&self) -> bool {
        crate::packet_pool::chain_pays(u64::from(self.pairs), u64::from(self.tri_cap))
    }
}

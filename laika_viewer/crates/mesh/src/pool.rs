//! `MeshPool`: every distinct tessellation stored once for GPU vertex pulling. A mesh is a run of
//! `GpuCluster`s; each cluster owns `<= 255` `16 B` `PulledVertex`es and `<= 128` triangles of three
//! `u8` local indices packed into one `u32` word. Rows reference a mesh by id, so `N` instances of
//! a brick cost one brick.

use crate::cluster::cut_clusters;
use crate::layout::GpuVertex;
use bytemuck::{Pod, Zeroable};

/// Row without a pool mesh: its triangles, if any, stay in the indexed vertex buffer.
pub const NO_MESH: u32 = u32::MAX;
/// `GpuCluster::counts` bit: `color` is the `words` index of one colour per cluster vertex.
pub const CLUSTER_VERTEX_COLORS: u32 = 1 << 16;

/// Mesh-local position (`mm`) and `oct32` normal: `16 B` against the `24 B` `GpuVertex`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct PulledVertex {
    pub position: [f32; 3],
    pub normal: u32,
}

/// Local box, vertex and triangle-word bases, `tri_count | vtx_count << 8 | flags`, the colour
/// (one `rgba8`, or a `words` index with `CLUSTER_VERTEX_COLORS`) and the mesh-local index of
/// its first triangle.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct GpuCluster {
    pub lo: [f32; 3],
    pub vtx_base: u32,
    pub hi: [f32; 3],
    pub tri_base: u32,
    pub counts: u32,
    pub color: u32,
    pub mesh_tri: u32,
    pub pad: u32,
}

/// Mesh-local box and the mesh's run of clusters.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct GpuMesh {
    pub lo: [f32; 3],
    pub first_cluster: u32,
    pub hi: [f32; 3],
    pub cluster_count: u32,
}

const _: () = assert!(core::mem::size_of::<PulledVertex>() == 16);
const _: () = assert!(core::mem::size_of::<GpuCluster>() == 48);
const _: () = assert!(core::mem::size_of::<GpuMesh>() == 32);

impl GpuCluster {
    pub fn tri_count(&self) -> u32 {
        self.counts & 0xff
    }
    pub fn vtx_count(&self) -> u32 {
        (self.counts >> 8) & 0xff
    }
}

/// Shared vertices, triangle and colour words, clusters and meshes of a scene.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshPool {
    pub vertices: Vec<PulledVertex>,
    /// Packed triangles (`l0 | l1 << 8 | l2 << 16`), then per-vertex colours of mixed clusters.
    pub words: Vec<u32>,
    pub clusters: Vec<GpuCluster>,
    pub meshes: Vec<GpuMesh>,
    /// Triangles per mesh (CPU only).
    pub tri_totals: Vec<u32>,
}

impl MeshPool {
    /// Bytes the pool occupies on the GPU.
    pub fn gpu_bytes(&self) -> u64 {
        (16 * self.vertices.len() + 4 * self.words.len() + 48 * self.clusters.len()) as u64
            + 32 * self.meshes.len() as u64
    }

    /// Add `indices` over `vertices` in their order (`morton_order` them first for spatial
    /// clusters); `None` for an empty mesh or an index out of range.
    pub fn insert(&mut self, vertices: &[GpuVertex], indices: &[u32]) -> Option<u32> {
        let positions: Vec<[f32; 3]> = vertices.iter().map(|v| v.position).collect();
        let runs = cut_clusters(&positions, indices)?;
        if runs.is_empty() {
            return None;
        }
        let id = u32::try_from(self.meshes.len()).ok()?;
        let first_cluster = u32::try_from(self.clusters.len()).ok()?;
        let (mut mlo, mut mhi) = ([f32::MAX; 3], [f32::MIN; 3]);
        let mut local = vec![u8::MAX; vertices.len()];
        for &[t0, tn] in &runs {
            let tris = &indices[3 * t0 as usize..3 * (t0 + tn) as usize];
            let vtx_base = u32::try_from(self.vertices.len()).ok()?;
            let mut used: Vec<u32> = Vec::with_capacity(tn as usize * 3);
            for &i in tris {
                if local[i as usize] == u8::MAX {
                    local[i as usize] = used.len() as u8;
                    used.push(i);
                }
            }
            let tri_base = u32::try_from(self.words.len()).ok()?;
            for tri in tris.as_chunks::<3>().0 {
                let l = tri.iter().map(|&i| u32::from(local[i as usize]));
                self.words
                    .push(l.enumerate().fold(0, |w, (c, v)| w | v << (8 * c)));
            }
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for &i in &used {
                let v = vertices[i as usize];
                for k in 0..3 {
                    lo[k] = lo[k].min(v.position[k]);
                    hi[k] = hi[k].max(v.position[k]);
                }
                self.vertices.push(PulledVertex {
                    position: v.position,
                    normal: v.normal,
                });
            }
            let first = vertices[used[0] as usize].color_rgba;
            let (mut color, mut flags) = (first, 0);
            if used
                .iter()
                .any(|&i| vertices[i as usize].color_rgba != first)
            {
                (color, flags) = (u32::try_from(self.words.len()).ok()?, CLUSTER_VERTEX_COLORS);
                let cols = used.iter().map(|&i| vertices[i as usize].color_rgba);
                self.words.extend(cols);
            }
            for &i in &used {
                local[i as usize] = u8::MAX;
            }
            for k in 0..3 {
                mlo[k] = mlo[k].min(lo[k]);
                mhi[k] = mhi[k].max(hi[k]);
            }
            self.clusters.push(GpuCluster {
                lo,
                vtx_base,
                hi,
                tri_base,
                counts: tn | (used.len() as u32) << 8 | flags,
                color,
                mesh_tri: t0,
                pad: 0,
            });
        }
        self.meshes.push(GpuMesh {
            lo: mlo,
            first_cluster,
            hi: mhi,
            cluster_count: runs.len() as u32,
        });
        self.tri_totals.push((indices.len() / 3) as u32);
        Some(id)
    }

    /// Clusters of `mesh` (empty for `NO_MESH` or an unknown id).
    pub fn mesh_clusters(&self, mesh: u32) -> &[GpuCluster] {
        self.meshes.get(mesh as usize).map_or(&[], |m| {
            let a = m.first_cluster as usize;
            self.clusters
                .get(a..a + m.cluster_count as usize)
                .unwrap_or(&[])
        })
    }

    /// Mesh-local vertex positions of `mesh` (a vertex shared by two clusters appears twice).
    pub fn mesh_points(&self, mesh: u32) -> impl Iterator<Item = [f32; 3]> + '_ {
        self.mesh_clusters(mesh).iter().flat_map(|c| {
            let a = c.vtx_base as usize;
            let vs = self.vertices.get(a..a + c.vtx_count() as usize);
            vs.unwrap_or(&[]).iter().map(|v| v.position)
        })
    }

    /// Mesh-local triangles of `mesh` in draw order.
    pub fn mesh_tris(&self, mesh: u32) -> impl Iterator<Item = [[f32; 3]; 3]> + '_ {
        self.mesh_clusters(mesh).iter().flat_map(move |c| {
            let a = c.tri_base as usize;
            let words = self.words.get(a..a + c.tri_count() as usize);
            words.unwrap_or(&[]).iter().filter_map(move |&w| {
                let p = |s: u32| {
                    let at = c.vtx_base as usize + ((w >> s) & 0xff) as usize;
                    self.vertices.get(at).map(|v| v.position)
                };
                Some([p(0)?, p(8)?, p(16)?])
            })
        })
    }
}

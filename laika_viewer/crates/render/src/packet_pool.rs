//! Convert between the two packet layouts: `pooled` moves each opaque row's triangles into a
//! shared `MeshPool` mesh (rows with equal geometry share one); `unpool` copies every pool mesh
//! back into each of its rows' vertex and index spans, in the same triangle order.

use crate::packet::{RowSpan, ScenePacket};
use laika_viewer_mesh::{CLUSTER_VERTEX_COLORS, GpuVertex, MeshPool, NO_MESH};
use std::collections::HashMap;

/// Index count of the opaque range that precedes the translucent one.
pub fn opaque_split(pkt: &ScenePacket) -> u32 {
    let total = pkt.indices.len() as u32;
    if pkt.has_translucent || pkt.opaque_index_count > 0 {
        pkt.opaque_index_count.min(total)
    } else {
        total
    }
}

/// Storage binding size every WebGPU device offers (`maxStorageBufferBindingSize` default).
pub const MAX_BINDING_BYTES: u64 = 128 << 20;
/// Draw-list indices keep `24` bits for the `(row, cluster)` item and `8` for its vertex.
pub const MAX_PAIRS: u64 = 1 << 24;

/// `(row, cluster)` pairs and triangles a v2 packet's pool rows draw at most.
pub fn pool_pairs_tris(pkt: &ScenePacket) -> (u64, u64) {
    let pool = &pkt.pool;
    pkt.row_mesh.iter().fold((0, 0), |(p, t), &m| {
        match (pool.meshes.get(m as usize), pool.tri_totals.get(m as usize)) {
            (Some(gm), Some(&n)) => (p + u64::from(gm.cluster_count), t + u64::from(n)),
            _ => (p, t),
        }
    })
}

/// Whether culling `pairs` `(row, cluster)` pairs of `tris` triangles on the GPU every frame
/// beats a draw list built once per row change: from `OCCLUSION_MIN_INDICES` indices, at `>= 32`
/// indices per pair like `CullPass` chunks.
pub fn chain_pays(pairs: u64, tris: u64) -> bool {
    let indices = 3 * tris;
    indices >= u64::from(crate::occlusion::OCCLUSION_MIN_INDICES) && indices >= 32 * pairs
}

/// Whether every GPU scene v2 buffer of `pkt` fits one default-size storage binding.
pub fn pool_fits(pkt: &ScenePacket) -> bool {
    let (pool, rows) = (&pkt.pool, pkt.row_mesh.len() as u64);
    let (pairs, tris) = pool_pairs_tris(pkt);
    let bytes = [
        16 * pool.vertices.len() as u64,
        4 * pool.words.len() as u64,
        48 * pool.clusters.len() as u64,
        32 * pool.meshes.len() as u64,
        32 * rows,
        4 * (rows + rows.div_ceil(256) + 4 * pairs + pairs.div_ceil(256) + 3 * tris),
    ];
    pairs < MAX_PAIRS && bytes.iter().all(|&b| b <= MAX_BINDING_BYTES)
}

/// The v2 layout of a v1 packet; packets without row spans or already pooled are returned as is.
/// Opaque rows with equal vertices and triangles share one pool mesh.
pub fn pooled(pkt: &ScenePacket) -> ScenePacket {
    let n = pkt.instances.len();
    let mut out = pkt.clone();
    if pkt.row_spans.len() != n || !pkt.row_mesh.is_empty() {
        return out;
    }
    let opaque = opaque_split(pkt);
    let (mut pool, mut row_mesh) = (MeshPool::default(), vec![NO_MESH; n]);
    let mut meshes: HashMap<(Vec<u8>, Vec<u32>), u32> = HashMap::new();
    for (r, sp) in pkt.row_spans.iter().enumerate() {
        let idx = pkt.indices.get(sp.indices()).unwrap_or(&[]);
        let (Some(&lo), Some(&hi)) = (idx.iter().min(), idx.iter().max()) else {
            continue;
        };
        let src = pkt.vertices.get(lo as usize..=hi as usize);
        let (Some(src), true) = (src, sp.idx[1] <= opaque) else {
            continue;
        };
        let verts: Vec<GpuVertex> = src
            .iter()
            .map(|v| GpuVertex {
                object_row: 0,
                ..*v
            })
            .collect();
        let local: Vec<u32> = idx.iter().map(|i| i - lo).collect();
        let key = (bytemuck::cast_slice(&verts).to_vec(), local);
        let id = match meshes.get(&key) {
            Some(&id) => Some(id),
            None => pool.insert(&verts, &key.1),
        };
        if let Some(id) = id {
            meshes.insert(key, id);
            row_mesh[r] = id;
        }
    }
    repack(&mut out, row_mesh, pool);
    out
}

/// Give `pkt` the pool and the rows' meshes, keeping vertices and indices only for rows without
/// a mesh: opaque rows first, then translucent rows in their original order.
pub fn repack(pkt: &mut ScenePacket, row_mesh: Vec<u32>, pool: MeshPool) {
    let opaque = opaque_split(pkt);
    let old = (
        std::mem::take(&mut pkt.vertices),
        std::mem::take(&mut pkt.indices),
    );
    let spans = pkt.row_spans.clone();
    let mut translucent = Vec::new();
    for (r, sp) in spans.iter().enumerate() {
        pkt.row_spans[r].vtx = [0, 0];
        let idx = old.1.get(sp.indices()).unwrap_or(&[]);
        let range = idx.iter().min().zip(idx.iter().max());
        let (Some((&lo, &hi)), NO_MESH) = (range, row_mesh.get(r).copied().unwrap_or(NO_MESH))
        else {
            pkt.row_spans[r].idx = [0, 0];
            continue;
        };
        if sp.idx[1] > opaque {
            translucent.push((sp.idx[0], r, lo, hi));
        } else {
            copy_row(&old, sp, pkt, r, [lo, hi]);
        }
    }
    pkt.opaque_index_count = pkt.indices.len() as u32;
    translucent.sort_unstable();
    for (_, r, lo, hi) in translucent {
        copy_row(&old, &spans[r], pkt, r, [lo, hi]);
    }
    pkt.has_translucent |= pkt.indices.len() as u32 > pkt.opaque_index_count;
    (pkt.row_mesh, pkt.pool) = (row_mesh, pool);
}

/// Append row `r`'s vertices `lo..=hi` of `old` and its triangles `sp`, re-based onto them.
fn copy_row(
    old: &(Vec<GpuVertex>, Vec<u32>),
    sp: &RowSpan,
    out: &mut ScenePacket,
    r: usize,
    [lo, hi]: [u32; 2],
) {
    let Some(src) = old.0.get(lo as usize..=hi as usize) else {
        return;
    };
    let (v0, i0) = (out.vertices.len() as u32, out.indices.len() as u32);
    out.vertices.extend_from_slice(src);
    let idx = old.1.get(sp.indices()).unwrap_or(&[]);
    out.indices.extend(idx.iter().map(|i| i - lo + v0));
    if let Some(o) = out.row_spans.get_mut(r) {
        (o.vtx, o.idx) = (
            [v0, out.vertices.len() as u32],
            [i0, out.indices.len() as u32],
        );
    }
}

/// The v1 layout of a v2 packet: pool rows get their own vertices and indices again.
pub fn unpool(pkt: &ScenePacket) -> ScenePacket {
    let mut out = pkt.clone();
    unpool_in_place(&mut out);
    out
}

/// `unpool` without copying the packet's other buffers.
pub fn unpool_in_place(pkt: &mut ScenePacket) {
    if pkt.row_mesh.is_empty() {
        return;
    }
    let opaque = opaque_split(pkt);
    let (pool, row_mesh) = (
        std::mem::take(&mut pkt.pool),
        std::mem::take(&mut pkt.row_mesh),
    );
    let old = std::mem::take(&mut pkt.indices);
    let spans = pkt.row_spans.clone();
    for (r, sp) in spans.iter().enumerate() {
        let mesh = row_mesh.get(r).copied().unwrap_or(NO_MESH);
        let i0 = pkt.indices.len() as u32;
        if pool.meshes.get(mesh as usize).is_some() {
            let v0 = pkt.vertices.len() as u32;
            for c in pool.mesh_clusters(mesh) {
                let base = pkt.vertices.len() as u32;
                for k in 0..c.vtx_count() {
                    let Some(p) = pool.vertices.get((c.vtx_base + k) as usize) else {
                        continue;
                    };
                    let color = if c.counts & CLUSTER_VERTEX_COLORS != 0 {
                        pool.words.get((c.color + k) as usize).copied().unwrap_or(0)
                    } else {
                        c.color
                    };
                    pkt.vertices.push(GpuVertex {
                        position: p.position,
                        normal: p.normal,
                        color_rgba: color,
                        object_row: r as u32,
                    });
                }
                let words = pool
                    .words
                    .get(c.tri_base as usize..(c.tri_base + c.tri_count()) as usize);
                for &w in words.unwrap_or(&[]) {
                    pkt.indices
                        .extend([0, 8, 16].map(|s| base + ((w >> s) & 0xff)));
                }
            }
            pkt.row_spans[r] = RowSpan {
                vtx: [v0, pkt.vertices.len() as u32],
                idx: [i0, pkt.indices.len() as u32],
                ..*sp
            };
        } else if sp.idx[1] > sp.idx[0] && sp.idx[1] <= opaque {
            pkt.indices
                .extend_from_slice(old.get(sp.indices()).unwrap_or(&[]));
            pkt.row_spans[r].idx = [i0, pkt.indices.len() as u32];
        }
    }
    let shift = i64::from(pkt.indices.len() as u32) - i64::from(opaque);
    pkt.opaque_index_count = pkt.indices.len() as u32;
    pkt.indices
        .extend_from_slice(old.get(opaque as usize..).unwrap_or(&[]));
    shift_translucent(&spans, pkt, opaque, shift);
}

/// Move the spans of the translucent rows of `orig` by the change of the opaque range's length.
fn shift_translucent(orig: &[RowSpan], out: &mut ScenePacket, opaque: u32, shift: i64) {
    for (sp, orig) in out.row_spans.iter_mut().zip(orig) {
        if orig.idx[0] >= opaque && orig.idx[1] > orig.idx[0] {
            sp.idx = orig.idx.map(|i| (i64::from(i) + shift) as u32);
        }
    }
}

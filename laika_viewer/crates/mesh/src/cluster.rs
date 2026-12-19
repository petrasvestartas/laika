//! Pure-Rust spatial clusterizer: `morton_order` sorts a mesh's triangles along a Morton curve of
//! their centroids, and `cut_clusters` splits that sequence greedily into clusters of
//! `<= 128` triangles and `<= 255` distinct vertices, so one `u8` addresses a cluster vertex.

use crate::layout::GpuVertex;

/// Triangles per cluster: `7` bits of a triangle entry (`cluster_item << 7 | tri`).
pub const CLUSTER_TRIS: usize = 128;
/// Distinct vertices per cluster, addressable by one `u8` local index.
pub const CLUSTER_VERTS: usize = 255;
/// A cluster whose box diagonal would more than double is closed once it holds this many
/// triangles: the Morton curve has jumped to a distant part of the mesh.
const GROW_MIN_TRIS: usize = 32;
const GROW_FACTOR_SQ: f32 = 4.0;

/// Spread the low `10` bits of `v` to every third bit.
fn spread10(v: u32) -> u32 {
    let mut x = v & 0x3ff;
    x = (x | (x << 16)) & 0x0300_00ff;
    x = (x | (x << 8)) & 0x0300_f00f;
    x = (x | (x << 4)) & 0x030c_30c3;
    (x | (x << 2)) & 0x0924_9249
}

/// `30`-bit Morton code of `p` quantized to `1024` cells per axis of `[lo, lo + size]`.
fn morton(p: [f32; 3], lo: [f32; 3], inv: [f32; 3]) -> u32 {
    let q = |k: usize| ((p[k] - lo[k]) * inv[k]).clamp(0.0, 1023.0) as u32;
    spread10(q(0)) | (spread10(q(1)) << 1) | (spread10(q(2)) << 2)
}

/// Stable sort of whole triangles by the Morton code of their centroids. Sorting an already
/// sorted mesh keeps its order, so clustering is idempotent. Leaves `indices` untouched when an
/// index is out of range or the count is not a multiple of three.
pub fn morton_order(vertices: &[GpuVertex], indices: &mut [u32]) {
    let n = indices.len() / 3;
    if n < 2
        || !indices.len().is_multiple_of(3)
        || indices.iter().any(|&i| i as usize >= vertices.len())
    {
        return;
    }
    let centroid = |t: usize| -> [f32; 3] {
        let p = |c: usize| vertices[indices[3 * t + c] as usize].position;
        let (a, b, c) = (p(0), p(1), p(2));
        core::array::from_fn(|k| (a[k] + b[k] + c[k]) / 3.0)
    };
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    let cents: Vec<[f32; 3]> = (0..n).map(centroid).collect();
    for c in &cents {
        for k in 0..3 {
            lo[k] = lo[k].min(c[k]);
            hi[k] = hi[k].max(c[k]);
        }
    }
    let inv = core::array::from_fn(|k| {
        let d = hi[k] - lo[k];
        if d > 0.0 && d.is_finite() {
            1023.0 / d
        } else {
            0.0
        }
    });
    let mut keys: Vec<(u32, u32)> = cents
        .iter()
        .enumerate()
        .map(|(t, &c)| (morton(c, lo, inv), t as u32))
        .collect();
    keys.sort_unstable();
    let old = indices.to_vec();
    for (dst, &(_, t)) in keys.iter().enumerate() {
        let s = 3 * t as usize;
        indices[3 * dst..3 * dst + 3].copy_from_slice(&old[s..s + 3]);
    }
}

fn diag_sq(lo: [f32; 3], hi: [f32; 3]) -> f32 {
    (0..3).map(|k| (hi[k] - lo[k]).max(0.0).powi(2)).sum()
}

/// `[first triangle, triangle count]` runs of `indices` in order: each run holds `<= 128`
/// triangles and `<= 255` distinct vertices, and closes early when its box would grow too much.
/// Returns `None` when an index is out of range.
pub fn cut_clusters(positions: &[[f32; 3]], indices: &[u32]) -> Option<Vec<[u32; 2]>> {
    let n = indices.len() / 3;
    let mut seen = vec![u32::MAX; positions.len()];
    let mut out: Vec<[u32; 2]> = Vec::with_capacity(n.div_ceil(CLUSTER_TRIS));
    let (mut first, mut verts) = (0usize, 0usize);
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for t in 0..n {
        let tri = &indices[3 * t..3 * t + 3];
        let mut fresh = 0;
        let (mut tlo, mut thi) = (lo, hi);
        for (c, &i) in tri.iter().enumerate() {
            let p = *positions.get(i as usize)?;
            let repeat = tri[..c].contains(&i);
            if seen[i as usize] != out.len() as u32 && !repeat {
                fresh += 1;
            }
            for k in 0..3 {
                tlo[k] = tlo[k].min(p[k]);
                thi[k] = thi[k].max(p[k]);
            }
        }
        let count = t - first;
        let grows = count >= GROW_MIN_TRIS && diag_sq(tlo, thi) > GROW_FACTOR_SQ * diag_sq(lo, hi);
        if count > 0 && (count == CLUSTER_TRIS || verts + fresh > CLUSTER_VERTS || grows) {
            out.push([first as u32, count as u32]);
            (first, verts) = (t, 0);
            (tlo, thi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for &i in tri {
                let p = positions[i as usize];
                for k in 0..3 {
                    tlo[k] = tlo[k].min(p[k]);
                    thi[k] = thi[k].max(p[k]);
                }
            }
        }
        let id = out.len() as u32;
        for &i in tri {
            if seen[i as usize] != id {
                seen[i as usize] = id;
                verts += 1;
            }
        }
        (lo, hi) = (tlo, thi);
    }
    if n > first {
        out.push([first as u32, (n - first) as u32]);
    }
    Some(out)
}

//! Point-cloud LOD nodes (`CloudNode`) and the shuffled Morton order of each node's markers:
//! Morton-sorted points cut into `128`-point batches whose order is shuffled (Schütz et al. 2021).

use crate::layout::MarkerDot;
use laika_rs::PointCloud;

/// Points per compute-rasterizer workgroup; Morton batches have exactly this size.
pub const CLOUD_BATCH: usize = 128;
/// `CloudNode::parent` of a root node.
pub const NO_PARENT: u32 = u32::MAX;

/// One octree node: markers `[first, first + count)` of its batch, a spacing-limited subsample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CloudNode {
    pub first: u32,
    pub count: u32,
    pub parent: u32,
    pub level: u32,
    pub spacing_mm: f32,
}

/// Nodes of `cloud`'s octree clipped to its first `emitted` points, offset by `base` markers.
/// A node starts after its ancestors, so a clipped prefix keeps every parent of a kept node.
pub(crate) fn cloud_nodes(cloud: &PointCloud, emitted: usize, base: usize) -> Vec<CloudNode> {
    let n = cloud.lod_node_count();
    let mut parent = vec![NO_PARENT; n];
    for i in 0..n {
        for c in cloud.lod_children(i) {
            if let Some(slot) = usize::try_from(c).ok().and_then(|c| parent.get_mut(c)) {
                *slot = i as u32;
            }
        }
    }
    let mut remap = vec![NO_PARENT; n];
    let mut out = Vec::new();
    for (i, &up) in parent.iter().enumerate() {
        let (first, count) = cloud.lod_range(i);
        let (Ok(first), Ok(count)) = (usize::try_from(first), usize::try_from(count)) else {
            continue;
        };
        let end = (first + count).min(emitted);
        if first >= end {
            continue;
        }
        remap[i] = out.len() as u32;
        out.push(CloudNode {
            first: (base + first) as u32,
            count: (end - first) as u32,
            parent: up,
            level: cloud.lod_level(i).max(0) as u32,
            spacing_mm: cloud.lod_spacing(i) as f32,
        });
    }
    for node in &mut out {
        node.parent = remap
            .get(node.parent as usize)
            .copied()
            .unwrap_or(NO_PARENT);
    }
    out
}

/// Spread the low `21` bits of `v` to every third bit.
fn spread3(v: u64) -> u64 {
    let mut x = v & 0x1f_ffff;
    x = (x | x << 32) & 0x001f_0000_0000_ffff;
    x = (x | x << 16) & 0x001f_0000_ff00_00ff;
    x = (x | x << 8) & 0x100f_00f0_0f00_f00f;
    x = (x | x << 4) & 0x10c3_0c30_c30c_30c3;
    (x | x << 2) & 0x1249_2492_4924_9249
}

fn morton_key(p: [f32; 3], lo: [f32; 3], inv: [f32; 3]) -> u64 {
    let q = |k: usize| (((p[k] - lo[k]) * inv[k]).clamp(0.0, 2_097_151.0)) as u64;
    spread3(q(0)) | spread3(q(1)) << 1 | spread3(q(2)) << 2
}

/// SplitMix64: a deterministic generator for the batch shuffle.
fn split_mix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Sort `dots` by Morton code, then shuffle its full `128`-point batches (the partial batch stays
/// last). Each batch stays spatially compact for its bounding-box test, while neighbouring
/// batches land far apart, which spreads atomic and raster contention across the screen.
pub fn morton_shuffle(dots: &mut [MarkerDot], seed: u64) {
    if dots.len() < 2 {
        return;
    }
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for d in dots.iter() {
        for k in 0..3 {
            lo[k] = lo[k].min(d.position[k]);
            hi[k] = hi[k].max(d.position[k]);
        }
    }
    let inv = core::array::from_fn(|k| {
        let ext = hi[k] - lo[k];
        if ext > 0.0 { 2_097_151.0 / ext } else { 0.0 }
    });
    dots.sort_by_cached_key(|d| morton_key(d.position, lo, inv));
    let full = dots.len() / CLOUD_BATCH;
    if full < 2 {
        return;
    }
    let mut perm: Vec<u32> = (0..full as u32).collect();
    let mut state = seed;
    for i in (1..full).rev() {
        let j = (split_mix(&mut state) % (i as u64 + 1)) as usize;
        perm.swap(i, j);
    }
    permute_batches(dots, &perm);
}

/// Move batch `perm[i]` to slot `i` in place, one `128`-point buffer per permutation cycle.
fn permute_batches(dots: &mut [MarkerDot], perm: &[u32]) {
    let mut done = vec![false; perm.len()];
    let mut tmp = [<MarkerDot as bytemuck::Zeroable>::zeroed(); CLOUD_BATCH];
    for start in 0..perm.len() {
        if done[start] {
            continue;
        }
        tmp.copy_from_slice(&dots[start * CLOUD_BATCH..][..CLOUD_BATCH]);
        let mut dst = start;
        loop {
            done[dst] = true;
            let src = perm[dst] as usize;
            if src == start {
                dots[dst * CLOUD_BATCH..][..CLOUD_BATCH].copy_from_slice(&tmp);
                break;
            }
            dots.copy_within(
                src * CLOUD_BATCH..(src + 1) * CLOUD_BATCH,
                dst * CLOUD_BATCH,
            );
            dst = src;
        }
    }
}

/// Apply `morton_shuffle` to every node of a cloud, or to the whole run when it has no nodes.
pub(crate) fn order_cloud(dots: &mut [MarkerDot], nodes: &[CloudNode], base: usize) {
    if nodes.is_empty() {
        morton_shuffle(dots, base as u64);
        return;
    }
    for (i, node) in nodes.iter().enumerate() {
        let start = (node.first as usize).saturating_sub(base);
        if let Some(range) = dots.get_mut(start..start + node.count as usize) {
            morton_shuffle(range, i as u64);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dot(i: u32) -> MarkerDot {
        let f = i as f32;
        MarkerDot {
            position: [(f * 7.31) % 97.0, (f * 3.17) % 89.0, (f * 1.13) % 13.0],
            sub_id: i,
            ..bytemuck::Zeroable::zeroed()
        }
    }

    #[test]
    fn morton_shuffle_is_a_deterministic_permutation_of_compact_batches() {
        let mut a: Vec<MarkerDot> = (0..1_000).map(dot).collect();
        let mut b = a.clone();
        morton_shuffle(&mut a, 9);
        morton_shuffle(&mut b, 9);
        assert_eq!(a, b);
        let mut ids: Vec<u32> = a.iter().map(|d| d.sub_id).collect();
        ids.sort_unstable();
        assert_eq!(ids, (0..1_000).collect::<Vec<_>>());
        morton_shuffle(&mut b, 10);
        assert_ne!(a, b);
        assert_eq!(
            a[1_000 - 1_000 % CLOUD_BATCH..],
            b[1_000 - 1_000 % CLOUD_BATCH..]
        );
        assert_eq!(spread3(0b11), 0b1001);
    }
}

//! CPU tables for the compute point rasterizer: level-ordered `GpuNode`s (explicit octree nodes
//! plus one implicit root per cloud run without them), `128`-point `GpuBatch`es split at node and
//! chunk boundaries, and the marker runs (CAD `Point`s) that stay on the splat pipeline.

use crate::packet::ScenePacket;
use bytemuck::{Pod, Zeroable};
use laika_viewer_mesh::{CLOUD_BATCH, MarkerDot, NO_PARENT};

pub const MAX_LEVELS: usize = 32;
/// `GpuBatch::node_count` keeps the node index in its low `24` bits.
pub const MAX_NODES: usize = 1 << 24;
/// More splat-only runs than this keep the whole scene on the splat path.
pub const MAX_SPLAT_RUNS: usize = 4_096;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct GpuBatch {
    pub lo: [f32; 3],
    pub first: u32,
    pub hi: [f32; 3],
    pub node_count: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct GpuNode {
    pub lo: [f32; 3],
    pub row: u32,
    pub hi: [f32; 3],
    pub parent: u32,
    pub spacing: f32,
    pub count: u32,
    pub radius: f32,
    pub level: u32,
}

const _: () = assert!(size_of::<GpuBatch>() == 32 && size_of::<GpuNode>() == 48);

/// Everything the compute path uploads for one geometry revision.
#[derive(Debug)]
pub struct PointTables {
    pub nodes: Vec<GpuNode>,
    pub level_start: [u32; MAX_LEVELS + 1],
    pub chunk_batches: Vec<Vec<GpuBatch>>,
    pub splat_runs: Vec<[u32; 2]>,
    pub cloud_points: u64,
}

struct Span {
    first: usize,
    count: usize,
    parent: u32,
    level: u32,
    spacing: f32,
}

fn is_cloud(m: &MarkerDot) -> bool {
    m.radius_px < 0.0
}

/// A node is usable when its range holds cloud markers of one row and one splat radius.
fn uniform_range(dots: &[MarkerDot]) -> bool {
    let Some(first) = dots.first() else {
        return false;
    };
    dots.iter().all(|dot| {
        is_cloud(dot)
            && dot.object_row == first.object_row
            && dot.radius_px.to_bits() == first.radius_px.to_bits()
    })
}

/// Accept non-overlapping explicit nodes, keep parents that were accepted at a lower level.
fn explicit_spans(pkt: &ScenePacket) -> Vec<Span> {
    let (n, src) = (pkt.markers.len(), &pkt.cloud_nodes);
    let mut order: Vec<usize> = (0..src.len()).collect();
    order.sort_by_key(|&i| src[i].first);
    let (mut keep, mut end) = (vec![false; src.len()], 0_usize);
    for i in order {
        let (f, c) = (src[i].first as usize, src[i].count as usize);
        if c > 0 && f >= end && f + c <= n && (src[i].level as usize) < MAX_LEVELS {
            keep[i] = uniform_range(&pkt.markers[f..f + c]);
            end = if keep[i] { f + c } else { end };
        }
    }
    let mut index = vec![NO_PARENT; src.len()];
    let mut kept = 0;
    for (slot, &is_kept) in index.iter_mut().zip(&keep) {
        if is_kept {
            *slot = kept;
            kept += 1;
        }
    }
    let mut spans = Vec::new();
    for (node, &is_kept) in src.iter().zip(&keep) {
        if !is_kept {
            continue;
        }
        let up = node.parent as usize;
        let parent_ok = keep.get(up).copied().unwrap_or(false) && src[up].level < node.level;
        spans.push(Span {
            first: node.first as usize,
            count: node.count as usize,
            parent: if parent_ok { index[up] } else { NO_PARENT },
            level: node.level,
            spacing: node.spacing_mm,
        });
    }
    spans
}

/// Build the tables, or `None` when there is no cloud or a table limit is exceeded.
pub fn build_point_tables(pkt: &ScenePacket, chunk_len: usize) -> Option<PointTables> {
    if chunk_len == 0 || !chunk_len.is_multiple_of(CLOUD_BATCH) || pkt.markers.is_empty() {
        return None;
    }
    let dots = &pkt.markers;
    let mut spans = explicit_spans(pkt);
    let mut covered = vec![false; dots.len()];
    for s in &spans {
        covered[s.first..s.first + s.count].fill(true);
    }
    let mut tables = PointTables {
        nodes: Vec::new(),
        level_start: [0; MAX_LEVELS + 1],
        chunk_batches: Vec::new(),
        splat_runs: Vec::new(),
        cloud_points: 0,
    };
    let mut i = 0_usize;
    while i < dots.len() {
        if covered[i] {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        if is_cloud(&dots[i]) {
            let same = |m: &MarkerDot| {
                is_cloud(m)
                    && m.object_row == dots[i].object_row
                    && m.radius_px.to_bits() == dots[i].radius_px.to_bits()
            };
            while j < dots.len() && !covered[j] && same(&dots[j]) {
                j += 1;
            }
            spans.push(Span {
                first: i,
                count: j - i,
                parent: NO_PARENT,
                level: 0,
                spacing: -dots[i].radius_px,
            });
        } else {
            while j < dots.len() && !covered[j] && !is_cloud(&dots[j]) {
                j += 1;
            }
            tables.splat_runs.push([i as u32, j as u32]);
        }
        i = j;
    }
    if spans.is_empty() || spans.len() > MAX_NODES || tables.splat_runs.len() > MAX_SPLAT_RUNS {
        return None;
    }
    let mut order: Vec<usize> = (0..spans.len()).collect();
    order.sort_by_key(|&k| (spans[k].level, spans[k].first));
    let mut remap = vec![NO_PARENT; spans.len()];
    for (new, &old) in order.iter().enumerate() {
        remap[old] = new as u32;
    }
    tables.chunk_batches = vec![Vec::new(); dots.len().div_ceil(chunk_len)];
    for &k in &order {
        let s = &spans[k];
        tables.level_start[s.level as usize + 1] += 1;
        let ni = tables.nodes.len() as u32;
        let node = push_batches(&mut tables.chunk_batches, dots, s, ni, chunk_len);
        tables.nodes.push(GpuNode {
            parent: remap.get(s.parent as usize).copied().unwrap_or(NO_PARENT),
            level: s.level,
            spacing: if s.spacing > 0.0 {
                s.spacing
            } else {
                -node.radius
            },
            ..node
        });
        tables.cloud_points += s.count as u64;
    }
    for l in 0..MAX_LEVELS {
        tables.level_start[l + 1] += tables.level_start[l];
    }
    Some(tables)
}

/// Cut one node into batches (never across a chunk) and return it with its bounding box.
fn push_batches(
    out: &mut [Vec<GpuBatch>],
    dots: &[MarkerDot],
    s: &Span,
    ni: u32,
    chunk_len: usize,
) -> GpuNode {
    let mut node = GpuNode {
        lo: [f32::MAX; 3],
        hi: [f32::MIN; 3],
        row: dots[s.first].object_row,
        count: s.count as u32,
        radius: dots[s.first].radius_px,
        ..GpuNode::default()
    };
    let (mut at, end) = (s.first, s.first + s.count);
    while at < end {
        let chunk_end = (at / chunk_len + 1) * chunk_len;
        let stop = end.min(chunk_end).min(at + CLOUD_BATCH);
        let mut b = GpuBatch {
            lo: [f32::MAX; 3],
            hi: [f32::MIN; 3],
            first: (at % chunk_len) as u32,
            node_count: ni | ((stop - at - 1) as u32) << 24,
        };
        for m in &dots[at..stop] {
            for k in 0..3 {
                b.lo[k] = b.lo[k].min(m.position[k]);
                b.hi[k] = b.hi[k].max(m.position[k]);
            }
        }
        for k in 0..3 {
            node.lo[k] = node.lo[k].min(b.lo[k]);
            node.hi[k] = node.hi[k].max(b.hi[k]);
        }
        if let Some(list) = out.get_mut(at / chunk_len) {
            list.push(b);
        }
        at = stop;
    }
    node
}

/// Positions of chunk `k` as packed `x, y, z` floats (`12 B` a marker).
pub fn chunk_positions(dots: &[MarkerDot], k: usize, chunk_len: usize) -> Vec<f32> {
    let start = (k * chunk_len).min(dots.len());
    let part = &dots[start..(start + chunk_len).min(dots.len())];
    part.iter().flat_map(|m| m.position).collect()
}

//! Dirty-row upload: `row_ranges` coalesces the rows a refresh changed, `SolidBlocks` keeps the
//! visible solids' world box in a binary tree over `8`-row leaves, and `SceneGpu::write_dirty_rows` rewrites only
//! those byte ranges of the instance and translation buffers.

use crate::device::RenderDevice;
use crate::packet::ScenePacket;
use crate::scene_gpu::SceneGpu;
use laika_viewer_mesh::InstanceRow;

/// Rows per `SolidBlocks` leaf.
pub const BLOCK_ROWS: usize = 8;
/// Writing one more range costs about as much as uploading this many more rows (`~1.6 µs`
/// against `~19 ns` per `128 B` row, RTX 4080 Laptop); a whole upload wins past that.
pub const RANGE_COST_ROWS: usize = 64;
/// Changed rows at most this many rows apart share one range.
pub const RANGE_GAP_ROWS: u32 = RANGE_COST_ROWS as u32;
/// Up to this many ranges are written directly; more are packed into one staging write and
/// copied range by range on the GPU, because each `write_buffer` call costs about `2 µs`.
pub const DIRECT_RANGES: usize = 4;

/// Row buffers are also copy sources, so tests can read back what range writes left in them.
pub(crate) const ROW_USAGE: wgpu::BufferUsages = wgpu::BufferUsages::STORAGE
    .union(wgpu::BufferUsages::COPY_DST)
    .union(wgpu::BufferUsages::COPY_SRC);

/// World `(min, max)` box in millimetres.
pub type Box3 = ([f64; 3], [f64; 3]);

/// Half-open `[start, end)` ranges over sorted, distinct `rows`, joining gaps of `<= gap` rows.
pub fn row_ranges(rows: &[u32], gap: u32) -> Vec<[u32; 2]> {
    let mut out: Vec<[u32; 2]> = Vec::new();
    for &r in rows {
        match out.last_mut() {
            Some(last) if r <= last[1].saturating_add(gap) => last[1] = last[1].max(r + 1),
            _ => out.push([r, r.saturating_add(1)]),
        }
    }
    out
}

/// The box no point is in: merging it changes nothing.
const EMPTY: Box3 = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);

fn merge((a0, a1): Box3, (b0, b1): Box3) -> Box3 {
    (
        core::array::from_fn(|k| a0[k].min(b0[k])),
        core::array::from_fn(|k| a1[k].max(b1[k])),
    )
}

/// Visible solid world boxes reduced per `BLOCK_ROWS` rows, then up a binary tree whose root is
/// the scene box. Min and max are exact in any order, so the root equals one pass over every row;
/// a changed row re-reduces its block and `log2(blocks)` tree nodes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SolidBlocks {
    /// Packet revision the blocks describe; `0` never matches.
    pub revision: u64,
    blocks: usize,
    /// Heap order: node `i` merges `2i` and `2i + 1`; the blocks are the leaves from `tree.len() / 2`.
    tree: Vec<Box3>,
}

impl SolidBlocks {
    /// Reduce every block of `pkt`, stamped with its revision.
    pub fn rebuild(pkt: &ScenePacket) -> Self {
        let blocks = pkt.instances.len().div_ceil(BLOCK_ROWS);
        let leaf0 = blocks.next_power_of_two();
        let mut tree = vec![EMPTY; 2 * leaf0];
        for b in 0..blocks {
            tree[leaf0 + b] = block_box(pkt, b);
        }
        for i in (1..leaf0).rev() {
            tree[i] = merge(tree[2 * i], tree[2 * i + 1]);
        }
        Self {
            revision: pkt.revision,
            blocks,
            tree,
        }
    }

    /// Whether the blocks describe `pkt` as it is now.
    pub fn matches(&self, pkt: &ScenePacket) -> bool {
        self.revision != 0
            && self.revision == pkt.revision
            && self.blocks == pkt.instances.len().div_ceil(BLOCK_ROWS)
    }

    /// Re-reduce the blocks holding the sorted `rows` and their tree ancestors.
    pub fn update(&mut self, pkt: &ScenePacket, rows: &[u32]) {
        let (leaf0, mut last) = (self.tree.len() / 2, usize::MAX);
        for &r in rows {
            let b = r as usize / BLOCK_ROWS;
            if b == last || b >= self.blocks {
                continue;
            }
            last = b;
            let mut i = leaf0 + b;
            self.tree[i] = block_box(pkt, b);
            while i > 1 {
                i /= 2;
                self.tree[i] = merge(self.tree[2 * i], self.tree[2 * i + 1]);
            }
        }
    }

    /// World box over all rows, `None` when no solid is shown.
    pub fn total(&self) -> Option<Box3> {
        let (lo, hi) = *self.tree.get(1)?;
        if lo[0] <= hi[0] { Some((lo, hi)) } else { None }
    }
}

fn block_box(pkt: &ScenePacket, b: usize) -> Box3 {
    let end = ((b + 1) * BLOCK_ROWS).min(pkt.instances.len());
    let mut block = EMPTY;
    for row in b * BLOCK_ROWS..end {
        if let Some(row_box) = pkt.visible_solid_box(row) {
            block = merge(block, row_box);
        }
    }
    block
}

impl SceneGpu {
    /// Rewrite only `pkt.dirty_rows` when they describe the step from the revision on the GPU;
    /// `false` asks the caller for a whole upload.
    pub(crate) fn write_dirty_rows(&mut self, rd: &RenderDevice, pkt: &ScenePacket) -> bool {
        let n = pkt.instances.len();
        let fits = pkt.dirty_base != 0
            && pkt.dirty_base == self.revision
            && pkt.doc_id == self.doc_id
            && n == pkt.world_translations_mm.len()
            && n == self.world_translations_mm.len()
            && self.instance_buf.size() >= (n * size_of::<InstanceRow>()) as u64
            && self.translation_buf.size() >= (n * 16) as u64;
        let in_range = |&[a, b]: &[u32; 2]| a < b && b as usize <= n;
        if !fits || !pkt.dirty_rows.iter().all(in_range) {
            return false;
        }
        let ranges = pkt.dirty_rows.as_slice();
        let rows: usize = ranges.iter().map(|[a, b]| (b - a) as usize).sum();
        if rows + ranges.len() * RANGE_COST_ROWS >= n {
            return false;
        }
        let stride = size_of::<InstanceRow>();
        let (mut packed, mut moved) = (Vec::with_capacity(rows * stride), Vec::new());
        for &[a, b] in ranges {
            let (a, b) = (a as usize, b as usize);
            self.world_translations_mm[a..b].copy_from_slice(&pkt.world_translations_mm[a..b]);
            moved.extend(
                self.rebase
                    .rebase_translations(&self.world_translations_mm[a..b]),
            );
            packed.extend_from_slice(bytemuck::cast_slice(&pkt.instances[a..b]));
        }
        packed.extend_from_slice(bytemuck::cast_slice(&moved));
        let dst = [(&self.instance_buf, stride), (&self.translation_buf, 16)];
        if ranges.len() <= DIRECT_RANGES {
            let mut at = 0;
            for (buf, size) in dst {
                for &[a, b] in ranges {
                    let len = (b - a) as usize * size;
                    let src = &packed[at..at + len];
                    rd.queue.write_buffer(buf, (a as usize * size) as u64, src);
                    at += len;
                }
            }
        } else {
            let need = packed.len() as u64;
            if self.row_staging.as_ref().is_none_or(|b| b.size() < need) {
                self.row_staging = Some(rd.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("row-staging"),
                    size: need.next_power_of_two(),
                    usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
            }
            let Some(staging) = &self.row_staging else {
                return false;
            };
            rd.queue.write_buffer(staging, 0, &packed);
            let mut enc = rd.device.create_command_encoder(&Default::default());
            let mut at = 0;
            for (buf, size) in dst {
                for &[a, b] in ranges {
                    let len = ((b - a) as usize * size) as u64;
                    enc.copy_buffer_to_buffer(staging, at, buf, (a as usize * size) as u64, len);
                    at += len;
                }
            }
            rd.queue.submit(Some(enc.finish()));
        }
        let cull = self.scene2.write_rows(rd, &pkt.instances, ranges);
        self.row_upload_bytes = (rows * (size_of::<InstanceRow>() + 16)) as u64 + cull;
        true
    }

    /// Write the instance `rows` listed in `which` (hover and pick flag edits outside a refresh).
    pub fn write_instance_rows(&self, rd: &RenderDevice, rows: &[InstanceRow], which: &[usize]) {
        let stride = size_of::<InstanceRow>();
        for &r in which {
            let fits = self.instance_buf.size() >= ((r + 1) * stride) as u64;
            if let (true, Some(row)) = (fits, rows.get(r)) {
                let at = (r * stride) as u64;
                rd.queue
                    .write_buffer(&self.instance_buf, at, bytemuck::bytes_of(row));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_join_short_gaps_and_keep_long_ones() {
        assert!(row_ranges(&[], 8).is_empty());
        assert_eq!(row_ranges(&[3], 8), vec![[3, 4]]);
        assert_eq!(row_ranges(&[0, 1, 2, 9, 30], 8), vec![[0, 10], [30, 31]]);
        assert_eq!(row_ranges(&[5, 6, 7], 0), vec![[5, 8]]);
    }
}

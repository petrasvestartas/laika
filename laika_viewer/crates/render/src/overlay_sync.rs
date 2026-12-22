//! `OverlayCull` upload: chunk and slot buffers rebuilt per geometry revision, the cull and draw
//! bind groups rebuilt only when a scene buffer, page or the id buffer changed, and the world box
//! of every overlay whose CPU frustum check skips culling that cannot pay.

use crate::cull::CullChunk;
use crate::device::{RenderDevice, RenderOptions};
use crate::overlay_chunks::{ALWAYS, build_overlay_layout};
use crate::overlay_cull::{ARGS_BYTES, OverlayCull};
use crate::packet::ScenePacket;
use crate::pass_util::bind;
use crate::pipelines::empty_buf;
use crate::scene_gpu::SceneGpu;
use laika_viewer_geometry::OrbitCamera;
use wgpu::BufferUsages as U;

/// What one overlay cull call of a frame sees and culls.
pub struct OverlayFrame<'a> {
    pub cam: &'a OrbitCamera,
    pub size: [u32; 2],
    pub opts: &'a RenderOptions,
    /// Kinds this call culls: strokes, markers, curves.
    pub kinds: [bool; 3],
    /// Markers are depth-tested into this depth (not drawn into the EDL cloud target).
    pub tested: bool,
}

impl OverlayCull {
    /// Rebuild chunks and slots for new geometry; `None` leaves every overlay drawn in full.
    pub(crate) fn rebuild(&mut self, rd: &RenderDevice, pkt: &ScenePacket) {
        (self.slots, self.chunks, self.items, self.bgs) = (Vec::new(), 0, [0; 3], None);
        self.row_boxes = None;
        self.bound.clear();
        let total = pkt.strokes.len() + pkt.markers.len() + pkt.nurbs.total_curve_segs as usize;
        if !self.supported || total < self.min_items as usize {
            return;
        }
        let Some(l) = build_overlay_layout(pkt, self.max_binding / 4) else {
            return;
        };
        let n = l.chunks.len() as u32;
        if n == 0 {
            return;
        }
        let (dev, q, st) = (&rd.device, &rd.queue, U::STORAGE);
        let grow = |buf: &mut wgpu::Buffer, label, bytes: u64| {
            if buf.size() < bytes {
                *buf = empty_buf(dev, label, st, bytes.next_power_of_two());
            }
        };
        grow(&mut self.chunk_buf, "overlay-chunks", 48 * u64::from(n));
        grow(&mut self.offset_buf, "overlay-offsets", offset_bytes(n));
        grow(
            &mut self.slot_buf,
            "overlay-slots",
            32 * l.slots.len() as u64,
        );
        grow(
            &mut self.visible_buf,
            "overlay-visible",
            (4 * l.ids).max(256),
        );
        self.row_boxes = row_boxes(&l.chunks, pkt.instances.len());
        q.write_buffer(&self.chunk_buf, 0, bytemuck::cast_slice(&l.chunks));
        q.write_buffer(&self.slot_buf, 0, bytemuck::cast_slice(&l.slots));
        for s in &l.slots {
            self.items[s.kind.min(2) as usize] += s.items;
        }
        (self.slots, self.chunks) = (l.slots, n);
    }

    /// Point the cached bind groups at `bufs` (frame, instances, translations) and the pages.
    pub(crate) fn bind(
        &mut self,
        dev: &wgpu::Device,
        bufs: [&wgpu::Buffer; 3],
        pages: [&[(wgpu::Buffer, u32)]; 2],
    ) {
        if self.chunks == 0 {
            return;
        }
        let mut key: Vec<wgpu::Buffer> = bufs.iter().map(|b| (*b).clone()).collect();
        for kind_pages in pages {
            for (buffer, _) in kind_pages {
                key.push(buffer.clone());
            }
        }
        key.push(self.visible_buf.clone());
        if self.bgs.is_some() && key == self.bound {
            return;
        }
        // A one-item page can still be the vertex-only buffer `SceneGpu::new` made.
        let vertex_only = self.slots.iter().any(|slot| {
            let kind_pages = pages.get(slot.kind as usize).copied().unwrap_or_default();
            match kind_pages.get(slot.page as usize) {
                Some((buffer, _)) => !buffer.usage().contains(U::STORAGE),
                None => false,
            }
        });
        if vertex_only {
            (self.bgs, self.bound) = (None, Vec::new());
            return;
        }
        let [frame, instances, translations] = bufs;
        let whole = |b: &wgpu::Buffer| b.size().min(self.max_binding);
        let frame_bg = dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("overlay-frame-bg"),
            layout: &self.frame_bgl,
            entries: &[
                bind(0, frame, frame.size()),
                bind(1, instances, whole(instances)),
                bind(2, translations, whole(translations)),
            ],
        });
        let n = u64::from(self.chunks);
        // One parameter block per cull call of a frame: queue writes all land before it runs.
        let bg = |call: u64| {
            let params = wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &self.params,
                    offset: 256 * call,
                    size: wgpu::BufferSize::new(32),
                }),
            };
            let bg = dev.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("overlay-cull-bg"),
                layout: &self.bgl,
                entries: &[
                    params,
                    bind(1, &self.chunk_buf, 48 * n),
                    bind(3, &self.offset_buf, offset_bytes(self.chunks)),
                    bind(5, &self.args_buf, ARGS_BYTES),
                    bind(6, &self.slot_buf, 32 * self.slots.len() as u64),
                    bind(7, &self.visible_buf, whole(&self.visible_buf)),
                ],
            });
            (frame_bg.clone(), bg)
        };
        let bgs = [bg(0), bg(1)];
        self.draw.bind(dev, &self.slots, pages, &self.visible_buf);
        (self.bgs, self.bound) = (Some(bgs), key);
    }
}

/// Per-chunk offsets, block sums (`256` chunks a block) and the kept chunk list.
pub(crate) fn offset_bytes(n: u32) -> u64 {
    4 * (2 * u64::from(n) + u64::from(n.div_ceil(256)))
}

impl SceneGpu {
    /// Rebuild overlay chunks after a geometry change and rebind after a buffer change.
    pub fn sync_overlays(&mut self, rd: &RenderDevice, pkt: &ScenePacket) {
        let o = &mut self.overlay;
        let key = [
            pkt.doc_id,
            pkt.geom_revision,
            pkt.revision,
            u64::from(o.min_items),
        ];
        let changed = o.key.is_none_or(|[doc, geom, rev, min]| {
            doc != key[0]
                || geom != key[1]
                || min != key[3]
                || (key[1] == 0 && (rev != key[2] || key[2] == 0))
        });
        if changed {
            o.key = Some(key);
            o.rebuild(rd, pkt);
        }
        (o.live, o.calls) = ([false; 3], 0);
        let rows = o.row_boxes.as_deref().unwrap_or_default();
        o.rows_ok = o.row_boxes.is_some() && world_rows(pkt, rows, &mut o.world_rows);
        let bufs = [&self.frame_buf, &self.instance_buf, &self.translation_buf];
        let pages = [self.stroke_chunks.as_slice(), self.marker_chunks.as_slice()];
        o.bind(&rd.device, bufs, pages);
    }
}

/// One row's overlays: its row, local box and items per kind.
pub(crate) type RowBox = (u32, [f32; 3], [f32; 3], [u32; 3]);
/// One row's overlays this frame: world box (`mm`) and items per kind.
pub(crate) type WorldRow = ([f64; 3], [f64; 3], [u32; 3]);
/// Above this many rows with overlays the CPU estimate costs more than it saves.
const MAX_ROW_BOXES: usize = 32_768;

/// Per row, the union of its chunk boxes and its items per kind; `None` when a chunk is never
/// culled or there are too many rows.
fn row_boxes(chunks: &[CullChunk], rows: usize) -> Option<Vec<RowBox>> {
    let (mut at, mut out) = (vec![u32::MAX; rows], Vec::<RowBox>::new());
    for c in chunks {
        if c.pad[2] & ALWAYS != 0 {
            return None;
        }
        let i = at.get_mut(c.row as usize)?;
        if *i == u32::MAX {
            *i = out.len() as u32;
            out.push((c.row, c.lo, c.hi, [0; 3]));
        }
        let b = out.get_mut(*i as usize)?;
        for k in 0..3 {
            (b.1[k], b.2[k]) = (b.1[k].min(c.lo[k]), b.2[k].max(c.hi[k]));
        }
        b.3[(c.pad[2] & 3).min(2) as usize] += c.count;
    }
    (out.len() <= MAX_ROW_BOXES).then_some(out)
}

/// Each row's overlay box in world space (Arvo), `false` when a row or a value is missing.
fn world_rows(pkt: &ScenePacket, boxes: &[RowBox], out: &mut Vec<WorldRow>) -> bool {
    out.clear();
    for (row, lo, hi, items) in boxes {
        let r = *row as usize;
        let (Some(inst), Some(t)) = (pkt.instances.get(r), pkt.world_translations_mm.get(r)) else {
            return false;
        };
        let (mut a, mut b) = (*t, *t);
        for k in 0..3 {
            for j in 0..3 {
                let m = inst.model[4 * j + k];
                let (p, q) = (f64::from(m * lo[j]), f64::from(m * hi[j]));
                (a[k], b[k]) = (a[k] + p.min(q), b[k] + p.max(q));
            }
        }
        out.push((a, b, *items));
    }
    for (lo, hi, _) in out.iter() {
        let is_finite = lo.iter().chain(hi).all(|v| v.is_finite());
        if !is_finite {
            return false;
        }
    }
    true
}

/// Items of kinds `on` whose row box meets the frustum of `vp` (anchored at `anchor`), and
/// whether every row box lies inside it, where frustum culling keeps everything.
pub(crate) fn frustum_work(
    rows: &[WorldRow],
    vp: &[f32; 16],
    anchor: [f64; 3],
    on: [bool; 3],
) -> (u32, bool) {
    let r = |i: usize| -> [f64; 4] { core::array::from_fn(|k| f64::from(vp[4 * k + i])) };
    let (r0, r1, r2, r3) = (r(0), r(1), r(2), r(3));
    let planes: [[f64; 4]; 6] = [
        core::array::from_fn(|k| r3[k] + r0[k]),
        core::array::from_fn(|k| r3[k] - r0[k]),
        core::array::from_fn(|k| r3[k] + r1[k]),
        core::array::from_fn(|k| r3[k] - r1[k]),
        core::array::from_fn(|k| r3[k] - r2[k]),
        r2,
    ];
    let (mut work, mut all_in) = (0_u32, true);
    for (lo, hi, items) in rows {
        let c: [f64; 3] = core::array::from_fn(|k| 0.5 * (lo[k] + hi[k]) - anchor[k]);
        let e: [f64; 3] = core::array::from_fn(|k| 0.5 * (hi[k] - lo[k]));
        let (mut out, mut cut) = (false, false);
        for p in &planes {
            let d = p[0] * c[0] + p[1] * c[1] + p[2] * c[2] + p[3];
            let rad = p[0].abs() * e[0] + p[1].abs() * e[1] + p[2].abs() * e[2];
            out |= d + rad < 0.0;
            cut |= d - rad <= 1.0e-3 * rad;
        }
        all_in &= !cut;
        if !out {
            for (is_on, count) in on.into_iter().zip(items) {
                if is_on {
                    work += count;
                }
            }
        }
    }
    (work, all_in)
}

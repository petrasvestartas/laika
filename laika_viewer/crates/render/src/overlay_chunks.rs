//! Overlay cull chunks: runs of `<= 64` strokes, markers or NURBS curve segments of one row with
//! their local box, grouped into slots (one per kind and `128 MiB` page) whose kept ids get a
//! `256 B`-aligned region of the visible-id buffer (`overlay_cull.wgsl`).

use crate::cull::CullChunk;
use crate::nurbs_pass::MAX_VBO_CHUNK_BYTES;
use crate::packet::ScenePacket;
use bytemuck::{Pod, Zeroable};
use laika_viewer_mesh::{GpuCurveSpan, MarkerDot, StrokeSegment};

/// Items per chunk: one workgroup lane each when compacting.
pub const OVERLAY_CHUNK: usize = 64;
/// Slots the `128`-word argument buffer holds after its first `24` words.
pub const MAX_SLOTS: usize = 13;
pub const KIND_STROKE: u32 = 0;
pub const KIND_MARKER: u32 = 1;
pub const KIND_CURVE: u32 = 2;
const HAS_ARROW: u32 = 4;
const HAS_CLOUD: u32 = 8;
/// Never culled: a row outside the instance table, non-finite positions or a curve span whose
/// control points do not bound it.
pub const ALWAYS: u32 = 16;
/// `256 B` storage offset alignment, in ids.
const ALIGN_IDS: u32 = 64;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Pod, Zeroable)]
pub struct OverlaySlot {
    pub first_chunk: u32,
    pub end_chunk: u32,
    pub items: u32,
    /// First id of this slot in the visible-id buffer.
    pub region: u32,
    /// Vertices per item: `9` for ribbons, `4` for marker quads.
    pub verts: u32,
    pub kind: u32,
    /// Page of the kind's `128 MiB` buffer list.
    pub page: u32,
    pub pad: u32,
}

/// Chunks in slot order (each `pad = [slot, size bits, kind | flags]`) and the id count.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OverlayLayout {
    pub chunks: Vec<CullChunk>,
    pub slots: Vec<OverlaySlot>,
    pub ids: u64,
}

/// One item's row, the points it spans, its pixel size and flags.
type Item = (u32, [[f32; 3]; 2], f32, u32);

impl OverlayLayout {
    fn slot(&mut self, kind: u32, page: usize, items: usize, verts: u32) -> Option<u32> {
        let slot = u32::try_from(self.slots.len()).ok()?;
        let region = u32::try_from(self.ids).ok()?;
        self.slots.push(OverlaySlot {
            first_chunk: u32::try_from(self.chunks.len()).ok()?,
            items: u32::try_from(items).ok()?,
            region,
            verts,
            kind,
            page: u32::try_from(page).ok()?,
            ..OverlaySlot::default()
        });
        self.ids += u64::from(u32::try_from(items).ok()?.next_multiple_of(ALIGN_IDS));
        Some(slot)
    }

    fn close(&mut self) {
        let end = self.chunks.len() as u32;
        if let Some(s) = self.slots.last_mut() {
            s.end_chunk = end;
        }
    }

    /// Runs of consecutive items of one row, at most `OVERLAY_CHUNK` long, never across a row.
    fn runs<T>(&mut self, slot: u32, kind: u32, rows: usize, items: &[T], f: impl Fn(&T) -> Item) {
        let mut at = 0;
        while let Some(head) = items.get(at) {
            let (row, start) = (f(head).0, at);
            let (mut lo, mut hi, mut size, mut flags) = ([f32::MAX; 3], [f32::MIN; 3], 0.0, kind);
            while let Some(it) = items.get(at).filter(|_| at - start < OVERLAY_CHUNK) {
                let (r, pts, s, fl) = f(it);
                if r != row {
                    break;
                }
                for p in pts {
                    for k in 0..3 {
                        (lo[k], hi[k]) = (lo[k].min(p[k]), hi[k].max(p[k]));
                        flags |= u32::from(!p[k].is_finite()) * ALWAYS;
                    }
                }
                (size, flags) = (f32::max(size, s), flags | fl);
                at += 1;
            }
            flags |= u32::from(row as usize >= rows || lo[0] > hi[0]) * ALWAYS;
            self.chunks.push(CullChunk {
                lo,
                row,
                hi,
                first: start as u32,
                count: (at - start) as u32,
                pad: [slot, size.to_bits(), flags],
            });
        }
    }
}

fn stroke(s: &StrokeSegment) -> Item {
    let arrow = (s.head_kind & 1) * HAS_ARROW;
    (s.object_row, [s.p0, s.p1], s.width_px, arrow)
}

fn marker(m: &MarkerDot) -> Item {
    let cloud = u32::from(m.radius_px < 0.0) * HAS_CLOUD;
    (m.object_row, [m.position; 2], m.radius_px.max(0.0), cloud)
}

/// The box of a curve span's control points, which bound it while its weights are positive and
/// its parameters stay inside its non-decreasing knot window (`eval_curve_pt`).
fn curve_box(pkt: &ScenePacket, sp: &GpuCurveSpan) -> Option<[[f32; 3]; 2]> {
    let ord = sp.order.clamp(2, 8) as usize;
    let k0 = sp.knot_offset as usize;
    let win = pkt.nurbs.knots.get(k0..k0 + 2 * ord - 2)?;
    let (a, b) = (win.get(ord - 2)?, win.get(ord - 1)?);
    let inside = [sp.t0, sp.t1].iter().all(|t| a <= t && t <= b);
    if !inside || !win.windows(2).all(|w| w[0] <= w[1]) {
        return None;
    }
    let c0 = sp.cv_offset as usize;
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for cv in pkt.nurbs.cvs.get(c0..c0 + ord)? {
        if cv[3].is_nan() || cv[3] < 1.0e-6 {
            return None;
        }
        for k in 0..3 {
            let p = cv[k] / cv[3];
            (lo[k], hi[k]) = (lo[k].min(p), hi[k].max(p));
        }
    }
    Some([lo, hi])
}

/// Every overlay item of `pkt` in slots, or `None` when they need more than `max_ids` ids or
/// `MAX_SLOTS` slots. Markers are left out when only they overflow.
pub fn build_overlay_layout(pkt: &ScenePacket, max_ids: u64) -> Option<OverlayLayout> {
    let rows = pkt.instances.len();
    let mut l = OverlayLayout::default();
    let per = |bytes: usize| (MAX_VBO_CHUNK_BYTES / bytes).max(1);
    for (page, part) in pkt.strokes.chunks(per(48)).enumerate() {
        let slot = l.slot(KIND_STROKE, page, part.len(), 9)?;
        l.runs(slot, KIND_STROKE, rows, part, stroke);
        l.close();
    }
    let curves = &pkt.nurbs.curves;
    let segs = curves.iter().map(|c| u64::from(c.seg_count)).sum::<u64>();
    if segs > 0 && segs == u64::from(pkt.nurbs.total_curve_segs) {
        let slot = l.slot(KIND_CURVE, 0, segs as usize, 9)?;
        let mut first = 0;
        for sp in curves {
            let (row, size) = (sp.object_row, sp.width_px);
            let flags = KIND_CURVE | ((sp.head_kind & 1) * HAS_ARROW);
            let (bx, always) = curve_box(pkt, sp).map_or(([[0.0; 3]; 2], ALWAYS), |b| (b, 0));
            let bad = u32::from(row as usize >= rows) * ALWAYS;
            let mut at = 0;
            while at < sp.seg_count {
                let count = (sp.seg_count - at).min(OVERLAY_CHUNK as u32);
                l.chunks.push(CullChunk {
                    lo: bx[0],
                    row,
                    hi: bx[1],
                    first: first + at,
                    count,
                    pad: [slot, size.to_bits(), flags | always | bad],
                });
                at += count;
            }
            first += sp.seg_count;
        }
        l.close();
    }
    if l.ids > max_ids || l.slots.len() > MAX_SLOTS {
        return None;
    }
    let base = l.clone();
    for (page, part) in pkt.markers.chunks(per(32)).enumerate() {
        let Some(slot) = l.slot(KIND_MARKER, page, part.len(), 4) else {
            return Some(base);
        };
        l.runs(slot, KIND_MARKER, rows, part, marker);
        l.close();
    }
    let fits = l.ids <= max_ids && l.slots.len() <= MAX_SLOTS;
    Some(if fits { l } else { base })
}

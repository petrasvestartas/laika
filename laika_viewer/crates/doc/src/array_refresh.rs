//! Copy rows in an incremental refresh: their selection, hover, lamp and colour state, the copy
//! rows a plan adds for changed arrays and copies, and the hover fast path.

use crate::array_sync::placed;
use crate::document::{Document, EntityRecord};
use crate::world::WorldRows;
use laika_viewer_mesh::{
    FLAG_EDGE_OVERRIDE, FLAG_FACE_OVERRIDE, FLAG_HIDDEN, FLAG_HOVERED, FLAG_SELECTED,
    split_world_xform,
};
use laika_viewer_model::{CopyRef, EntityId, InstanceArray, LayerId};
use laika_viewer_render::ScenePacket;
use std::collections::HashMap;

/// Selection, hover and layer lamps a copy row shows (`selected`, `copies` sorted).
pub(crate) struct CopyCtx<'a> {
    pub lamps: &'a HashMap<LayerId, bool>,
    pub selected: &'a [EntityId],
    pub hovered: Option<EntityId>,
    pub copies: &'a [CopyRef],
    pub hovered_copy: Option<CopyRef>,
}

const STATE: u32 =
    FLAG_SELECTED | FLAG_HOVERED | FLAG_HIDDEN | FLAG_FACE_OVERRIDE | FLAG_EDGE_OVERRIDE;

pub(crate) fn is_translucent(rec: &EntityRecord) -> bool {
    rec.alpha.is_some_and(|a| {
        let c = a.clamp(0.0, 1.0);
        c > 0.001 && c < 0.999
    })
}

/// State flags, tint and edge colour of copy `c` (the record row's rules, per copy).
pub(crate) fn copy_style(
    rec: &EntityRecord,
    arr: &InstanceArray,
    c: CopyRef,
    shown: bool,
    ctx: &CopyCtx<'_>,
) -> (u32, [f32; 4], [f32; 3]) {
    let k = c.index as usize;
    let mut flags = 0;
    if !shown || arr.is_hidden(k) {
        flags |= FLAG_HIDDEN;
    }
    if ctx.selected.binary_search(&c.entity).is_ok() || ctx.copies.binary_search(&c).is_ok() {
        flags |= FLAG_SELECTED;
    } else if ctx.hovered == Some(c.entity) || ctx.hovered_copy == Some(c) {
        flags |= FLAG_HOVERED;
    }
    let face = arr
        .color(k)
        .map(|c| [c.r, c.g, c.b, c.a])
        .or(rec.face_color);
    let tint = face.map_or([1.0; 4], |rgba| rgba.map(|v| f32::from(v) / 255.0));
    flags |= face.map_or(0, |_| FLAG_FACE_OVERRIDE);
    let edge = rec.edge_color.map_or([0.0; 3], |[r, g, b, _]| {
        flags |= FLAG_EDGE_OVERRIDE;
        [r, g, b].map(|v| f32::from(v) / 255.0)
    });
    (flags, tint, edge)
}

impl Document {
    /// Sorted, distinct selected ids and selected copies.
    pub(crate) fn sorted_selection(&self) -> (Vec<EntityId>, Vec<CopyRef>) {
        let (mut ids, mut copies) = (
            self.selection.selected.clone(),
            self.selection.copies.clone(),
        );
        ids.sort_unstable();
        ids.dedup();
        copies.sort_unstable();
        copies.dedup();
        (ids, copies)
    }

    /// Rewrite copy row `row` from the document; `false` when a translucent copy flipped
    /// visibility or the row is not a copy of a live array.
    pub(crate) fn write_copy_row(
        &self,
        pkt: &mut ScenePacket,
        row: usize,
        world: &WorldRows,
        ctx: &CopyCtx<'_>,
    ) -> bool {
        let Some(c) = pkt.array_rows.copy_at(row as u32) else {
            return false;
        };
        let (Some(r), Some(arr)) = (self.row_of(c.entity), self.arrays.map.get(&c.entity)) else {
            return false;
        };
        let (Some(rec), Some(raw), Some(t)) = (
            self.records.get(r),
            world.world.get(r),
            arr.xform(c.index as usize),
        ) else {
            return false;
        };
        let shown = ctx.lamps.get(&rec.layer).copied().unwrap_or(true)
            && world.visible.get(r).copied().unwrap_or(false)
            && rec.visible;
        let lo = pkt.local_origins_mm.get(row).copied().unwrap_or([0.0; 3]);
        let (model, wt) = split_world_xform(&placed(raw, t, lo));
        let (state, tint, edge) = copy_style(rec, arr, c, shown, ctx);
        let has_translucent = pkt.has_translucent;
        let (Some(inst), Some(dst)) = (
            pkt.instances.get_mut(row),
            pkt.world_translations_mm.get_mut(row),
        ) else {
            return false;
        };
        let flipped = (inst.flags & FLAG_HIDDEN) != (state & FLAG_HIDDEN);
        if has_translucent && is_translucent(rec) && flipped {
            return false;
        }
        (inst.model, *dst, inst.tint_rgba) = (model, wt, tint);
        inst.flags = (inst.flags & !STATE) | state;
        inst.reserved[1..].copy_from_slice(&edge);
        true
    }
}

impl Document {
    /// Add the copy rows of arrays whose record row is in `rows` and of copies whose selection or
    /// hover changed since the packet was refreshed; `false` beyond `cap` rows.
    pub(crate) fn extend_copy_rows(&self, rows: &mut Vec<u32>, cap: usize) -> bool {
        let layout = self.array_rows();
        if layout.is_empty() {
            return true;
        }
        let mut arrays: Vec<EntityId> = Vec::new();
        for &row in rows.iter() {
            if let Some(rec) = self.records.get(row as usize)
                && self.is_instance_array(rec.id)
            {
                arrays.push(rec.id);
            }
        }
        for id in arrays {
            if let Some(s) = layout.span_of(id) {
                rows.extend(s.first_row..s.first_row + s.count);
            }
            if rows.len() > cap {
                return false;
            }
        }
        let (_, copies) = self.sorted_selection();
        let shown = self.arrays.shown.borrow();
        let (shown_copies, shown_hover) = &*shown;
        // Copies in only one of the two sorted lists were selected or deselected.
        let mut changed: Vec<CopyRef> = Vec::new();
        for copy in shown_copies {
            if copies.binary_search(copy).is_err() {
                changed.push(*copy);
            }
        }
        for copy in &copies {
            if shown_copies.binary_search(copy).is_err() {
                changed.push(*copy);
            }
        }
        if *shown_hover != self.selection.hovered_copy {
            // An `Option` extends a list by one item or none.
            changed.extend(*shown_hover);
            changed.extend(self.selection.hovered_copy);
        }
        for copy in changed {
            if let Some(row) = layout.row_of(copy) {
                rows.push(row);
            }
        }
        rows.len() <= cap
    }

    /// Record the copies a refreshed or rebuilt packet shows selected and hovered.
    pub(crate) fn remember_copies(&self, copies: Vec<CopyRef>) {
        *self.arrays.shown.borrow_mut() = (copies, self.selection.hovered_copy);
    }

    /// Refresh `FLAG_SELECTED` and `FLAG_HOVERED` on the rows drawing `copies`; returns those rows.
    pub fn refresh_copy_flags(&self, pkt: &mut ScenePacket, copies: &[CopyRef]) -> Vec<usize> {
        let mut rows = Vec::with_capacity(copies.len());
        for &c in copies {
            let Some(row) = pkt.array_rows.row_of(c).map(|r| r as usize) else {
                continue;
            };
            let Some(inst) = pkt.instances.get_mut(row) else {
                continue;
            };
            inst.flags &= !(FLAG_SELECTED | FLAG_HOVERED);
            let sel = &self.selection;
            if sel.contains_copy(c) {
                inst.flags |= FLAG_SELECTED;
            } else if sel.hovered_copy == Some(c) || sel.hovered == Some(c.entity) {
                inst.flags |= FLAG_HOVERED;
            }
            rows.push(row);
        }
        self.arrays.shown.borrow_mut().1 = self.selection.hovered_copy;
        rows
    }
}

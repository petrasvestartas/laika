//! `refresh_packet_instances`: rewrite only the packet rows the dirty log names (every row after
//! an untracked edit), keep `SolidBlocks` and `solid_min_z_mm` exact, and hand the changed row
//! ranges to `SceneGpu::upload`.

use crate::array_refresh::CopyCtx;
use crate::dirty::{RowChange, Shown, dirty_row_cap};
use crate::document::Document;
use crate::world::WorldRows;
use laika_rs::Xform;
use laika_viewer_mesh::{
    FLAG_EDGE_OVERRIDE, FLAG_FACE_OVERRIDE, FLAG_HIDDEN, FLAG_HOVERED, FLAG_SELECTED,
    split_world_xform,
};
use laika_viewer_model::{CopyRef, EntityId, LayerId};
use laika_viewer_render::ScenePacket;
use laika_viewer_render::dirty_rows::{RANGE_GAP_ROWS, SolidBlocks, row_ranges};
use std::collections::HashMap;

/// Which rows to rewrite: the sorted dirty rows, or all of them.
enum Plan {
    Rows(Vec<u32>, u8),
    All { moved: bool },
}

const MOVED: u8 = RowChange::Placement as u8 | RowChange::Visibility as u8;

/// Per-refresh lookups shared by every rewritten row.
struct RowCtx<'a> {
    world: &'a WorldRows,
    lamps: &'a HashMap<LayerId, bool>,
    selected: &'a [EntityId],
    hovered: Option<EntityId>,
    copies: &'a [CopyRef],
}

impl Document {
    /// Update `pkt.instances`, `pkt.world_translations_mm`, `pkt.solid_min_z_mm` and the solid
    /// bounds: `O(changed rows)` after tracked edits, `O(records)` otherwise. `false` asks the
    /// caller to rebuild the packet (row count changed or a translucent row flipped visibility).
    pub fn refresh_packet_instances(&self, pkt: &mut ScenePacket) -> bool {
        let n = self.packet_row_count();
        if pkt.instances.len() != n
            || pkt.world_translations_mm.len() != n
            || pkt.local_bounds.len() != n
            || pkt.array_rows != *self.array_rows()
        {
            return false;
        }
        let (lamps, shown) = self.shown_state();
        let plan = self.plan_rows(pkt, &shown.0, &shown.2);
        let world = self.world_rows();
        let copies = self.sorted_selection().1;
        let ctx = RowCtx {
            world: &world,
            lamps: &lamps,
            selected: &shown.0,
            hovered: shown.1,
            copies: &copies,
        };
        let moved = match &plan {
            Plan::Rows(rows, kinds) => {
                for &r in rows {
                    if !self.write_row(pkt, r as usize, &ctx) {
                        return false;
                    }
                }
                let mut blocks = std::mem::take(&mut pkt.solid_blocks);
                if !blocks.matches(pkt) {
                    blocks = SolidBlocks::rebuild(pkt);
                }
                blocks.update(pkt, rows);
                pkt.solid_blocks = blocks;
                (pkt.dirty_rows, pkt.dirty_base) = (row_ranges(rows, RANGE_GAP_ROWS), pkt.revision);
                kinds & MOVED != 0
            }
            Plan::All { moved } => {
                for r in 0..n {
                    if !self.write_row(pkt, r, &ctx) {
                        return false;
                    }
                }
                pkt.solid_blocks = SolidBlocks::rebuild(pkt);
                (pkt.dirty_base, pkt.dirty_rows) = (0, Vec::new());
                *moved
            }
        };
        pkt.revision = self.revision;
        if moved || pkt.placement_revision == 0 {
            pkt.placement_revision = self.revision;
        }
        pkt.solid_blocks.revision = pkt.revision;
        pkt.solid_min_z_mm = pkt.solid_blocks.total().map(|(lo, _)| lo[2]);
        let mut dirty = self.row_dirty.borrow_mut();
        dirty.reset(self.revision, self.session.revision, shown);
        self.remember_copies(copies);
        true
    }

    /// Stamp a freshly built packet and start an empty dirty log from it.
    pub(crate) fn finish_rebuild(&self, pkt: &mut ScenePacket) {
        pkt.placement_revision = pkt.revision;
        pkt.solid_blocks = SolidBlocks::rebuild(pkt);
        let (_, shown) = self.shown_state();
        let mut dirty = self.row_dirty.borrow_mut();
        dirty.reset(self.revision, self.session.revision, shown);
        self.remember_copies(self.sorted_selection().1);
    }

    /// Layer lamps, and the selection, hover and lamps the refreshed packet shows.
    fn shown_state(&self) -> (HashMap<LayerId, bool>, Shown) {
        let mut selected = self.selection.selected.clone();
        selected.sort_unstable();
        selected.dedup();
        let lamps = self.layer_visibility_map();
        let mut layers: Vec<(LayerId, bool)> = lamps.iter().map(|(&l, &v)| (l, v)).collect();
        layers.sort_unstable();
        (lamps, (selected, self.selection.hovered, layers))
    }

    fn plan_rows(
        &self,
        pkt: &ScenePacket,
        selected: &[EntityId],
        layers: &[(LayerId, bool)],
    ) -> Plan {
        let n = self.packet_row_count();
        let d = self.row_dirty.borrow();
        if d.all
            || pkt.doc_id != self.doc_id
            || pkt.revision != d.base
            || pkt.geom_revision != self.geom_revision
            || d.session_rev != self.session.revision
        {
            return Plan::All { moved: true };
        }
        let (cap, mut kinds) = (dirty_row_cap(n), d.kinds);
        let mut rows = d.rows.clone();
        let mut ids = sym_diff(&d.selected, selected);
        if d.hovered != self.selection.hovered {
            // An `Option` extends a list by one item or none.
            ids.extend(d.hovered);
            ids.extend(self.selection.hovered);
        }
        for id in ids {
            if let Some(row) = self.row_of(id) {
                rows.push(row as u32);
            }
        }
        let flipped: Vec<LayerId> = sym_diff(&d.layers, layers)
            .into_iter()
            .map(|(l, _)| l)
            .collect();
        let mut fits = self.extend_copy_rows(&mut rows, cap);
        if !flipped.is_empty() {
            kinds |= RowChange::Visibility as u8;
            match self.rows_on_layers(&flipped, cap.saturating_sub(rows.len())) {
                Some(on) => rows.extend(on),
                None => fits = false,
            }
        }
        if d.overflow || !fits || rows.len() > cap {
            return Plan::All {
                moved: kinds & MOVED != 0,
            };
        }
        rows.sort_unstable();
        rows.dedup();
        Plan::Rows(rows, kinds)
    }

    /// Rewrite one row from the document; `false` when a translucent row flipped visibility.
    fn write_row(&self, pkt: &mut ScenePacket, row: usize, ctx: &RowCtx<'_>) -> bool {
        if row >= self.records.len() {
            let copy = CopyCtx {
                lamps: ctx.lamps,
                selected: ctx.selected,
                hovered: ctx.hovered,
                copies: ctx.copies,
                hovered_copy: self.selection.hovered_copy,
            };
            return self.write_copy_row(pkt, row, ctx.world, &copy);
        }
        if self
            .records
            .get(row)
            .is_some_and(|r| self.is_instance_array(r.id))
        {
            return true;
        }
        let (Some(rec), Some(raw_xf), Some(&vis)) = (
            self.records.get(row),
            ctx.world.world.get(row),
            ctx.world.visible.get(row),
        ) else {
            return false;
        };
        let lo_orig = pkt.local_origins_mm.get(row).copied().unwrap_or([0.0; 3]);
        let (model, wt) = if lo_orig == [0.0; 3] {
            split_world_xform(raw_xf)
        } else {
            split_world_xform(&(raw_xf * &Xform::translation(lo_orig[0], lo_orig[1], lo_orig[2])))
        };
        let (Some(inst), Some(t)) = (
            pkt.instances.get_mut(row),
            pkt.world_translations_mm.get_mut(row),
        ) else {
            return false;
        };
        (inst.model, *t) = (model, wt);
        let was_hidden = (inst.flags & FLAG_HIDDEN) != 0;
        let now_hidden =
            !ctx.lamps.get(&rec.layer).copied().unwrap_or(true) || !vis || !rec.visible;
        let is_trans_row = rec.alpha.is_some_and(|a| {
            let c = a.clamp(0.0, 1.0);
            c > 0.001 && c < 0.999
        });
        if pkt.has_translucent && is_trans_row && was_hidden != now_hidden {
            return false;
        }
        let mut flags = inst.flags
            & !(FLAG_SELECTED
                | FLAG_HOVERED
                | FLAG_HIDDEN
                | FLAG_FACE_OVERRIDE
                | FLAG_EDGE_OVERRIDE);
        if now_hidden {
            flags |= FLAG_HIDDEN;
        }
        if ctx.selected.binary_search(&rec.id).is_ok() {
            flags |= FLAG_SELECTED;
        } else if ctx.hovered == Some(rec.id) {
            flags |= FLAG_HOVERED;
        }
        inst.tint_rgba = [1.0; 4];
        if let Some(rgba) = rec.face_color {
            flags |= FLAG_FACE_OVERRIDE;
            inst.tint_rgba = rgba.map(|v| f32::from(v) / 255.0);
        }
        inst.reserved[1..].fill(0.0);
        if let Some([r, g, b, _]) = rec.edge_color {
            flags |= FLAG_EDGE_OVERRIDE;
            for (slot, v) in inst.reserved[1..].iter_mut().zip([r, g, b]) {
                *slot = f32::from(v) / 255.0;
            }
        }
        inst.flags = flags;
        true
    }
}

/// Elements in exactly one of two sorted, distinct slices, in order.
fn sym_diff<T: Ord + Copy>(a: &[T], b: &[T]) -> Vec<T> {
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    loop {
        match (a.get(i), b.get(j)) {
            (Some(x), Some(y)) if x == y => (i, j) = (i + 1, j + 1),
            (Some(&x), Some(y)) if x < *y => {
                out.push(x);
                i += 1;
            }
            (_, Some(&y)) => {
                out.push(y);
                j += 1;
            }
            (Some(&x), None) => {
                out.push(x);
                i += 1;
            }
            (None, None) => return out,
        }
    }
}

//! Dirty rows: edits mark the record rows they change (`touch_rows`, tracked transforms that walk
//! the session subtree below a moved node), so `refresh_packet_instances` rewrites only those.

use crate::document::Document;
use crate::world::{Node, mat_mul, node_world};
use laika_rs::Xform;
use laika_viewer_model::{EntityId, LayerId};
use std::collections::HashMap;
use std::rc::Rc;

/// What a touched row changed. Placement and visibility also move shadows and scene bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowChange {
    Placement = 1,
    Visibility = 2,
    /// Selection, hover or lock state; a refresh diffs these itself.
    Flags = 4,
    Colour = 8,
}

/// Rows above `max(rows / FULL_REFRESH_DIVISOR, MIN_ROWS_CAP)` are refreshed and uploaded whole:
/// a scattered dirty row costs about `8x` a row of the whole pass (`0.52 µs` against `70 ns`).
pub const FULL_REFRESH_DIVISOR: usize = 8;
const MIN_ROWS_CAP: usize = 64;
/// Tree nodes deeper than this resolve to the identity parent in `node_world`.
const MAX_DEPTH: usize = 64;
const MAX_SUBTREE_NODES: usize = 1 << 24;

/// The most dirty rows an incremental refresh accepts for `n` rows.
pub fn dirty_row_cap(n: usize) -> usize {
    (n / FULL_REFRESH_DIVISOR).max(MIN_ROWS_CAP)
}

/// Rows touched since a refresh or rebuild last consumed the log, and the state it diffs.
#[derive(Default)]
pub(crate) struct RowDirty {
    /// `Document::revision` the log starts from; a packet at another revision is refreshed whole.
    pub base: u64,
    /// `Session::revision` after the last tracked edit; any other value means an untracked edit.
    pub session_rev: u64,
    /// An edit no row list describes (structure, undo, unknown record edits).
    pub all: bool,
    /// More rows than `dirty_row_cap`: refresh whole, but `kinds` still says what changed.
    pub overflow: bool,
    pub kinds: u8,
    pub rows: Vec<u32>,
    marked: Vec<bool>,
    /// Sorted selection, hover and effective layer lamps the packet last showed.
    pub selected: Vec<EntityId>,
    pub hovered: Option<EntityId>,
    pub layers: Vec<(LayerId, bool)>,
}

impl RowDirty {
    pub fn mark(&mut self, row: usize, n: usize, change: RowChange) {
        self.kinds |= change as u8;
        if self.all || self.overflow || row >= n {
            return;
        }
        if self.rows.len() >= dirty_row_cap(n) {
            self.overflow = true;
            return;
        }
        if self.marked.len() < n {
            self.marked.resize(n, false);
        }
        if !self.marked[row] {
            self.marked[row] = true;
            self.rows.push(row as u32);
        }
    }

    /// Adopt a `Session` edit made by tracked code: `before` is the revision it started from.
    pub fn follow_session(&mut self, before: u64, after: u64) {
        if self.session_rev != before {
            self.all = true;
        }
        self.session_rev = after;
    }

    /// Start a new log at `base`, the packet now showing `selected`, `hovered` and `layers`.
    pub fn reset(&mut self, base: u64, session_rev: u64, shown: Shown) {
        for &r in &self.rows {
            if let Some(m) = self.marked.get_mut(r as usize) {
                *m = false;
            }
        }
        self.rows.clear();
        (self.base, self.session_rev, self.all, self.overflow) = (base, session_rev, false, false);
        self.kinds = 0;
        (self.selected, self.hovered, self.layers) = shown;
    }
}

/// Sorted selection, hover and sorted effective layer lamps.
pub(crate) type Shown = (Vec<EntityId>, Option<EntityId>, Vec<(LayerId, bool)>);

impl Document {
    /// Mark `rows` as changed by `change` and bump `revision`; the next refresh rewrites only
    /// these rows plus those whose selection, hover or layer lamp it finds changed.
    pub fn touch_rows(&mut self, change: RowChange, rows: impl IntoIterator<Item = usize>) {
        let n = self.packet_row_count();
        let dirty = self.row_dirty.get_mut();
        dirty.kinds |= change as u8;
        for r in rows {
            dirty.mark(r, n, change);
        }
        self.revision = self.revision.wrapping_add(1).max(1);
    }

    /// `touch_rows` for the rows drawing `ids`.
    pub fn touch_entities(&mut self, change: RowChange, ids: &[EntityId]) {
        let rows: Vec<usize> = ids.iter().filter_map(|&id| self.row_of(id)).collect();
        self.touch_rows(change, rows);
    }

    /// Selection, hover, lock or layer lamps changed: bump `revision` without marking rows.
    pub fn touch_flags(&mut self) {
        self.touch_rows(RowChange::Flags, []);
    }

    /// Set a row's LOCAL transform (undo-recorded when `record`), keep `WorldRows` exact and
    /// mark the row with every row below it in the session tree.
    pub(crate) fn put_local_xform(&mut self, row: usize, m: [f64; 16], record: bool) {
        let (key, n) = (self.world_key(), self.packet_row_count());
        let Some(rec) = self.records.get(row) else {
            return;
        };
        let rows = self.world_rows.get_mut();
        let fresh = rows.key == key;
        let mut leaf = fresh && rows.leaf.get(row) == Some(&true);
        if let (true, Some(w), Some(p)) = (leaf, rows.world.get_mut(row), rows.parent.get(row)) {
            w.m = mat_mul(&p.m, &m);
        } else {
            leaf = false;
        }
        let before = self.session.revision;
        write_local(&mut self.session, &rec.guid, m, record);
        let dirty = self.row_dirty.get_mut();
        dirty.follow_session(before, self.session.revision);
        dirty.mark(row, n, RowChange::Placement);
        if leaf {
            rows.key.1 = self.session.revision;
        } else if let Some(node) = self.session.get_node(&rec.guid) {
            self.mark_subtree(&node, fresh);
        }
    }

    /// Set each entity's LOCAL transform to `delta * base`; `record: false` is an undo-free drag preview.
    pub fn place_xforms<'a>(
        &mut self,
        delta: &Xform,
        bases: impl IntoIterator<Item = (EntityId, &'a Xform)>,
        record: bool,
    ) {
        for (id, base) in bases {
            if let Some(row) = self.row_of(id) {
                self.put_local_xform(row, mat_mul(&delta.m, &base.m), record);
            }
        }
        self.touch_rows(RowChange::Placement, []);
    }

    /// Set the LOCAL transform of a session tree node (a group or a row's object) and mark every
    /// row below it; `record: false` is an undo-free drag preview.
    pub fn place_node_xform(&mut self, node: &Node, m: [f64; 16], record: bool) {
        let name = node.borrow().name.clone();
        if let Some(&row) = self.guid_index.get(&name) {
            self.put_local_xform(row, m, record);
        } else {
            let key = self.world_key();
            let fresh = self.world_rows.get_mut().key == key;
            let before = self.session.revision;
            write_local(&mut self.session, &name, m, record);
            self.row_dirty
                .get_mut()
                .follow_session(before, self.session.revision);
            self.mark_subtree(node, fresh);
        }
        self.touch_rows(RowChange::Placement, []);
    }

    /// Mark the rows at and below `node`; when `WorldRows` was exact before the edit, recompute
    /// their world transforms top-down (the same products as `world_rows`) to keep it exact.
    fn mark_subtree(&mut self, node: &Node, exact: bool) {
        let n = self.packet_row_count();
        let up = node.borrow().parent();
        let depth = node.borrow().ancestors().len();
        let mut memo = HashMap::new();
        let top = up.map_or_else(Xform::identity, |p| {
            node_world(&self.session, &p, &mut memo, 0)
        });
        let (rows, dirty) = (self.world_rows.get_mut(), self.row_dirty.get_mut());
        let mut stack = vec![(Rc::clone(node), top.m, depth)];
        let mut budget = MAX_SUBTREE_NODES;
        let mut exact = exact;
        while let Some((nd, parent, d)) = stack.pop() {
            budget = budget.saturating_sub(1);
            if budget == 0 || d >= MAX_DEPTH {
                (dirty.all, exact) = (true, false);
                break;
            }
            let b = nd.borrow();
            let local = self.session.xforms.get(&b.name);
            let world = local.map_or(parent, |l| mat_mul(&parent, &l.m));
            if let Some(&row) = self.guid_index.get(&b.name) {
                dirty.mark(row, n, RowChange::Placement);
                if let (true, Some(w), Some(p)) =
                    (exact, rows.world.get_mut(row), rows.parent.get_mut(row))
                {
                    (w.m, p.m) = (world, parent);
                }
            }
            stack.extend(b.children().into_iter().map(|c| (c, world, d + 1)));
        }
        if exact {
            rows.key = (
                self.geom_revision,
                self.session.revision,
                self.records.len(),
            );
        }
    }
}

fn write_local(session: &mut laika_rs::Session, guid: &str, m: [f64; 16], record: bool) {
    match (record, session.xforms.get_mut(guid)) {
        (false, Some(slot)) => {
            slot.m = m;
            session.revision += 1;
            session.bvh_cache_dirty = true;
        }
        _ => session.set_xform(guid, Xform::from_matrix(m)),
    }
}

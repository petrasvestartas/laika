//! Bounded `64`-step / `256 MiB` incremental `UndoStack` backed by `laika_rs::History`
//! `Transaction`s (`Rc` geometry sharing, zero `pb_dumps()` copy spikes).

use crate::display::GizmoSettings;
use crate::document::{Document, EntityRecord};
use crate::layer::Layer;
use laika_rs::Session;
use laika_rs::history::Transaction;
use laika_viewer_model::{EntityId, InstanceArray, LayerId, Result};
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

/// Maximum undo/redo snapshots retained in memory (`AGENTS.md`: bounded collections).
pub const MAX_UNDO_STEPS: usize = 64;
const MAX_UNDO_BYTES: usize = 256 * 1024 * 1024;

type GraphEdge = (String, String, String);

#[derive(Clone)]
pub(crate) enum UndoPayload {
    Open,
    Tx(Transaction),
    Wholesale(Box<Session>),
}

#[derive(Clone)]
pub(crate) struct UndoEntry {
    pub payload: UndoPayload,
    pub records: Rc<[EntityRecord]>,
    pub layers: Rc<[Layer]>,
    pub graph_edges: Rc<[GraphEdge]>,
    pub active_layer: LayerId,
    pub gizmo: GizmoSettings,
    pub next_entity: u64,
    pub next_layer: u32,
    pub arrays: BTreeMap<EntityId, Rc<InstanceArray>>,
}

impl UndoEntry {
    fn pinned_bytes(&self) -> usize {
        let meta = self.records.len() * 128 + self.layers.len() * 64 + self.graph_edges.len() * 72;
        match &self.payload {
            UndoPayload::Open => meta,
            UndoPayload::Tx(tx) => meta + tx.bytes,
            UndoPayload::Wholesale(_) => meta + 4 * 1024 * 1024,
        }
    }
}

impl Document {
    pub fn snapshot_for_undo(&mut self) {
        self.seal_open_undo();
        if self.undo_stack.len() >= MAX_UNDO_STEPS {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.capture_meta(UndoPayload::Open));
        self.redo_stack.clear();
        self.session.history.redo_stack.clear();
        self.session.history.current = Some(Transaction::new("doc"));
    }

    /// Whether the document has a change that `undo` can take back.
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn cancel_last_undo(&mut self) -> Result<bool> {
        let Some(mut prev) = self.undo_stack.pop() else {
            return Ok(false);
        };
        let payload = std::mem::replace(&mut prev.payload, UndoPayload::Open);
        let xform_only = self.revert_payload(payload, None);
        self.apply_meta(&prev, xform_only);
        Ok(true)
    }

    pub fn undo(&mut self) -> Result<bool> {
        self.seal_open_undo();
        let Some(mut prev) = self.undo_stack.pop() else {
            return Ok(false);
        };
        let payload = std::mem::replace(&mut prev.payload, UndoPayload::Open);
        let mut redo_payload = UndoPayload::Tx(Transaction::new("doc"));
        let xform_only = self.revert_payload(payload, Some(&mut redo_payload));
        let cur = self.capture_meta(redo_payload);
        if self.redo_stack.len() >= MAX_UNDO_STEPS {
            self.redo_stack.remove(0);
        }
        self.redo_stack.push(cur);
        self.apply_meta(&prev, xform_only);
        Ok(true)
    }

    pub fn redo(&mut self) -> Result<bool> {
        self.seal_open_undo();
        let Some(mut next) = self.redo_stack.pop() else {
            return Ok(false);
        };
        let payload = std::mem::replace(&mut next.payload, UndoPayload::Open);
        let mut undo_payload = UndoPayload::Tx(Transaction::new("doc"));
        let xform_only = match payload {
            UndoPayload::Wholesale(mut target) => {
                std::mem::swap(&mut self.session, &mut target);
                self.batch_cache.borrow_mut().clear();
                undo_payload = UndoPayload::Wholesale(target);
                false
            }
            UndoPayload::Tx(tx) if !tx.ops.is_empty() => {
                let xf = tx.ops.iter().all(|o| o.kind() == "xform");
                self.session.history.redo_stack.push(tx);
                let _ = self.session.redo();
                let u_tx = self.session.history.undo_stack.pop().unwrap_or_default();
                undo_payload = UndoPayload::Tx(u_tx);
                xf
            }
            _ => true,
        };
        let cur = self.capture_meta(undo_payload);
        if self.undo_stack.len() >= MAX_UNDO_STEPS {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(cur);
        self.apply_meta(&next, xform_only);
        Ok(true)
    }

    pub(crate) fn park_wholesale_session(&mut self) {
        if let Some(last) = self.undo_stack.last_mut()
            && matches!(last.payload, UndoPayload::Open)
        {
            let _ = self.session.abort();
            let old = std::mem::take(&mut self.session);
            last.payload = UndoPayload::Wholesale(Box::new(old));
        } else {
            self.seal_open_undo();
        }
    }

    fn seal_open_undo(&mut self) {
        let tx = self.session.history.current.take().unwrap_or_default();
        if let Some(last) = self.undo_stack.last_mut()
            && matches!(last.payload, UndoPayload::Open)
        {
            last.payload = UndoPayload::Tx(tx);
        }
        while self.undo_stack.len() > 1
            && self
                .undo_stack
                .iter()
                .map(UndoEntry::pinned_bytes)
                .sum::<usize>()
                > MAX_UNDO_BYTES
        {
            self.undo_stack.remove(0);
        }
    }

    fn revert_payload(&mut self, payload: UndoPayload, out_redo: Option<&mut UndoPayload>) -> bool {
        match payload {
            UndoPayload::Open => {
                let xf = match &self.session.history.current {
                    Some(tx) => tx.ops.iter().all(|op| op.kind() == "xform"),
                    None => true,
                };
                let _ = self.session.abort();
                xf
            }
            UndoPayload::Wholesale(mut old) => {
                let _ = self.session.abort();
                std::mem::swap(&mut self.session, &mut old);
                self.batch_cache.borrow_mut().clear();
                if let Some(slot) = out_redo {
                    *slot = UndoPayload::Wholesale(old);
                }
                false
            }
            UndoPayload::Tx(tx) => {
                if tx.ops.is_empty() {
                    return true;
                }
                let xf = tx.ops.iter().all(|o| o.kind() == "xform");
                self.session.history.undo_stack.push(tx);
                let _ = self.session.undo();
                let undone = self.session.history.redo_stack.pop().unwrap_or_default();
                if let Some(slot) = out_redo {
                    *slot = UndoPayload::Tx(undone);
                }
                xf
            }
        }
    }

    fn capture_meta(&self, payload: UndoPayload) -> UndoEntry {
        let graph_edges: Rc<[GraphEdge]> = if self.session.graph.number_of_edges() == 0 {
            Rc::from([])
        } else {
            let graph = &self.session.graph;
            let mut edges: Vec<GraphEdge> = Vec::new();
            for (u, w) in graph.get_edges() {
                let mut attribute = String::new();
                if let Some(neighbours) = graph.edges.get(&u)
                    && let Some(edge) = neighbours.get(&w)
                {
                    attribute = edge.attribute.clone();
                }
                edges.push((u, w, attribute));
            }
            Rc::from(edges)
        };
        UndoEntry {
            payload,
            records: Rc::from(self.records.as_slice()),
            layers: Rc::from(self.layers.as_slice()),
            graph_edges,
            active_layer: self.active_layer,
            gizmo: self.gizmo,
            next_entity: self.next_entity,
            next_layer: self.next_layer,
            arrays: self.arrays_snapshot(),
        }
    }

    fn apply_meta(&mut self, entry: &UndoEntry, xform_only: bool) {
        let arrays_resized = self.restore_arrays(&entry.arrays);
        let same_meta = xform_only
            && !arrays_resized
            && self.records.as_slice() == &*entry.records
            && self.layers.as_slice() == &*entry.layers;
        self.records = entry.records.to_vec();
        self.layers = entry.layers.to_vec();
        (self.active_layer, self.gizmo) = (entry.active_layer, entry.gizmo);
        (self.next_entity, self.next_layer) = (entry.next_entity, entry.next_layer);
        if !(self.session.graph.number_of_edges() == 0 && entry.graph_edges.is_empty()) {
            let want: HashSet<(&str, &str)> = entry
                .graph_edges
                .iter()
                .flat_map(|(u, v, _)| [(u.as_str(), v.as_str()), (v.as_str(), u.as_str())])
                .collect();
            for (u, v) in self.session.graph.get_edges() {
                if !want.contains(&(u.as_str(), v.as_str())) {
                    self.session.graph.remove_edge((&u, &v));
                }
            }
            for (u, v, attr) in &*entry.graph_edges {
                if !self.session.graph.has_edge((u, v)) {
                    self.session.graph.add_edge(u, v, attr);
                }
            }
        }
        self.rebuild_record_index();
        let id_map = &self.id_index;
        self.selection.selected.retain(|id| id_map.contains_key(id));
        let arrays = &self.arrays.map;
        (self.selection.copies).retain(|c| {
            arrays
                .get(&c.entity)
                .is_some_and(|a| c.index < a.len() as u32)
        });
        self.sync_clipping_planes();
        if same_meta && self.display.section_plane.is_none() {
            self.bump_instance_revision();
        } else {
            self.bump_revision();
        }
    }
}

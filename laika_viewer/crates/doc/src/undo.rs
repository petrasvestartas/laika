//! Bounded `64`-step lossless `UndoStack` (`pb_dumps` / `pb_loads`) and `Session`
//! re-indexing (`load_session`) for `Document`.

use crate::document::{Document, EntityRecord};
use crate::layer::Layer;
use crate::sync::geometry_kind_label;
use laika_rs::Session;
use laika_viewer_model::{EntityId, Error, LayerId, Result};

/// Maximum undo/redo snapshots retained in memory (`AGENTS.md`: bounded collections).
pub const MAX_UNDO_STEPS: usize = 64;

#[derive(Clone)]
pub(crate) struct UndoEntry {
    pub pb_bytes: Vec<u8>,
    pub records: Vec<EntityRecord>,
    pub layers: Vec<Layer>,
    pub active_layer: LayerId,
    pub next_entity: u64,
    pub next_layer: u32,
}

impl Document {
    /// Capture an undo checkpoint prior to mutating document geometry or layers.
    pub fn snapshot_for_undo(&mut self) {
        let entry = self.capture_entry();
        if self.undo_stack.len() >= MAX_UNDO_STEPS {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(entry);
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> Result<bool> {
        let Some(prev) = self.undo_stack.pop() else {
            return Ok(false);
        };
        let current = self.capture_entry();
        if self.redo_stack.len() >= MAX_UNDO_STEPS {
            self.redo_stack.remove(0);
        }
        self.redo_stack.push(current);
        self.restore_entry(prev)?;
        Ok(true)
    }

    pub fn redo(&mut self) -> Result<bool> {
        let Some(next) = self.redo_stack.pop() else {
            return Ok(false);
        };
        let current = self.capture_entry();
        if self.undo_stack.len() >= MAX_UNDO_STEPS {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(current);
        self.restore_entry(next)?;
        Ok(true)
    }

    fn capture_entry(&mut self) -> UndoEntry {
        UndoEntry {
            pb_bytes: self.session.pb_dumps(),
            records: self.records.clone(),
            layers: self.layers.clone(),
            active_layer: self.active_layer,
            next_entity: self.next_entity,
            next_layer: self.next_layer,
        }
    }

    fn restore_entry(&mut self, entry: UndoEntry) -> Result<()> {
        self.session = Session::pb_loads(&entry.pb_bytes)
            .map_err(|e| Error::io(format!("undo snapshot decode failed: {e}")))?;
        self.records = entry.records;
        self.layers = entry.layers;
        self.active_layer = entry.active_layer;
        self.next_entity = entry.next_entity;
        self.next_layer = entry.next_layer;
        self.selection
            .selected
            .retain(|id| self.records.iter().any(|r| r.id == *id));
        self.bump_revision();
        Ok(())
    }

    /// Replace `self.session` from an imported `laika_rs::Session` and index all live objects.
    pub fn load_session(&mut self, session: Session, layer: LayerId) {
        self.session = session;
        self.records.clear();
        self.selection.clear();
        self.next_entity = 1;
        for guid in self.session.order() {
            if let Some(geo) = self.session.get_object(&guid) {
                let id = EntityId(self.next_entity);
                self.next_entity += 1;
                let kind = geometry_kind_label(geo).to_owned();
                let raw_name = geo.name();
                let name = if raw_name.is_empty() || raw_name.starts_with("my_") {
                    format!("{kind}_{}", id.0)
                } else {
                    raw_name.to_owned()
                };
                self.records.push(EntityRecord {
                    id,
                    guid,
                    name,
                    kind,
                    layer,
                    visible: geo.is_visible(),
                });
            }
        }
        self.bump_revision();
    }

    /// Graft `part` into `self.session` on `layer` without clearing existing objects.
    pub fn append_session(&mut self, part: Session, layer: LayerId) -> Result<Vec<EntityId>> {
        let existing: std::collections::BTreeSet<String> =
            self.records.iter().map(|r| r.guid.clone()).collect();
        self.session
            .graft(&part, None)
            .map_err(|e| Error::io(format!("session graft failed: {e}")))?;
        let mut created = Vec::new();
        for guid in self.session.order() {
            if existing.contains(&guid) {
                continue;
            }
            if let Some(geo) = self.session.get_object(&guid) {
                let id = EntityId(self.next_entity);
                self.next_entity += 1;
                let kind = geometry_kind_label(geo).to_owned();
                let raw_name = geo.name();
                let name = if raw_name.is_empty() || raw_name.starts_with("my_") {
                    format!("{kind}_{}", id.0)
                } else {
                    raw_name.to_owned()
                };
                self.records.push(EntityRecord {
                    id,
                    guid,
                    name,
                    kind,
                    layer,
                    visible: geo.is_visible(),
                });
                created.push(id);
            }
        }
        if !created.is_empty() {
            self.bump_revision();
        }
        Ok(created)
    }

    /// Replace geometry, layers, and view settings from `loaded` while preserving undo history.
    pub fn adopt_loaded(&mut self, loaded: Document) {
        self.session = loaded.session;
        self.records = loaded.records;
        self.layers = loaded.layers;
        self.active_layer = loaded.active_layer;
        self.selection.clear();
        self.camera = loaded.camera;
        self.cplane = loaded.cplane;
        self.snap = loaded.snap;
        self.display = loaded.display;
        self.next_entity = self
            .records
            .iter()
            .map(|r| r.id.0)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        self.next_layer = self
            .layers
            .iter()
            .map(|l| l.id.0)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        self.bump_revision();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_rs::BRep;

    #[test]
    fn undo_and_redo_restore_exact_document_records_and_geometry() {
        let mut doc = Document::new();
        doc.snapshot_for_undo();
        let id = doc
            .add_brep(BRep::create_box(100.0, 200.0, 300.0), "column")
            .unwrap();
        assert_eq!(doc.records.len(), 1);
        assert!(doc.undo().unwrap());
        assert!(doc.records.is_empty());
        assert!(doc.redo().unwrap());
        assert_eq!(doc.records.len(), 1);
        assert_eq!(doc.records[0].id, id);
    }
}

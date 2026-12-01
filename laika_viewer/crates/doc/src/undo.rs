//! Bounded `64`-step lossless `UndoStack` (`pb_dumps` / `pb_loads`) and `Session`
//! re-indexing (`load_session`) for `Document`.

use crate::bounds::geometry_kind_label;
use crate::display::GizmoSettings;
use crate::document::{Document, EntityRecord};
use crate::layer::Layer;
use laika_rs::Session;
use laika_viewer_model::{EntityId, Error, LayerId, Result, Rgba8};
use std::collections::HashMap;

/// Maximum undo/redo snapshots retained in memory (`AGENTS.md`: bounded collections).
pub const MAX_UNDO_STEPS: usize = 64;

#[derive(Clone)]
pub(crate) struct UndoEntry {
    pub pb_bytes: Vec<u8>,
    pub records: Vec<EntityRecord>,
    pub layers: Vec<Layer>,
    pub active_layer: LayerId,
    pub gizmo: GizmoSettings,
    pub next_entity: u64,
    pub next_layer: u32,
}

impl Document {
    pub fn snapshot_for_undo(&mut self) {
        let entry = self.capture_entry();
        if self.undo_stack.len() >= MAX_UNDO_STEPS {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(entry);
        self.redo_stack.clear();
    }

    pub fn cancel_last_undo(&mut self) -> Result<bool> {
        let Some(prev) = self.undo_stack.pop() else {
            return Ok(false);
        };
        self.restore_entry(prev)?;
        Ok(true)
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
            gizmo: self.gizmo,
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
        self.gizmo = entry.gizmo;
        self.next_entity = entry.next_entity;
        self.next_layer = entry.next_layer;
        self.selection
            .selected
            .retain(|id| self.records.iter().any(|r| r.id == *id));
        self.sync_clipping_planes();
        self.bump_revision();
        Ok(())
    }

    /// Replace `self.session` from an imported `laika_rs::Session` and index all live objects. Every group of the session's
    /// tree becomes a layer under `layer`, nested as the groups are and named by its path (`tiling/layer_1_ribs`), so a
    /// group switches on and off in the Layers panel; an object goes on the layer of the group it sits in.
    pub fn load_session(&mut self, session: Session, layer: LayerId) {
        self.session = session;
        self.records.clear();
        self.selection.clear();
        self.next_entity = 1;
        let colour = self
            .layer(layer)
            .map(|l| l.color)
            .unwrap_or(Rgba8::rgb(212, 212, 208));
        let mut group_layers: HashMap<String, LayerId> = HashMap::new();
        for guid in self.session.order() {
            // the group path of the object, from the root's child down to its parent
            let mut path: Vec<String> = Vec::new();
            if let Some(node) = self.session.get_node(&guid) {
                let ancestors = node.borrow().ancestors();
                for group in ancestors.iter().rev().skip(1) {
                    path.push(group.borrow().name.clone());
                }
            }
            let mut object_layer = layer;
            for depth in 1..=path.len() {
                let key = path[..depth].join("/");
                // a layer of that path already there (a reload of the scene) is kept, with its visibility
                let parent = object_layer;
                object_layer = match group_layers.get(&key) {
                    Some(id) => *id,
                    None => {
                        let existing = self
                            .layers
                            .iter()
                            .find(|l| l.name == key && l.parent == Some(parent))
                            .map(|l| l.id);
                        let id = existing.unwrap_or_else(|| {
                            self.create_layer(key.clone(), colour, Some(parent))
                        });
                        group_layers.insert(key, id);
                        id
                    }
                };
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
                    layer: object_layer,
                    visible: geo.is_visible(),
                    locked: false,
                    face_color: None,
                    edge_color: None,
                    alpha: None,
                    text: None,
                    text_size_pt: None,
                });
            }
        }
        self.sync_clipping_planes();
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

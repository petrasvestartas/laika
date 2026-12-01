//! Bounded `64`-step lossless `UndoStack` (`pb_dumps` / `pb_loads`) and `Session`
//! re-indexing (`load_session`) for `Document`.

use crate::display::GizmoSettings;
use crate::document::{Document, EntityRecord};
use crate::layer::Layer;
use crate::bounds::geometry_kind_label;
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
    pub gizmo: GizmoSettings,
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

    /// Discard and restore the latest uncommitted drag snapshot (`Esc` cancel) without touching `redo_stack`.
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
        self.bump_revision();
        Ok(())
    }

    /// Replace `self.session` from an imported `laika_rs::Session` and index all live objects
    /// together with any hierarchical `TreeNode` groups inside `session.tree`.
    pub fn load_session(&mut self, session: Session, layer: LayerId) {
        self.session = session;
        self.records.clear();
        self.selection.clear();
        self.next_entity = 1;

        let mut guid_layers = std::collections::BTreeMap::new();
        if layer == LayerId::DEFAULT {
            self.layers = vec![Layer::default_root(&self.theme)];
            self.next_layer = 1;
            self.active_layer = LayerId::DEFAULT;
            if let Some(root) = self.session.tree.root() {
                let top_children = root.borrow().children();
                for child in top_children {
                    self.import_tree_group(&child, None, LayerId::DEFAULT, 0, &mut guid_layers);
                }
            }
        }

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
                let assigned = guid_layers.get(&guid).copied().unwrap_or(layer);
                self.records.push(EntityRecord {
                    id,
                    guid,
                    name,
                    kind,
                    layer: assigned,
                    visible: geo.is_visible(),
                    locked: false,
                });
            }
        }
        self.bump_revision();
    }

    fn import_tree_group(
        &mut self,
        node: &std::rc::Rc<std::cell::RefCell<laika_rs::TreeNode>>,
        parent_layer: Option<LayerId>,
        enclosing: LayerId,
        depth: usize,
        guid_layers: &mut std::collections::BTreeMap<String, LayerId>,
    ) {
        if depth > 16 || self.layers.len() >= 128 {
            return;
        }
        let (name, node_color, children) = {
            let b = node.borrow();
            (b.name.clone(), b.color.clone(), b.children())
        };
        if self.session.get_object(&name).is_some() {
            guid_layers.insert(name, enclosing);
            for child in children {
                self.import_tree_group(&child, parent_layer, enclosing, depth + 1, guid_layers);
            }
            return;
        }
        if name.trim().is_empty() {
            return;
        }
        let tint = node_color.map_or(self.theme.surface_clay, |c| {
            laika_viewer_model::Rgba8::rgb(
                (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
                (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
                (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
            )
        });
        let lid = self.create_layer(name, tint, parent_layer);
        for child in children {
            self.import_tree_group(&child, Some(lid), lid, depth + 1, guid_layers);
        }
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

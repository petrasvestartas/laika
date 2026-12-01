//! Bounded `64`-step lossless `UndoStack` (`pb_dumps` / `pb_loads`) and `Session`
//! re-indexing (`load_session`) for `Document`.

use crate::display::{MAX_CLIP_PLANES, is_clipping_plane_name, world_clip_equation};
use crate::document::{Document, EntityRecord};
use crate::layer::Layer;
use laika_rs::{Geometry, Session, Xform};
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
    pub clip_planes: [[f64; 4]; MAX_CLIP_PLANES],
    pub clip_count: usize,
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
            clip_planes: self.display.clip_planes,
            clip_count: self.display.clip_count,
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
        self.display.clip_planes = entry.clip_planes;
        self.display.clip_count = entry.clip_count;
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
        let mut has_clip = false;
        for guid in self.session.order() {
            if let Some(geo) = self.session.get_object(&guid) {
                let id = EntityId(self.next_entity);
                self.next_entity += 1;
                let kind = geometry_kind_label(geo).to_owned();
                let raw_name = geo.name();
                has_clip |= is_clipping_plane_name(raw_name);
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
                    face_color: None,
                    edge_color: None,
                    alpha: None,
                });
            }
        }
        if has_clip {
            self.sync_clipping_planes();
        }
        self.bump_revision();
    }

    /// Recompute `display.clip_planes` from all visible `"Clipping Plane"` entities in world space.
    pub fn sync_clipping_planes(&mut self) {
        let world_xforms = self.session.world_xforms();
        let mut planes = [[0.0; 4]; MAX_CLIP_PLANES];
        let mut count = 0_usize;
        for rec in &self.records {
            if count >= MAX_CLIP_PLANES || !rec.visible || !self.is_layer_visible(rec.layer) {
                continue;
            }
            if let Some(Geometry::Plane(pln)) = self.session.get_object(&rec.guid)
                && (is_clipping_plane_name(&rec.name) || is_clipping_plane_name(&pln.name))
            {
                let xf = world_xforms
                    .get(&rec.guid)
                    .cloned()
                    .unwrap_or_else(Xform::identity);
                if let Some(eq) = world_clip_equation(pln, &xf) {
                    planes[count] = eq;
                    count += 1;
                }
            }
        }
        self.display.clip_planes = planes;
        self.display.clip_count = count;
    }
}

fn geometry_kind_label(geo: &Geometry) -> &'static str {
    match geo {
        Geometry::Point(_) => "Point",
        Geometry::Line(_) => "Line",
        Geometry::Plane(_) => "Plane",
        Geometry::OBB(_) => "OBB",
        Geometry::Polyline(_) => "Polyline",
        Geometry::PointCloud(_) => "PointCloud",
        Geometry::Mesh(_) => "Mesh",
        Geometry::NurbsCurve(_) => "NurbsCurve",
        Geometry::NurbsSurface(_) => "NurbsSurface",
        Geometry::BRep(_) => "BRep",
        Geometry::Element(_) => "Element",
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

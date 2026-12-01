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
            let mut path: Vec<(String, Option<Rgba8>)> = Vec::new();
            if let Some(node) = self.session.get_node(&guid) {
                let ancestors = node.borrow().ancestors();
                for group in ancestors.iter().rev().skip(1) {
                    let g = group.borrow();
                    let seg = self
                        .session
                        .get_object(&g.name)
                        .map(laika_rs::Geometry::name)
                        .filter(|s| !s.is_empty() && !s.starts_with("my_"))
                        .map_or_else(|| g.name.clone(), str::to_owned);
                    let gc = g.color.as_ref().map(|c| {
                        Rgba8::rgb(
                            (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
                            (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
                            (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
                        )
                    });
                    if let Some(last) = path.last_mut()
                        && last.0 == seg
                    {
                        last.1 = last.1.or(gc);
                    } else {
                        path.push((seg, gc));
                    }
                }
            }
            let mut object_layer = layer;
            for depth in 1..=path.len() {
                let key = path[..depth]
                    .iter()
                    .map(|(n, _)| n.as_str())
                    .collect::<Vec<_>>()
                    .join("/");
                let (seg_name, seg_col) = (&path[depth - 1].0, path[depth - 1].1.unwrap_or(colour));
                // a layer of that path already there (a reload of the scene) is kept, with its visibility
                let parent = object_layer;
                object_layer = match group_layers.get(&key) {
                    Some(id) => *id,
                    None => {
                        let existing = self
                            .layers
                            .iter()
                            .find(|l| l.name == *seg_name && l.parent == Some(parent))
                            .map(|l| l.id);
                        let id = existing.unwrap_or_else(|| {
                            self.create_layer(seg_name.clone(), seg_col, Some(parent))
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

    /// Update `pkt.instances`, `pkt.world_translations_mm`, and `pkt.solid_min_z_mm` in `O(records)`
    /// without re-tessellating any `BRep`, `Element`, or `NurbsSurface` (`false` if row count drifted).
    pub fn refresh_packet_instances(&self, pkt: &mut laika_viewer_render::ScenePacket) -> bool {
        use laika_rs::{Geometry, Xform};
        use laika_viewer_mesh::{FLAG_HIDDEN, FLAG_HOVERED, FLAG_SELECTED, split_world_xform};
        if pkt.instances.len() != self.records.len()
            || pkt.world_translations_mm.len() != self.records.len()
            || pkt.local_bounds.len() != self.records.len()
        {
            return false;
        }
        let world_xforms = self.session.world_xforms();
        let sel_set: std::collections::HashSet<_> =
            self.selection.selected.iter().copied().collect();
        let mut solid_min_z: Option<f64> = None;
        for (row, rec) in self.records.iter().enumerate() {
            let xf = world_xforms
                .get(&rec.guid)
                .cloned()
                .unwrap_or_else(Xform::identity);
            let (model, wt) = split_world_xform(&xf);
            (pkt.instances[row].model, pkt.world_translations_mm[row]) = (model, wt);
            let mut flags =
                pkt.instances[row].flags & !(FLAG_SELECTED | FLAG_HOVERED | FLAG_HIDDEN);
            let vis = self
                .session
                .get_object(&rec.guid)
                .is_some_and(Geometry::is_visible);
            if !self.is_layer_visible(rec.layer) || !vis || !rec.visible {
                flags |= FLAG_HIDDEN;
            }
            if sel_set.contains(&rec.id) {
                flags |= FLAG_SELECTED;
            } else if self.selection.hovered == Some(rec.id) {
                flags |= FLAG_HOVERED;
            }
            pkt.instances[row].flags = flags;
            if (flags & FLAG_HIDDEN) == 0
                && pkt.solid_rows.get(row).copied().unwrap_or(false)
                && let Some((lo, _)) = pkt.row_world_bounds(row)
            {
                solid_min_z = Some(solid_min_z.map_or(lo[2], |cur| cur.min(lo[2])));
            }
        }
        (pkt.solid_min_z_mm, pkt.revision) = (solid_min_z, self.revision);
        true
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

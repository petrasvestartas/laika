//! `Document`: authoritative CAD state wrapping `laika_rs::Session`, `Layer`s,
//! `SelectionState`, `OrbitCamera`, `CPlane`, `DisplaySettings`, and a bounded `64`-step
//! lossless `UndoStack`.

use crate::display::DisplaySettings;
use crate::layer::Layer;
use crate::selection::SelectionState;
use laika_rs::{
    AABB, BRep, Element, Geometry, Line, Mesh, NurbsCurve, NurbsSurface, Plane, Point, PointCloud,
    Polyline, Session, Xform,
};
use laika_viewer_geometry::{CPlane, OrbitCamera, SnapCandidate, SnapConfig, SnapKind};
use laika_viewer_mesh::{
    ExtractLimits, FLAG_HIDDEN, FLAG_HOVERED, FLAG_SELECTED, InstanceRow, extract_geometry,
    split_world_xform,
};
use laika_viewer_model::{EntityId, Error, LayerId, Result, Rgba8, ThemeTokens};
use laika_viewer_render::ScenePacket;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Maximum undo/redo snapshots retained in memory (`AGENTS.md`: bounded collections).
pub const MAX_UNDO_STEPS: usize = 64;

/// Metadata associating a monotonic `EntityId` with its `laika_rs::Session` GUID and `LayerId`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntityRecord {
    pub id: EntityId,
    pub guid: String,
    pub name: String,
    pub kind: String,
    pub layer: LayerId,
}

#[derive(Clone)]
struct UndoEntry {
    pb_bytes: Vec<u8>,
    records: Vec<EntityRecord>,
    layers: Vec<Layer>,
    active_layer: LayerId,
    next_entity: u64,
    next_layer: u32,
}

/// Complete CAD document shared across desktop UI, web WASM, CLI, and MCP.
pub struct Document {
    pub session: Session,
    pub records: Vec<EntityRecord>,
    pub layers: Vec<Layer>,
    pub active_layer: LayerId,
    pub selection: SelectionState,
    pub camera: OrbitCamera,
    pub cplane: CPlane,
    pub snap: SnapConfig,
    pub display: DisplaySettings,
    pub theme: ThemeTokens,
    pub revision: u64,
    next_entity: u64,
    next_layer: u32,
    undo_stack: Vec<UndoEntry>,
    redo_stack: Vec<UndoEntry>,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    pub fn new() -> Self {
        let theme = ThemeTokens::wood_light();
        let root_layer = Layer::default_root(&theme);
        Self {
            session: Session::new("laika_document"),
            records: Vec::new(),
            layers: vec![root_layer],
            active_layer: LayerId::DEFAULT,
            selection: SelectionState::default(),
            camera: OrbitCamera::default(),
            cplane: CPlane::world_xy(),
            snap: SnapConfig::default(),
            display: DisplaySettings::default(),
            theme,
            revision: 1,
            next_entity: 1,
            next_layer: 1,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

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

    pub fn bump_revision(&mut self) {
        self.revision = self.revision.wrapping_add(1).max(1);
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
                });
            }
        }
        self.bump_revision();
    }

    pub fn create_layer(
        &mut self,
        name: impl Into<String>,
        color: Rgba8,
        parent: Option<LayerId>,
    ) -> LayerId {
        let id = LayerId(self.next_layer);
        self.next_layer += 1;
        self.layers.push(Layer {
            id,
            name: name.into(),
            parent,
            visible: true,
            locked: false,
            color,
        });
        self.bump_revision();
        id
    }

    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        self.layers.iter().find(|l| l.id == id)
    }

    pub fn layer_mut(&mut self, id: LayerId) -> Option<&mut Layer> {
        self.layers.iter_mut().find(|l| l.id == id)
    }

    pub fn record(&self, id: EntityId) -> Option<&EntityRecord> {
        self.records.iter().find(|r| r.id == id)
    }

    pub fn add_point(&mut self, mut pt: Point, name: &str) -> EntityId {
        pt.name = name.to_owned();
        let guid = pt.guid().to_owned();
        self.session.add_point(pt, None);
        self.register_object(guid, name, "Point")
    }

    pub fn add_line(&mut self, mut line: Line, name: &str) -> EntityId {
        line.name = name.to_owned();
        let guid = line.guid().to_owned();
        self.session.add_line(line, None);
        self.register_object(guid, name, "Line")
    }

    pub fn add_polyline(&mut self, mut poly: Polyline, name: &str) -> Result<EntityId> {
        poly.name = name.to_owned();
        let guid = poly.guid().to_owned();
        self.session
            .add_polyline(poly, None)
            .ok_or_else(|| Error::invalid("polyline requires at least 2 points"))?;
        Ok(self.register_object(guid, name, "Polyline"))
    }

    pub fn add_nurbs_curve(&mut self, mut curve: NurbsCurve, name: &str) -> Result<EntityId> {
        curve.name = name.to_owned();
        let guid = curve.guid().to_owned();
        self.session
            .add_nurbscurve(curve, None)
            .ok_or_else(|| Error::invalid("NURBS curve requires at least 2 control points"))?;
        Ok(self.register_object(guid, name, "NurbsCurve"))
    }

    pub fn add_nurbs_surface(&mut self, mut srf: NurbsSurface, name: &str) -> Result<EntityId> {
        srf.name = name.to_owned();
        let guid = srf.guid().to_owned();
        self.session
            .add_nurbssurface(srf, None)
            .ok_or_else(|| Error::invalid("NURBS surface has no control vertices"))?;
        Ok(self.register_object(guid, name, "NurbsSurface"))
    }

    pub fn add_mesh(&mut self, mut mesh: Mesh, name: &str) -> Result<EntityId> {
        mesh.name = name.to_owned();
        let guid = mesh.guid().to_owned();
        self.session
            .add_mesh(mesh, None)
            .ok_or_else(|| Error::invalid("mesh must contain at least one face"))?;
        Ok(self.register_object(guid, name, "Mesh"))
    }

    pub fn add_brep(&mut self, mut brep: BRep, name: &str) -> Result<EntityId> {
        brep.name = name.to_owned();
        let guid = brep.guid().to_owned();
        self.session
            .add_brep(brep, None)
            .ok_or_else(|| Error::invalid("BRep solid is empty"))?;
        Ok(self.register_object(guid, name, "BRep"))
    }

    pub fn add_element(&mut self, mut elem: Element, name: &str) -> EntityId {
        elem.name = name.to_owned();
        let guid = elem.guid().to_owned();
        self.session.add_element(elem, None);
        self.register_object(guid, name, "Element")
    }

    pub fn add_point_cloud(&mut self, mut cloud: PointCloud, name: &str) -> Result<EntityId> {
        cloud.name = name.to_owned();
        let guid = cloud.guid().to_owned();
        self.session
            .add_pointcloud(cloud, None)
            .ok_or_else(|| Error::invalid("point cloud is empty"))?;
        Ok(self.register_object(guid, name, "PointCloud"))
    }

    pub fn add_plane(&mut self, mut plane: Plane, name: &str) -> EntityId {
        plane.name = name.to_owned();
        let guid = plane.guid().to_owned();
        self.session.add_plane(plane, None);
        self.register_object(guid, name, "Plane")
    }

    fn register_object(&mut self, guid: String, name: &str, kind: &str) -> EntityId {
        let id = EntityId(self.next_entity);
        self.next_entity += 1;
        let label = if name.is_empty() {
            format!("{kind}_{}", id.0)
        } else {
            name.to_owned()
        };
        self.records.push(EntityRecord {
            id,
            guid,
            name: label,
            kind: kind.to_owned(),
            layer: self.active_layer,
        });
        self.bump_revision();
        id
    }

    /// Pre-multiply `delta` onto each unlocked entity's world transform (`X_new = delta * X_old`).
    pub fn transform_entities(&mut self, ids: &[EntityId], delta: &Xform) -> usize {
        let mut moved = 0;
        for &id in ids {
            let Some(rec) = self.records.iter().find(|r| r.id == id).cloned() else {
                continue;
            };
            if self.is_layer_locked(rec.layer) {
                continue;
            }
            let current = self.session.xform(&rec.guid);
            self.session.set_xform(&rec.guid, delta * &current);
            moved += 1;
        }
        if moved > 0 {
            self.bump_revision();
        }
        moved
    }

    pub fn delete_entities(&mut self, ids: &[EntityId]) -> usize {
        let mut removed = 0;
        for &id in ids {
            let Some(pos) = self.records.iter().position(|r| r.id == id) else {
                continue;
            };
            if self.is_layer_locked(self.records[pos].layer) {
                continue;
            }
            let rec = self.records.remove(pos);
            self.session.remove_object(&rec.guid);
            self.selection.selected.retain(|&s| s != id);
            removed += 1;
        }
        if removed > 0 {
            self.bump_revision();
        }
        removed
    }

    pub fn is_layer_visible(&self, mut id: LayerId) -> bool {
        let mut depth = 0;
        while depth < 32 {
            let Some(layer) = self.layer(id) else {
                return true;
            };
            if !layer.visible {
                return false;
            }
            let Some(parent) = layer.parent else {
                return true;
            };
            id = parent;
            depth += 1;
        }
        true
    }

    pub fn is_layer_locked(&self, mut id: LayerId) -> bool {
        let mut depth = 0;
        while depth < 32 {
            let Some(layer) = self.layer(id) else {
                return false;
            };
            if layer.locked {
                return true;
            }
            let Some(parent) = layer.parent else {
                return false;
            };
            id = parent;
            depth += 1;
        }
        false
    }

    /// Assemble the GPU `ScenePacket` + world bounds for the current document state.
    pub fn build_scene_packet(&self) -> Result<(ScenePacket, AABB, Vec<SnapCandidate>)> {
        let mut packet = ScenePacket {
            revision: self.revision,
            ..ScenePacket::default()
        };
        let mut scene_bounds = AABB::empty();
        let mut snaps = Vec::new();
        let layer_colors: BTreeMap<LayerId, [f32; 4]> = self
            .layers
            .iter()
            .map(|l| (l.id, l.color.to_f32_array()))
            .collect();
        let default_tint = self.theme.surface_clay.to_f32_array();
        let edge_rgba = self.theme.edge_ink.to_f32_array();
        let world_xforms = self.session.world_xforms();

        for (row_idx, rec) in self.records.iter().enumerate() {
            let Some(geo) = self.session.get_object(&rec.guid) else {
                continue;
            };
            let xform = world_xforms
                .get(&rec.guid)
                .cloned()
                .unwrap_or_else(Xform::identity);
            let (model, world_trans) = split_world_xform(&xform);
            let layer_rgba = layer_colors
                .get(&rec.layer)
                .copied()
                .unwrap_or(default_tint);
            let batch = extract_geometry(
                geo,
                row_idx as u32,
                layer_rgba,
                edge_rgba,
                ExtractLimits::default(),
            )?;

            let mut flags = 0_u32;
            if !self.is_layer_visible(rec.layer) || !geo.is_visible() {
                flags |= FLAG_HIDDEN;
            }
            if self.selection.contains(rec.id) {
                flags |= FLAG_SELECTED;
            } else if self.selection.hovered == Some(rec.id) {
                flags |= FLAG_HOVERED;
            }

            if (flags & FLAG_HIDDEN) == 0 && batch.local_bounds.is_valid() {
                let mut wb = batch.local_bounds;
                wb.transform(&xform);
                if scene_bounds.is_valid() {
                    scene_bounds = AABB::merge(&scene_bounds, &wb);
                } else {
                    scene_bounds = wb;
                }
                if snaps.len() < 1_024 {
                    for p in &batch.snap_endpoints {
                        let wp = Point::new(p[0], p[1], p[2]).transformed(&xform);
                        snaps.push(SnapCandidate {
                            kind: SnapKind::Endpoint,
                            point_mm: [wp[0], wp[1], wp[2]],
                        });
                    }
                }
            }

            let base_v = packet.vertices.len() as u32;
            packet.vertices.extend_from_slice(&batch.vertices);
            packet
                .indices
                .extend(batch.indices.into_iter().map(|i| base_v + i));
            packet.strokes.extend_from_slice(&batch.strokes);
            packet.markers.extend_from_slice(&batch.markers);
            packet.instances.push(InstanceRow {
                model,
                tint_rgba: [1.0, 1.0, 1.0, 1.0],
                flags,
                entity_slot: rec.id.to_pick_slot(),
                line_width_px: 1.0,
                point_size_px: 5.0,
                reserved: [1.0, 0.0, 0.0, 0.0],
            });
            packet.world_translations_mm.push(world_trans);
        }
        Ok((packet, scene_bounds, snaps))
    }

    /// World `AABB` of currently selected entities (falls back to whole-scene `AABB`).
    pub fn selection_or_scene_bounds(&self) -> AABB {
        let mut sel = AABB::empty();
        let world_xforms = self.session.world_xforms();
        for &id in &self.selection.selected {
            let Some(rec) = self.record(id) else {
                continue;
            };
            let Some(geo) = self.session.get_object(&rec.guid) else {
                continue;
            };
            if let Ok(batch) = extract_geometry(
                geo,
                0,
                [1.0; 4],
                [0.0, 0.0, 0.0, 1.0],
                ExtractLimits::default(),
            ) && batch.local_bounds.is_valid()
            {
                let mut wb = batch.local_bounds;
                let xf = world_xforms
                    .get(&rec.guid)
                    .cloned()
                    .unwrap_or_else(Xform::identity);
                wb.transform(&xf);
                sel = if sel.is_valid() {
                    AABB::merge(&sel, &wb)
                } else {
                    wb
                };
            }
        }
        if sel.is_valid() {
            sel
        } else {
            self.build_scene_packet()
                .map(|(_, b, _)| b)
                .unwrap_or_else(|_| AABB::empty())
        }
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

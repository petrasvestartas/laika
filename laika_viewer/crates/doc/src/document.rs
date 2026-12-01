//! `Document`: authoritative CAD state wrapping `laika_rs::Session`, `Layer`s,
//! `SelectionState`, `OrbitCamera`, `CPlane`, `DisplaySettings`, and `ThemeTokens`.

use crate::display::{DisplaySettings, GizmoSettings};
use crate::layer::Layer;
use crate::selection::SelectionState;
use crate::undo::UndoEntry;
use laika_rs::{
    BRep, Element, Line, Mesh, NurbsCurve, NurbsSurface, Plane, Point, PointCloud, Polyline,
    Session, Xform,
};
use laika_viewer_geometry::{CPlane, OrbitCamera, SnapConfig};
use laika_viewer_model::{EntityId, Error, LayerId, Result, Rgba8, ThemeTokens};
use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

/// Metadata associating a monotonic `EntityId` with its `laika_rs::Session` GUID and `LayerId`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntityRecord {
    pub id: EntityId,
    pub guid: String,
    pub name: String,
    pub kind: String,
    pub layer: LayerId,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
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
    pub gizmo: GizmoSettings,
    pub display: DisplaySettings,
    pub theme: ThemeTokens,
    pub revision: u64,
    pub(crate) next_entity: u64,
    pub(crate) next_layer: u32,
    pub(crate) undo_stack: Vec<UndoEntry>,
    pub(crate) redo_stack: Vec<UndoEntry>,
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

impl Document {
    pub fn new() -> Self {
        let theme = ThemeTokens::wood_light();
        Self {
            session: Session::new("laika_document"),
            records: Vec::new(),
            layers: vec![Layer::default_root(&theme)],
            active_layer: LayerId::DEFAULT,
            selection: SelectionState::default(),
            camera: OrbitCamera::default(),
            cplane: CPlane::world_xy(),
            snap: SnapConfig::default(),
            gizmo: GizmoSettings::default(),
            display: DisplaySettings::default(),
            theme,
            revision: 1,
            next_entity: 1,
            next_layer: 1,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn bump_revision(&mut self) {
        self.revision = self.revision.wrapping_add(1).max(1);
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

    pub(crate) fn register_object(&mut self, guid: String, name: &str, kind: &str) -> EntityId {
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
            visible: true,
            locked: false,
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
            if rec.locked || self.is_layer_locked(rec.layer) {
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
            if self.records[pos].locked || self.is_layer_locked(self.records[pos].layer) {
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

    pub fn is_layer_visible(&self, id: LayerId) -> bool {
        !self.any_layer_ancestor(id, |l| !l.visible)
    }

    pub fn is_layer_locked(&self, id: LayerId) -> bool {
        self.any_layer_ancestor(id, |l| l.locked)
    }

    fn any_layer_ancestor(&self, mut id: LayerId, pred: impl Fn(&Layer) -> bool) -> bool {
        for _ in 0..32 {
            let Some(layer) = self.layer(id) else {
                return false;
            };
            if pred(layer) {
                return true;
            }
            let Some(parent) = layer.parent else {
                return false;
            };
            id = parent;
        }
        false
    }
}

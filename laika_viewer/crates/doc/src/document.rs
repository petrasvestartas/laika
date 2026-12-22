//! `Document`: authoritative CAD state wrapping `laika_rs::Session`, `Layer`s,
//! `O(1)` entity/GUID lookup maps, `BatchCache`, `SelectionState`, and view settings.

use crate::array::ArrayStore;
use crate::cache::BatchCache;
use crate::clip_doc::is_clipping_plane_name;
use crate::dirty::RowDirty;
use crate::display::{DisplaySettings, GizmoSettings};
use crate::layer::Layer;
use crate::selection::SelectionState;
use crate::undo::UndoEntry;
use crate::world::WorldRows;
use laika_rs::{
    BRep, Element, Line, Mesh, NurbsCurve, NurbsSurface, Plane, Point, PointCloud, Polyline,
    Session,
};
use laika_viewer_geometry::{CPlane, OrbitCamera, SnapConfig};
use laika_viewer_model::{EntityId, Error, LayerId, Result, Rgba8, ThemeTokens};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_DOC_ID: AtomicU64 = AtomicU64::new(1);

pub(crate) fn mint_doc_id() -> u64 {
    NEXT_DOC_ID.fetch_add(1, Ordering::Relaxed)
}

const fn default_true() -> bool {
    true
}

/// Metadata associating a monotonic `EntityId` with its `Session` GUID, `LayerId`, and overrides.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
    #[serde(default)]
    pub face_color: Option<[u8; 4]>,
    #[serde(default)]
    pub edge_color: Option<[u8; 4]>,
    #[serde(default)]
    pub alpha: Option<f32>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub text_size_pt: Option<f32>,
}

/// Complete CAD document shared across desktop UI, web WASM, CLI, and MCP.
pub struct Document {
    pub doc_id: u64,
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
    pub geom_revision: u64,
    pub(crate) next_entity: u64,
    pub(crate) next_layer: u32,
    pub(crate) undo_stack: Vec<UndoEntry>,
    pub(crate) redo_stack: Vec<UndoEntry>,
    pub(crate) id_index: HashMap<EntityId, usize>,
    pub(crate) guid_index: HashMap<String, usize>,
    pub(crate) batch_cache: RefCell<BatchCache>,
    pub(crate) world_rows: RefCell<WorldRows>,
    pub(crate) row_dirty: RefCell<RowDirty>,
    pub(crate) arrays: ArrayStore,
    /// Build GPU scene v2 packets (shared mesh pool, GPU row and cluster culling).
    pub gpu_scene_v2: crate::pool_sync::SceneV2,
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
            doc_id: mint_doc_id(),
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
            geom_revision: 1,
            next_entity: 1,
            next_layer: 1,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            id_index: HashMap::new(),
            guid_index: HashMap::new(),
            batch_cache: RefCell::new(BatchCache::default()),
            world_rows: RefCell::new(WorldRows::default()),
            row_dirty: RefCell::new(RowDirty::default()),
            arrays: ArrayStore::default(),
            gpu_scene_v2: crate::pool_sync::scene_v2_default(),
        }
    }

    pub fn bump_revision(&mut self) {
        self.bump_instance_revision();
        self.geom_revision = self.geom_revision.wrapping_add(1).max(1);
    }

    /// Advance `revision` without invalidating cached local geometry after a row edit no
    /// `touch_rows` list describes: the next refresh rewrites every row.
    pub fn bump_instance_revision(&mut self) {
        self.row_dirty.get_mut().all = true;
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
        let g = poly.guid().to_owned();
        let ok = self.session.add_polyline(poly, None).map(|_| g);
        self.reg_opt(ok, name, "Polyline", "polyline requires >= 2 points")
    }

    pub fn add_nurbs_curve(&mut self, mut curve: NurbsCurve, name: &str) -> Result<EntityId> {
        curve.name = name.to_owned();
        let g = curve.guid().to_owned();
        let ok = self.session.add_nurbscurve(curve, None).map(|_| g);
        self.reg_opt(ok, name, "NurbsCurve", "NURBS curve requires >= 2 CVs")
    }

    pub fn add_nurbs_surface(&mut self, mut srf: NurbsSurface, name: &str) -> Result<EntityId> {
        srf.name = name.to_owned();
        let g = srf.guid().to_owned();
        let ok = self.session.add_nurbssurface(srf, None).map(|_| g);
        self.reg_opt(ok, name, "NurbsSurface", "NURBS surface has no CVs")
    }

    pub fn add_mesh(&mut self, mut mesh: Mesh, name: &str) -> Result<EntityId> {
        mesh.name = name.to_owned();
        let g = mesh.guid().to_owned();
        let ok = self.session.add_mesh(mesh, None).map(|_| g);
        self.reg_opt(ok, name, "Mesh", "mesh must contain >= 1 face")
    }

    pub fn add_brep(&mut self, mut brep: BRep, name: &str) -> Result<EntityId> {
        brep.name = name.to_owned();
        let g = brep.guid().to_owned();
        let ok = self.session.add_brep(brep, None).map(|_| g);
        self.reg_opt(ok, name, "BRep", "BRep solid is empty")
    }

    pub fn add_element(&mut self, mut elem: Element, name: &str) -> EntityId {
        elem.name = name.to_owned();
        let guid = elem.guid().to_owned();
        self.session.add_element(elem, None);
        self.register_object(guid, name, "Element")
    }

    pub fn add_point_cloud(&mut self, mut cloud: PointCloud, name: &str) -> Result<EntityId> {
        cloud.name = name.to_owned();
        let g = cloud.guid().to_owned();
        let ok = self.session.add_pointcloud(cloud, None).map(|_| g);
        self.reg_opt(ok, name, "PointCloud", "point cloud is empty")
    }

    fn reg_opt(
        &mut self,
        guid: Option<String>,
        name: &str,
        kind: &str,
        err: &'static str,
    ) -> Result<EntityId> {
        let guid = guid.ok_or_else(|| Error::invalid(err))?;
        Ok(self.register_object(guid, name, kind))
    }

    pub fn add_plane(&mut self, mut plane: Plane, name: &str) -> EntityId {
        plane.name = name.to_owned();
        let guid = plane.guid().to_owned();
        self.session.add_plane(plane, None);
        let id = self.register_object(guid, name, "Plane");
        if is_clipping_plane_name(name) {
            self.sync_clipping_planes();
        }
        id
    }

    pub(crate) fn register_object(&mut self, guid: String, name: &str, kind: &str) -> EntityId {
        let id = EntityId(self.next_entity);
        self.next_entity += 1;
        let label = if name.is_empty() {
            format!("{kind}_{}", id.0)
        } else {
            name.to_owned()
        };
        let idx = self.records.len();
        self.id_index.insert(id, idx);
        self.guid_index.insert(guid.clone(), idx);
        self.records.push(EntityRecord {
            id,
            guid,
            name: label,
            kind: kind.to_owned(),
            layer: self.active_layer,
            visible: true,
            locked: false,
            face_color: None,
            edge_color: None,
            alpha: None,
            text: None,
            text_size_pt: None,
        });
        self.arrays.index_new_row(self, idx);
        self.bump_revision();
        id
    }
}

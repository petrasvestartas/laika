//! Additive `Document` geometry-replacement, cloning, locking, grafting, and world-AABB helpers.

use crate::bounds::{fast_local_bounds, geometry_kind_label};
use crate::document::{Document, EntityRecord};
use laika_rs::{AABB, Geometry, NurbsCurve, Session, Xform};
use laika_viewer_model::{EntityId, Error, LayerId, Result};

impl Document {
    /// Execute a mutating closure atomically: commits one undo step on `Ok`, or rolls back on `Err`.
    pub fn run_atomic<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let saved_redo = std::mem::take(&mut self.redo_stack);
        let saved_s_redo = std::mem::take(&mut self.session.history.redo_stack);
        self.snapshot_for_undo();
        match f(self) {
            Ok(val) => Ok(val),
            Err(err) => {
                let _ = self.cancel_last_undo();
                self.redo_stack = saved_redo;
                self.session.history.redo_stack = saved_s_redo;
                Err(err)
            }
        }
    }

    /// Whether `id` or any ancestor of its `Layer` is locked against edits.
    pub fn is_entity_locked(&self, id: EntityId) -> bool {
        self.record(id)
            .is_some_and(|r| r.locked || self.is_layer_locked(r.layer))
    }

    /// World transform of `guid` (`world_xforms` including parent groups, or local `xform`).
    pub fn world_xform(&self, guid: &str) -> Xform {
        self.session
            .world_xforms()
            .get(guid)
            .cloned()
            .unwrap_or_else(|| self.session.xform(guid))
    }

    /// World-space `AABB` of a single entity (`None` when missing or degenerate).
    pub fn entity_world_bounds(&self, id: EntityId) -> Option<AABB> {
        let rec = self.record(id)?;
        let geo = self.session.get_object(&rec.guid)?;
        let mut wb = fast_local_bounds(geo)?;
        wb.transform(&self.world_xform(&rec.guid));
        wb.is_valid().then_some(wb)
    }

    /// Extract a clamped `[0, 1]` world-space `NurbsCurve` from any `Line`, `Polyline`, or `NurbsCurve` entity.
    pub fn world_nurbs_curve(&self, id: EntityId) -> Option<NurbsCurve> {
        let rec = self.record(id)?;
        let geo = self.session.get_object(&rec.guid)?;
        let mut crv = match geo {
            Geometry::Line(l) => NurbsCurve::create(false, 1, &[l.start(), l.end()]),
            Geometry::Polyline(p) => {
                let mut pts = p.get_points();
                pts.dedup_by(|a, b| a.distance(b, None) <= 1.0e-9);
                (pts.len() >= 2).then(|| NurbsCurve::create(false, 1, &pts))?
            }
            Geometry::NurbsCurve(c) => {
                let mut dup = (**c).clone();
                if dup.is_periodic() {
                    let _ = dup.clamp_end(2);
                }
                dup
            }
            _ => return None,
        };
        crv.transform(&self.world_xform(&rec.guid));
        crv.set_domain(0.0, 1.0);
        crv.is_valid().then_some(crv)
    }

    /// Replace an unlocked entity's underlying `laika_rs::Geometry` in place (preserving GUID & xform).
    pub fn replace_geometry(&mut self, id: EntityId, geo: Geometry) -> Result<()> {
        if self.is_entity_locked(id) {
            return Err(Error::invalid("selected object is locked"));
        }
        let guid = self
            .record(id)
            .map(|r| r.guid.clone())
            .ok_or_else(|| Error::not_found(format!("EntityId({}) not found", id.0)))?;
        let new_kind = geometry_kind_label(&geo).to_owned();
        if !self.session.replace(&guid, geo) {
            return Err(Error::not_found("session object missing during replace"));
        }
        if let Some(rec) = self.record_mut(id) {
            rec.kind = new_kind;
        }
        self.bump_revision();
        Ok(())
    }

    /// Insert any `laika_rs::Geometry` with a fresh GUID onto `layer`.
    pub fn add_geometry(&mut self, geo: Geometry, name: &str, layer: LayerId) -> Result<EntityId> {
        let prev_layer = self.active_layer;
        self.active_layer = layer;
        let res = match geo {
            Geometry::Point(p) => {
                let mut c = (*p).clone();
                c.refresh_guid();
                Ok(self.add_point(c, name))
            }
            Geometry::Line(l) => {
                let mut c = (*l).clone();
                c.refresh_guid();
                Ok(self.add_line(c, name))
            }
            Geometry::Polyline(p) => {
                let mut c = (*p).clone();
                c.refresh_guid();
                self.add_polyline(c, name)
            }
            Geometry::NurbsCurve(nc) => {
                let mut c = (*nc).clone();
                c.refresh_guid();
                self.add_nurbs_curve(c, name)
            }
            Geometry::NurbsSurface(ns) => {
                let mut c = (*ns).clone();
                c.refresh_guid();
                self.add_nurbs_surface(c, name)
            }
            Geometry::Mesh(m) => {
                let mut c = (*m).clone();
                c.refresh_guid();
                self.add_mesh(c, name)
            }
            Geometry::BRep(b) => {
                let mut c = (*b).clone();
                c.refresh_guid();
                self.add_brep(c, name)
            }
            Geometry::Element(e) => {
                let mut c = (*e).clone();
                c.refresh_guid();
                Ok(self.add_element(c, name))
            }
            Geometry::PointCloud(pc) => {
                let mut c = (*pc).clone();
                c.refresh_guid();
                self.add_point_cloud(c, name)
            }
            Geometry::Plane(pl) => {
                let mut c = (*pl).clone();
                c.refresh_guid();
                Ok(self.add_plane(c, name))
            }
            Geometry::OBB(_) => Err(Error::invalid("OBB cannot be added directly")),
        };
        self.active_layer = prev_layer;
        res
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
                let r_idx = self.records.len();
                self.id_index.insert(id, r_idx);
                self.guid_index.insert(guid.clone(), r_idx);
                self.records.push(EntityRecord {
                    id,
                    guid,
                    name,
                    kind,
                    layer,
                    visible: geo.is_visible(),
                    locked: false,
                    face_color: None,
                    edge_color: None,
                    alpha: None,
                    text: None,
                    text_size_pt: None,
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
        self.park_wholesale_session();
        self.batch_cache.borrow_mut().clear();
        self.doc_id = crate::document::mint_doc_id();
        self.session = loaded.session;
        self.records = loaded.records;
        self.layers = loaded.layers;
        self.active_layer = loaded.active_layer;
        self.selection.clear();
        self.camera = loaded.camera;
        self.cplane = loaded.cplane;
        self.snap = loaded.snap;
        self.gizmo = loaded.gizmo;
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
        self.rebuild_record_index();
        self.bump_revision();
    }
}

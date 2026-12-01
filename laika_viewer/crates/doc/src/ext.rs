//! Additive `Document` geometry-replacement, cloning, locking, and world-AABB helpers.

use crate::document::Document;
use crate::bounds::geometry_kind_label;
use laika_rs::{AABB, Geometry, NurbsCurve, Xform};
use laika_viewer_mesh::{ExtractLimits, extract_geometry};
use laika_viewer_model::{EntityId, Error, LayerId, Result};

impl Document {
    /// Execute a mutating closure atomically: commits one undo step on `Ok`, or rolls back on `Err`.
    pub fn run_atomic<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let saved_redo = self.redo_stack.clone();
        self.snapshot_for_undo();
        match f(self) {
            Ok(val) => Ok(val),
            Err(err) => {
                if self.undo().is_ok() {
                    self.redo_stack = saved_redo;
                }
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
        let batch = extract_geometry(
            geo,
            0,
            [1.0; 4],
            [0.0, 0.0, 0.0, 1.0],
            ExtractLimits::default(),
        )
        .ok()?;
        if !batch.local_bounds.is_valid() {
            return None;
        }
        let mut wb = batch.local_bounds;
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
        if let Some(rec) = self.records.iter_mut().find(|r| r.id == id) {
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
}

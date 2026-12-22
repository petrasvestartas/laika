//! Additive `Document` geometry-replacement, batch-sharing copies, `O(tree_depth)` `world_xform`,
//! transient reset (`clear_transient`), locking, grafting, and world-AABB helpers.

use crate::bounds::{fast_local_bounds, geometry_kind_label};
use crate::document::{Document, EntityRecord};
use crate::world::{row_geometry, row_guids, row_label};
use laika_rs::{AABB, Geometry, NurbsCurve, Session, Xform};
use laika_viewer_model::{EntityId, Error, LayerId, Result};

#[inline]
pub(crate) fn xform_pt(xf: &Xform, [x, y, z]: [f64; 3]) -> [f64; 3] {
    let m = &xf.m;
    [
        m[0] * x + m[4] * y + m[8] * z + m[12],
        m[1] * x + m[5] * y + m[9] * z + m[13],
        m[2] * x + m[6] * y + m[10] * z + m[14],
    ]
}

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

    /// `O(tree_depth)` world transform of `guid` walking `session.get_node(guid)` ancestors (`0` `HashMap` allocs).
    pub fn world_xform(&self, guid: &str) -> Xform {
        if self.session.xforms.is_empty() {
            return Xform::identity();
        }
        let Some(node) = self.session.get_node(guid) else {
            return self.session.xform(guid);
        };
        let mut acc = self
            .session
            .xforms
            .get(guid)
            .cloned()
            .unwrap_or_else(Xform::identity);
        let mut parent = node.borrow().parent();
        for _ in 0..64 {
            let Some(p) = parent else {
                break;
            };
            let b = p.borrow();
            if let Some(px) = self.session.xforms.get(&b.name) {
                acc = px * &acc;
            }
            parent = b.parent();
        }
        acc
    }

    /// Clear transient 3D stage geometry & caches without allocating undo snapshots or touching layers/camera.
    pub fn clear_transient(&mut self) {
        self.session = Session::new("stage_3d");
        self.records.clear();
        self.id_index.clear();
        self.guid_index.clear();
        self.selection.clear();
        self.batch_cache.borrow_mut().clear();
        self.next_entity = 1;
        self.bump_revision();
    }

    /// World-space `AABB` of a single entity (`None` when missing or degenerate).
    pub fn entity_world_bounds(&self, id: EntityId) -> Option<AABB> {
        let rec = self.record(id)?;
        let mut wb = fast_local_bounds(row_geometry(&self.session, &rec.guid)?)?;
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
                if pts.len() < 2 {
                    return None;
                }
                NurbsCurve::create(false, 1, &pts)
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
        let Some(rec) = self.record(id) else {
            return Err(Error::not_found(format!("EntityId({}) not found", id.0)));
        };
        let guid = rec.guid.clone();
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
        macro_rules! fresh {
            ($rc:expr) => {{
                let mut c = (**$rc).clone();
                c.refresh_guid();
                c
            }};
        }
        let prev_layer = self.active_layer;
        self.active_layer = layer;
        let res = match &geo {
            Geometry::Point(p) => Ok(self.add_point(fresh!(p), name)),
            Geometry::Line(l) => Ok(self.add_line(fresh!(l), name)),
            Geometry::Polyline(p) => self.add_polyline(fresh!(p), name),
            Geometry::NurbsCurve(nc) => self.add_nurbs_curve(fresh!(nc), name),
            Geometry::NurbsSurface(ns) => self.add_nurbs_surface(fresh!(ns), name),
            Geometry::Mesh(m) => self.add_mesh(fresh!(m), name),
            Geometry::BRep(b) => self.add_brep(fresh!(b), name),
            Geometry::Element(e) => Ok(self.add_element(fresh!(e), name)),
            Geometry::PointCloud(pc) => self.add_point_cloud(fresh!(pc), name),
            Geometry::Plane(pl) => Ok(self.add_plane(fresh!(pl), name)),
            Geometry::OBB(_) => Err(Error::invalid("OBB cannot be added directly")),
        };
        self.active_layer = prev_layer;
        if let Ok(&id) = res.as_ref()
            && let Some(copy) = self
                .record(id)
                .and_then(|r| self.session.get_object(&r.guid))
        {
            self.batch_cache.borrow_mut().share(&geo, copy);
        }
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
        for guid in row_guids(&self.session) {
            if existing.contains(&guid) {
                continue;
            }
            if let Some((kind, raw_name, visible)) = row_label(&self.session, &guid) {
                let id = EntityId(self.next_entity);
                self.next_entity += 1;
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
                    kind: kind.to_owned(),
                    layer,
                    visible,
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
        self.arrays.map = loaded.arrays.map;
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

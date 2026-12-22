//! Zero-tessellation world `AABB` bounds (`selection_or_scene_bounds`, `fast_local_bounds`),
//! precomputed `Layer` visibility/lock maps, and `O(selected)` 13-handle `Gizmo` resolution.

use crate::clip_doc::is_clipping_plane_name;
use crate::document::Document;
use crate::layer::Layer;
use laika_rs::{AABB, Geometry, Xform};
use laika_viewer_geometry::{
    ARM, Gizmo, GizmoAlign, basis_from_xform, orthonormal_basis, world_axes,
};
use laika_viewer_mesh::{FLAG_HOVERED, FLAG_SELECTED, fast_geometry_bounds};
use laika_viewer_model::{EntityId, LayerId};
use laika_viewer_render::ScenePacket;
use std::collections::HashMap;

impl Document {
    pub fn is_layer_visible(&self, id: LayerId) -> bool {
        !self.any_layer_ancestor(id, |l| !l.visible)
    }

    pub fn is_layer_locked(&self, id: LayerId) -> bool {
        self.any_layer_ancestor(id, |l| l.locked)
    }

    pub fn layer_visibility_map(&self) -> HashMap<LayerId, bool> {
        self.layers
            .iter()
            .map(|l| (l.id, self.is_layer_visible(l.id)))
            .collect()
    }

    pub fn layer_lock_map(&self) -> HashMap<LayerId, bool> {
        self.layers
            .iter()
            .map(|l| (l.id, self.is_layer_locked(l.id)))
            .collect()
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

    /// Refresh `FLAG_SELECTED` and `FLAG_HOVERED` on the rows drawing `ids`; returns those rows.
    pub fn refresh_packet_flags(&self, pkt: &mut ScenePacket, ids: &[EntityId]) -> Vec<usize> {
        let mut rows = Vec::with_capacity(ids.len());
        for &id in ids {
            let Some(row) = self.row_of(id) else {
                continue;
            };
            let Some(inst) = pkt.instances.get_mut(row) else {
                continue;
            };
            if inst.entity_slot != id.to_pick_slot() {
                continue;
            }
            inst.flags &= !(FLAG_SELECTED | FLAG_HOVERED);
            if self.selection.contains(id) {
                inst.flags |= FLAG_SELECTED;
            } else if self.selection.hovered == Some(id) {
                inst.flags |= FLAG_HOVERED;
            }
            rows.push(row);
        }
        rows
    }

    /// World `AABB` of selected entities, or whole-scene `AABB` (`0` tessellations / `0` throwaway packets).
    pub fn selection_or_scene_bounds(&self) -> AABB {
        let world_xforms = self.session.world_xforms();
        let mut sel = AABB::empty();
        for &id in &self.selection.selected {
            if !self.is_instance_array(id)
                && let Some(rec) = self.record(id)
            {
                merge_guid_bounds(&mut sel, &self.session, &world_xforms, &rec.guid);
            }
        }
        self.merge_copy_bounds(&mut sel, false);
        if sel.is_valid() {
            return sel;
        }
        let vis_layers = self.layer_visibility_map();
        let mut all = AABB::empty();
        for rec in &self.records {
            if !rec.visible || !vis_layers.get(&rec.layer).copied().unwrap_or(true) {
                continue;
            }
            if is_clipping_plane_name(&rec.name) || self.is_instance_array(rec.id) {
                continue;
            }
            merge_guid_bounds(&mut all, &self.session, &world_xforms, &rec.guid);
        }
        self.merge_copy_bounds(&mut all, true);
        all
    }

    fn build_gizmo(
        &self,
        origin_mm: [f64; 3],
        object_axes: impl FnOnce() -> Option<[[f64; 3]; 3]>,
    ) -> Gizmo {
        let axes = match self.gizmo.align {
            GizmoAlign::World => world_axes(),
            GizmoAlign::Object => object_axes().unwrap_or_else(world_axes),
            GizmoAlign::CPlane => orthonormal_basis(self.cplane.x_axis, self.cplane.y_axis),
        };
        Gizmo {
            origin_mm,
            axes,
            arm_px: ARM,
            align: self.gizmo.align,
            custom_pivot: self.gizmo.custom_pivot_mm,
        }
    }

    /// `O(selected)` Gumball placement using precomputed `pkt.local_bounds` (zero BRep tessellation).
    pub fn active_gizmo_with_packet(&self, pkt: &ScenePacket) -> Option<Gizmo> {
        if self.selection.is_empty() {
            return None;
        }
        let n = self.packet_row_count();
        if pkt.instances.len() != n || pkt.local_bounds.len() != n {
            return self.active_gizmo();
        }
        let origin_mm = match self.gizmo.custom_pivot_mm {
            Some(p) => p,
            None => {
                let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
                for row in self.selected_rows(pkt) {
                    if let Some((r_lo, r_hi)) = pkt.row_world_bounds(row) {
                        for k in 0..3 {
                            lo[k] = lo[k].min(r_lo[k]);
                            hi[k] = hi[k].max(r_hi[k]);
                        }
                    }
                }
                if lo[0] > hi[0] {
                    return None;
                }
                [0, 1, 2].map(|k| 0.5 * (lo[k] + hi[k]))
            }
        };
        Some(self.build_gizmo(origin_mm, || {
            let row = self.row_of(self.selection.primary()?)?;
            let m = &pkt.instances.get(row)?.model;
            Some(orthonormal_basis(
                [f64::from(m[0]), f64::from(m[1]), f64::from(m[2])],
                [f64::from(m[4]), f64::from(m[5]), f64::from(m[6])],
            ))
        }))
    }

    /// Resolve the active 13-handle `Gizmo` for the current selection, `GizmoAlign`, and `custom_pivot_mm`.
    pub fn active_gizmo(&self) -> Option<Gizmo> {
        if self.selection.is_empty() {
            return None;
        }
        let origin_mm = match self.gizmo.custom_pivot_mm {
            Some(p) => p,
            None => {
                let b = self.selection_or_scene_bounds();
                if !b.is_valid() {
                    return None;
                }
                let c = b.center();
                [c[0], c[1], c[2]]
            }
        };
        Some(self.build_gizmo(origin_mm, || {
            let rec = self.record(self.selection.primary()?)?;
            Some(basis_from_xform(&self.world_xform(&rec.guid)))
        }))
    }

    pub fn transform_entities(&mut self, ids: &[EntityId], delta: &Xform) -> usize {
        if ids.is_empty() {
            return 0;
        }
        let locked_layers = self.layer_lock_map();
        let (mut moved, mut had_clip) = (0, false);
        for &id in ids {
            let Some((row, rec)) = self
                .row_of(id)
                .and_then(|r| Some((r, self.records.get(r)?)))
            else {
                continue;
            };
            if rec.locked || locked_layers.get(&rec.layer).copied().unwrap_or(false) {
                continue;
            }
            had_clip |= is_clipping_plane_name(&rec.name);
            let next = (self.session.xforms.get(&rec.guid))
                .map_or(delta.m, |x| crate::world::mat_mul(&delta.m, &x.m));
            self.put_local_xform(row, next, true);
            moved += 1;
        }
        if moved > 0 {
            if had_clip {
                self.sync_clipping_planes();
                self.bump_revision();
            } else {
                self.touch_rows(crate::dirty::RowChange::Placement, []);
            }
        }
        moved
    }
}

fn merge_guid_bounds(
    acc: &mut AABB,
    session: &laika_rs::Session,
    world_xforms: &HashMap<String, Xform>,
    guid: &str,
) {
    let Some(geo) = crate::world::row_geometry(session, guid) else {
        return;
    };
    if !geo.is_visible() {
        return;
    }
    if let Some(mut wb) = fast_local_bounds(geo) {
        let xf = world_xforms
            .get(guid)
            .cloned()
            .unwrap_or_else(Xform::identity);
        wb.transform(&xf);
        *acc = if acc.is_valid() {
            AABB::merge(acc, &wb)
        } else {
            wb
        };
    }
}

pub(crate) fn fast_local_bounds(geo: &Geometry) -> Option<AABB> {
    fast_geometry_bounds(geo)
}

pub(crate) fn geometry_kind_label(geo: &Geometry) -> &'static str {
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

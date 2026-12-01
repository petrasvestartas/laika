//! Selection world-space `AABB` bounds, `O(selected)` packet-backed 13-handle `Gizmo`
//! frame resolution, and fast `InstanceRow` selection/hover flag updates.

use crate::clip_doc::is_clipping_plane_name;
use crate::document::Document;
use crate::layer::Layer;
use laika_rs::{AABB, Geometry, Point, Xform};
use laika_viewer_geometry::{
    ARM, Gizmo, GizmoAlign, basis_from_xform, orthonormal_basis, world_axes,
};
use laika_viewer_mesh::{ExtractLimits, FLAG_HOVERED, FLAG_SELECTED, extract_geometry};
use laika_viewer_model::{EntityId, LayerId};
use laika_viewer_render::ScenePacket;
use std::collections::HashSet;

impl Document {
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

    /// Refresh `FLAG_SELECTED` and `FLAG_HOVERED` on `pkt.instances` without re-tessellating BReps.
    pub fn refresh_packet_flags(&self, pkt: &mut ScenePacket) {
        for inst in &mut pkt.instances {
            let Some(id) = EntityId::from_pick_slot(inst.entity_slot) else {
                continue;
            };
            inst.flags &= !(FLAG_SELECTED | FLAG_HOVERED);
            if self.selection.contains(id) {
                inst.flags |= FLAG_SELECTED;
            } else if self.selection.hovered == Some(id) {
                inst.flags |= FLAG_HOVERED;
            }
        }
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
            if let Some(mut wb) = fast_local_bounds(geo) {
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

    /// `O(selected)` Gumball placement using precomputed `pkt.local_bounds` (zero BRep tessellation).
    pub fn active_gizmo_with_packet(&self, pkt: &ScenePacket) -> Option<Gizmo> {
        if self.selection.selected.is_empty() {
            return None;
        }
        if pkt.instances.len() != self.records.len() || pkt.local_bounds.len() != self.records.len()
        {
            return self.active_gizmo();
        }
        let sel_set: HashSet<EntityId> = self.selection.selected.iter().copied().collect();
        let origin_mm = match self.gizmo.custom_pivot_mm {
            Some(p) => p,
            None => {
                let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
                for (row, rec) in self.records.iter().enumerate() {
                    if sel_set.contains(&rec.id)
                        && let Some((r_lo, r_hi)) = pkt.row_world_bounds(row)
                    {
                        for k in 0..3 {
                            lo[k] = lo[k].min(r_lo[k]);
                            hi[k] = hi[k].max(r_hi[k]);
                        }
                    }
                }
                if lo[0] > hi[0] {
                    return None;
                }
                [
                    0.5 * (lo[0] + hi[0]),
                    0.5 * (lo[1] + hi[1]),
                    0.5 * (lo[2] + hi[2]),
                ]
            }
        };
        let axes = match self.gizmo.align {
            GizmoAlign::World => world_axes(),
            GizmoAlign::Object => self
                .selection
                .primary()
                .and_then(|id| self.records.iter().position(|r| r.id == id))
                .and_then(|row| pkt.instances.get(row))
                .map(|inst| {
                    let m = &inst.model;
                    orthonormal_basis(
                        [f64::from(m[0]), f64::from(m[1]), f64::from(m[2])],
                        [f64::from(m[4]), f64::from(m[5]), f64::from(m[6])],
                    )
                })
                .unwrap_or_else(world_axes),
            GizmoAlign::CPlane => orthonormal_basis(self.cplane.x_axis, self.cplane.y_axis),
        };
        Some(Gizmo {
            origin_mm,
            axes,
            arm_px: ARM,
            align: self.gizmo.align,
            custom_pivot: self.gizmo.custom_pivot_mm,
        })
    }

    /// Resolve the active 13-handle `Gizmo` for the current selection, `GizmoAlign`, and `custom_pivot_mm`.
    pub fn active_gizmo(&self) -> Option<Gizmo> {
        if self.selection.selected.is_empty() {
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
        let axes = match self.gizmo.align {
            GizmoAlign::World => world_axes(),
            GizmoAlign::Object => self
                .selection
                .primary()
                .and_then(|id| self.record(id))
                .and_then(|rec| self.session.world_xforms().get(&rec.guid).cloned())
                .map(|xf| basis_from_xform(&xf))
                .unwrap_or_else(world_axes),
            GizmoAlign::CPlane => orthonormal_basis(self.cplane.x_axis, self.cplane.y_axis),
        };
        Some(Gizmo {
            origin_mm,
            axes,
            arm_px: ARM,
            align: self.gizmo.align,
            custom_pivot: self.gizmo.custom_pivot_mm,
        })
    }

    pub fn transform_entities(&mut self, ids: &[EntityId], delta: &Xform) -> usize {
        let (mut moved, mut had_clip) = (0, false);
        for &id in ids {
            let Some(rec) = self.record(id).cloned() else {
                continue;
            };
            if rec.locked || self.is_layer_locked(rec.layer) {
                continue;
            };
            had_clip |= is_clipping_plane_name(&rec.name);
            let current = self.session.xform(&rec.guid);
            self.session.set_xform(&rec.guid, delta * &current);
            moved += 1;
        }
        if moved > 0 {
            if had_clip {
                self.sync_clipping_planes();
                self.bump_revision();
            } else {
                self.bump_instance_revision();
            }
        }
        moved
    }
}

pub(crate) fn fast_local_bounds(geo: &Geometry) -> Option<AABB> {
    match geo {
        Geometry::Point(p) => Some(AABB::from_point(p, 0.0)),
        Geometry::Line(l) => Some(AABB::from_points(&[l.start(), l.end()], 0.0)),
        Geometry::Polyline(pl) => {
            let pts = pl.get_points();
            (!pts.is_empty()).then(|| AABB::from_points(&pts, 0.0))
        }
        Geometry::Mesh(m) => {
            let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
            for p in m.vertex.values() {
                let c = [p.x, p.y, p.z];
                for k in 0..3 {
                    lo[k] = lo[k].min(c[k]);
                    hi[k] = hi[k].max(c[k]);
                }
            }
            (lo[0] <= hi[0]).then(|| {
                AABB::from_points(
                    &[
                        Point::new(lo[0], lo[1], lo[2]),
                        Point::new(hi[0], hi[1], hi[2]),
                    ],
                    0.0,
                )
            })
        }
        _ => extract_geometry(
            geo,
            0,
            [1.0; 4],
            [0.0, 0.0, 0.0, 1.0],
            ExtractLimits::default(),
        )
        .ok()
        .map(|b| b.local_bounds)
        .filter(AABB::is_valid),
    }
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

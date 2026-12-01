//! `Document` -> `ScenePacket` synchronization: splits `laika_rs::Session` world transforms
//! into `f32` upper-left `3x3` matrices + `f64` world translations, inherits `Layer` tints,
//! computes world `AABB` bounds, and collects endpoint `OSnap` candidates.

use crate::document::Document;
use laika_rs::{AABB, Geometry, Point, Xform};
use laika_viewer_geometry::{
    ARM, Gizmo, GizmoAlign, SnapCandidate, SnapKind, basis_from_xform, orthonormal_basis,
    world_axes,
};
use laika_viewer_mesh::{
    ExtractLimits, FLAG_HIDDEN, FLAG_HOVERED, FLAG_SELECTED, InstanceRow, extract_geometry,
    split_world_xform,
};
use laika_viewer_model::{LayerId, Result};
use laika_viewer_render::ScenePacket;
use std::collections::BTreeMap;

impl Document {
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
            let node_rgba = self
                .session
                .get_node(&rec.guid)
                .and_then(|n| n.borrow().color.clone())
                .map(|c| {
                    [
                        c.r.clamp(0.0, 1.0).powf(1.0 / 2.2),
                        c.g.clamp(0.0, 1.0).powf(1.0 / 2.2),
                        c.b.clamp(0.0, 1.0).powf(1.0 / 2.2),
                        c.a.clamp(0.0, 1.0),
                    ]
                });
            let layer_rgba = node_rgba.unwrap_or_else(|| {
                layer_colors
                    .get(&rec.layer)
                    .copied()
                    .unwrap_or(default_tint)
            });
            // an object past the extraction limits is drawn empty, its instance row kept, so the rest of the scene still draws
            let batch = extract_geometry(
                geo,
                row_idx as u32,
                layer_rgba,
                edge_rgba,
                ExtractLimits::default(),
            )
            .unwrap_or_default();

            let mut flags = 0_u32;
            if !self.is_layer_visible(rec.layer) || !geo.is_visible() || !rec.visible {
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
                scene_bounds = if scene_bounds.is_valid() {
                    AABB::merge(&scene_bounds, &wb)
                } else {
                    wb
                };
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

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use laika_rs::{BRep, Primitives};
    use laika_viewer_model::Rgba8;
    use laika_viewer_render::{RenderDevice, encode_rgba_png, render_scene_rgba8};
    use std::path::{Path, PathBuf};

    /// An object drawn empty because it is past the extraction limits (a Delorme board whose trimming exceeds the vertex budget)
    /// keeps no bounds: a zero box at the origin made `Fit` frame the origin and a vault 50 m away together.
    #[test]
    fn object_drawn_empty_adds_no_bounds() {
        assert!(!laika_viewer_mesh::DisplayBatch::default().local_bounds.is_valid());
    }

    #[test]
    fn section_plane_clips_multi_layer_brep_and_nurbs_document_to_png() {
        let mut doc = Document::new();
        let solids = doc.create_layer("Solids", Rgba8::rgb(212, 180, 140), None);
        let shells = doc.create_layer("Shells", Rgba8::rgb(132, 174, 198), None);
        doc.active_layer = solids;
        let blk = doc
            .add_brep(
                BRep::create_block_with_hole(320.0, 320.0, 220.0, 88.0),
                "Plinth",
            )
            .unwrap();
        doc.transform_entities(&[blk], &Xform::translation(0.0, 0.0, 110.0));
        doc.active_layer = shells;
        let mut wave = Primitives::wave_surface(460.0, 55.0);
        wave.transform(&Xform::translation(-230.0, -230.0, 180.0));
        doc.add_nurbs_surface(wave, "WaveShell").unwrap();
        doc.display.section_plane = Some([0.0, 0.0, -1.0, 165.0]);

        let (pkt, bounds, snaps) = doc.build_scene_packet().unwrap();
        assert!(bounds.is_valid());
        assert!(!snaps.is_empty());
        doc.camera.fit_bounds(&bounds, 640.0 / 360.0).unwrap();

        let Ok(rd) = RenderDevice::open_headless() else {
            println!("no GPU adapter; skipped");
            return;
        };
        let rgba = render_scene_rgba8(
            &rd,
            &pkt,
            &doc.camera,
            &doc.cplane,
            640,
            360,
            doc.theme.viewport_bg,
            doc.display.style,
            doc.display.opacity,
            doc.display.section_plane,
            None,
            true,
        )
        .unwrap();
        let png = encode_rgba_png(640, 360, &rgba).unwrap();
        let out_dir = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"));
        std::fs::create_dir_all(&out_dir).unwrap();
        std::fs::write(out_dir.join("tutorial-06-section.png"), png).unwrap();
    }
}

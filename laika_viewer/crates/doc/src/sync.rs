//! `Document` -> `ScenePacket` synchronization: splits `laika_rs::Session` world transforms,
//! inherits `TreeNode` & `Layer` colors, partitions opaque vs translucent triangles, and
//! stores per-row `local_bounds` for `O(instances)` ambient & multi-element drag updates.

use crate::clip_doc::is_clipping_plane_name;
use crate::document::Document;
use laika_rs::{AABB, Geometry, Point, Xform};
use laika_viewer_geometry::{SnapCandidate, SnapKind};
use laika_viewer_mesh::{
    ExtractLimits, FLAG_ALPHA_OVERRIDE, FLAG_CLIPPING_PLANE, FLAG_CLOSED_SOLID, FLAG_EDGE_OVERRIDE,
    FLAG_FACE_OVERRIDE, FLAG_HIDDEN, FLAG_HOVERED, FLAG_NODE_COLOR, FLAG_SELECTED,
    FLAG_WIREFRAME_ONLY, InstanceRow, extract_geometry, split_world_xform,
};
use laika_viewer_model::{EntityId, LayerId, Result};
use laika_viewer_render::ScenePacket;
use std::collections::{BTreeMap, HashSet};

impl Document {
    /// Assemble the GPU `ScenePacket` + world bounds for the current document state.
    pub fn build_scene_packet(&self) -> Result<(ScenePacket, AABB, Vec<SnapCandidate>)> {
        let mut packet = ScenePacket {
            revision: self.revision,
            geom_revision: self.geom_revision,
            ..ScenePacket::default()
        };
        let mut trans_indices: Vec<u32> = Vec::new();
        let mut scene_bounds = AABB::empty();
        let mut solid_min_z: Option<f64> = None;
        let mut snaps = Vec::new();
        let layer_colors: BTreeMap<LayerId, [f32; 4]> = self
            .layers
            .iter()
            .map(|l| (l.id, l.color.to_f32_array()))
            .collect();
        let sel_set: HashSet<EntityId> = self.selection.selected.iter().copied().collect();
        let (default_tint, edge_rgba) = (
            self.theme.surface_clay.to_f32_array(),
            self.theme.edge_ink.to_f32_array(),
        );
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
                .and_then(|n| {
                    n.borrow().color.clone().or_else(|| {
                        n.borrow()
                            .ancestors()
                            .into_iter()
                            .find_map(|a| a.borrow().color.clone())
                    })
                })
                .map(|c| {
                    [
                        c.r.clamp(0.0, 1.0),
                        c.g.clamp(0.0, 1.0),
                        c.b.clamp(0.0, 1.0),
                        c.a.clamp(0.0, 1.0),
                    ]
                });
            let layer_rgba = node_rgba.unwrap_or_else(|| {
                layer_colors
                    .get(&rec.layer)
                    .copied()
                    .unwrap_or(default_tint)
            });
            let stripped_elem;
            let draw_geo = match (self.display.element_interactions, geo) {
                (false, Geometry::Element(elem)) => {
                    let mut c = (**elem).clone();
                    c.features.clear();
                    stripped_elem = Geometry::Element(std::rc::Rc::new(c));
                    &stripped_elem
                }
                _ => geo,
            };
            let batch = extract_geometry(
                draw_geo,
                row_idx as u32,
                layer_rgba,
                edge_rgba,
                ExtractLimits::default(),
            )
            .unwrap_or_default();

            let mut flags = if node_rgba.is_some() {
                FLAG_NODE_COLOR
            } else {
                0
            };
            let is_clip = matches!(geo, Geometry::Plane(p) if is_clipping_plane_name(&rec.name) || is_clipping_plane_name(&p.name));
            if is_clip {
                flags |= FLAG_CLIPPING_PLANE;
            }
            if batch.is_closed_solid {
                flags |= FLAG_CLOSED_SOLID;
            }
            if !self.is_layer_visible(rec.layer) || !geo.is_visible() || !rec.visible {
                flags |= FLAG_HIDDEN;
            }
            if sel_set.contains(&rec.id) {
                flags |= FLAG_SELECTED;
            } else if self.selection.hovered == Some(rec.id) {
                flags |= FLAG_HOVERED;
            }

            let mut tint_rgba = [1.0_f32; 4];
            if let Some([r, g, b, a]) = rec.face_color {
                flags |= FLAG_FACE_OVERRIDE;
                tint_rgba = [r, g, b, a].map(|v| f32::from(v) / 255.0);
            }
            let mut reserved = [-1.0_f32, 0.0, 0.0, 0.0];
            if let Some([r, g, b, _]) = rec.edge_color {
                flags |= FLAG_EDGE_OVERRIDE;
                (reserved[1], reserved[2], reserved[3]) = (
                    f32::from(r) / 255.0,
                    f32::from(g) / 255.0,
                    f32::from(b) / 255.0,
                );
            }
            let mut is_trans = false;
            if let Some(a) = rec.alpha {
                let clamped = a.clamp(0.0, 1.0);
                (flags, reserved[0]) = (flags | FLAG_ALPHA_OVERRIDE, clamped);
                if clamped <= 0.001 {
                    flags |= FLAG_WIREFRAME_ONLY;
                } else if clamped < 0.999 {
                    is_trans = true;
                }
            }

            let is_solid = !is_clip && !batch.vertices.is_empty();
            let local_pair = batch.local_bounds.is_valid().then(|| {
                let (lo, hi) = (
                    batch.local_bounds.min_point(),
                    batch.local_bounds.max_point(),
                );
                ([lo[0], lo[1], lo[2]], [hi[0], hi[1], hi[2]])
            });
            packet.local_bounds.push(local_pair);
            packet.solid_rows.push(is_solid);

            if (flags & FLAG_HIDDEN) == 0 && batch.local_bounds.is_valid() {
                let mut wb = batch.local_bounds;
                wb.transform(&xform);
                if is_solid {
                    let z0 = wb.min_point()[2];
                    solid_min_z = Some(solid_min_z.map_or(z0, |cur| cur.min(z0)));
                }
                scene_bounds = if scene_bounds.is_valid() {
                    AABB::merge(&scene_bounds, &wb)
                } else {
                    wb
                };
                if snaps.len() < 1_024 {
                    let c = wb.center();
                    snaps.push(SnapCandidate {
                        kind: SnapKind::Center,
                        point_mm: [c[0], c[1], c[2]],
                    });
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
            let mapped = batch.indices.into_iter().map(|i| base_v + i);
            if is_trans && (flags & FLAG_HIDDEN) == 0 {
                packet.has_translucent = true;
                trans_indices.extend(mapped);
            } else {
                packet.indices.extend(mapped);
            }
            packet.strokes.extend_from_slice(&batch.strokes);
            if rec.text.is_none() || sel_set.contains(&rec.id) {
                packet.markers.extend_from_slice(&batch.markers);
            }
            packet.instances.push(InstanceRow {
                model,
                tint_rgba,
                flags,
                entity_slot: rec.id.to_pick_slot(),
                line_width_px: 1.0,
                point_size_px: 1.0,
                reserved,
            });
            packet.world_translations_mm.push(world_trans);
        }
        packet.opaque_index_count = packet.indices.len() as u32;
        packet.indices.extend(trans_indices);
        packet.solid_min_z_mm = solid_min_z;
        Ok((packet, scene_bounds, snaps))
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use laika_rs::{BRep, Primitives};
    use laika_viewer_model::Rgba8;
    use laika_viewer_render::{RenderDevice, encode_rgba_png, render_scene_rgba8};
    use std::path::{Path, PathBuf};

    #[test]
    fn object_drawn_empty_adds_no_bounds() {
        assert!(
            !laika_viewer_mesh::DisplayBatch::default()
                .local_bounds
                .is_valid()
        );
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
        assert!(bounds.is_valid() && !snaps.is_empty());
        doc.camera.fit_bounds(&bounds, 640.0 / 360.0).unwrap();
        let Ok(rd) = RenderDevice::open_headless() else {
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
        let out_dir = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"));
        std::fs::create_dir_all(&out_dir).unwrap();
        std::fs::write(
            out_dir.join("tutorial-06-section.png"),
            encode_rgba_png(640, 360, &rgba).unwrap(),
        )
        .unwrap();
    }
}

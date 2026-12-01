//! `Document` -> `ScenePacket` synchronization: splits `laika_rs::Session` world transforms,
//! resolves `Layer` & per-object overrides (`face_color`, `edge_color`, `alpha`), partitions
//! opaque vs translucent triangles, and tracks lowest visible solid `Z` for Arctic floors.

use crate::display::is_clipping_plane_name;
use crate::document::Document;
use laika_rs::{AABB, Geometry, Point, Xform};
use laika_viewer_geometry::{SnapCandidate, SnapKind};
use laika_viewer_mesh::{
    ExtractLimits, FLAG_ALPHA_OVERRIDE, FLAG_CLIPPING_PLANE, FLAG_CLOSED_SOLID, FLAG_EDGE_OVERRIDE,
    FLAG_FACE_OVERRIDE, FLAG_HIDDEN, FLAG_HOVERED, FLAG_SELECTED, FLAG_WIREFRAME_ONLY, InstanceRow,
    extract_geometry, split_world_xform,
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
        let mut trans_indices: Vec<u32> = Vec::new();
        let mut scene_bounds = AABB::empty();
        let mut solid_min_z: Option<f64> = None;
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
            let batch = extract_geometry(
                geo,
                row_idx as u32,
                layer_rgba,
                edge_rgba,
                ExtractLimits::default(),
            )
            .unwrap_or_default();

            let mut flags = 0_u32;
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
            if self.selection.contains(rec.id) {
                flags |= FLAG_SELECTED;
            } else if self.selection.hovered == Some(rec.id) {
                flags |= FLAG_HOVERED;
            }

            let mut tint_rgba = [1.0_f32; 4];
            if let Some([r, g, b, a]) = rec.face_color {
                flags |= FLAG_FACE_OVERRIDE;
                tint_rgba = [
                    f32::from(r) / 255.0,
                    f32::from(g) / 255.0,
                    f32::from(b) / 255.0,
                    f32::from(a) / 255.0,
                ];
            }
            let mut reserved = [-1.0_f32, 0.0, 0.0, 0.0];
            if let Some([r, g, b, _]) = rec.edge_color {
                flags |= FLAG_EDGE_OVERRIDE;
                reserved[1] = f32::from(r) / 255.0;
                reserved[2] = f32::from(g) / 255.0;
                reserved[3] = f32::from(b) / 255.0;
            }
            let mut is_trans = false;
            if let Some(a) = rec.alpha {
                let clamped = a.clamp(0.0, 1.0);
                flags |= FLAG_ALPHA_OVERRIDE;
                reserved[0] = clamped;
                if clamped <= 0.001 {
                    flags |= FLAG_WIREFRAME_ONLY;
                } else if clamped < 0.999 {
                    is_trans = true;
                }
            }

            if (flags & FLAG_HIDDEN) == 0 && batch.local_bounds.is_valid() {
                let mut wb = batch.local_bounds;
                wb.transform(&xform);
                if !is_clip && !batch.vertices.is_empty() {
                    let z0 = wb.min_point()[2];
                    solid_min_z = Some(solid_min_z.map_or(z0, |cur| cur.min(z0)));
                }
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
            let mapped = batch.indices.into_iter().map(|i| base_v + i);
            if is_trans && (flags & FLAG_HIDDEN) == 0 {
                packet.has_translucent = true;
                trans_indices.extend(mapped);
            } else {
                packet.indices.extend(mapped);
            }
            packet.strokes.extend_from_slice(&batch.strokes);
            packet.markers.extend_from_slice(&batch.markers);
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

    /// World `AABB` of currently selected entities (falls back to whole-scene `AABB`).
    pub fn selection_or_scene_bounds(&self) -> AABB {
        let mut sel = AABB::empty();
        let world_xforms = self.session.world_xforms();
        for &id in &self.selection.selected {
            let Some(rec) = self.record(id) else { continue };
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
                wb.transform(
                    &world_xforms
                        .get(&rec.guid)
                        .cloned()
                        .unwrap_or_else(Xform::identity),
                );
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

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use laika_rs::{BRep, Primitives};
    use laika_viewer_model::Rgba8;
    use laika_viewer_render::{RenderDevice, encode_rgba_png, render_scene_rgba8};
    use std::path::{Path, PathBuf};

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

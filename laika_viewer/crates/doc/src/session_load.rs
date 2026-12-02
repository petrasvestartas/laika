//! `Session` tree-to-layer loader (`load_session`), zero-tessellation instance updater
//! (`refresh_packet_instances`), and GPU section-plane integration tests.

use crate::bounds::geometry_kind_label;
use crate::document::{Document, EntityRecord};
use laika_rs::{Geometry, Session, Xform};
use laika_viewer_mesh::{
    FLAG_EDGE_OVERRIDE, FLAG_FACE_OVERRIDE, FLAG_HIDDEN, FLAG_HOVERED, FLAG_SELECTED,
    split_world_xform,
};
use laika_viewer_model::{EntityId, LayerId, Rgba8};
use std::collections::{HashMap, HashSet};

impl Document {
    /// Replace `self.session` from an imported `laika_rs::Session` and index all live objects.
    pub fn load_session(&mut self, session: Session, layer: LayerId) {
        self.park_wholesale_session();
        self.batch_cache.borrow_mut().clear();
        self.session = session;
        self.records.clear();
        self.selection.clear();
        self.next_entity = 1;
        let colour = self
            .layer(layer)
            .map_or(Rgba8::rgb(212, 212, 208), |l| l.color);
        let mut group_layers: HashMap<String, LayerId> = HashMap::new();
        for guid in self.session.order() {
            let mut path: Vec<(String, Option<Rgba8>)> = Vec::new();
            if let Some(node) = self.session.get_node(&guid) {
                for group in node.borrow().ancestors().iter().rev().skip(1) {
                    let g = group.borrow();
                    let seg = self
                        .session
                        .get_object(&g.name)
                        .map(Geometry::name)
                        .filter(|s| !s.is_empty() && !s.starts_with("my_"))
                        .map_or_else(|| g.name.clone(), str::to_owned);
                    let gc = g.color.as_ref().map(|c| {
                        Rgba8::rgb(
                            (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
                            (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
                            (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
                        )
                    });
                    if let Some(last) = path.last_mut()
                        && last.0 == seg
                    {
                        last.1 = last.1.or(gc);
                    } else {
                        path.push((seg, gc));
                    }
                }
            }
            let mut object_layer = layer;
            for depth in 1..=path.len() {
                let key = path[..depth]
                    .iter()
                    .map(|(n, _)| n.as_str())
                    .collect::<Vec<_>>()
                    .join("/");
                let (seg_name, seg_col) = (&path[depth - 1].0, path[depth - 1].1.unwrap_or(colour));
                let parent = object_layer;
                object_layer = match group_layers.get(&key).copied() {
                    Some(id) => id,
                    None => {
                        let existing = self
                            .layers
                            .iter()
                            .find(|l| l.name == *seg_name && l.parent == Some(parent))
                            .map(|l| l.id);
                        let id = existing.unwrap_or_else(|| {
                            self.create_layer(seg_name.clone(), seg_col, Some(parent))
                        });
                        group_layers.insert(key, id);
                        id
                    }
                };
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
                self.records.push(EntityRecord {
                    id,
                    guid,
                    name,
                    kind,
                    layer: object_layer,
                    visible: geo.is_visible(),
                    locked: false,
                    face_color: None,
                    edge_color: None,
                    alpha: None,
                    text: None,
                    text_size_pt: None,
                });
            }
        }
        self.rebuild_record_index();
        self.sync_clipping_planes();
        self.bump_revision();
    }

    /// Update `pkt.instances`, `pkt.world_translations_mm`, and `pkt.solid_min_z_mm` in `O(records)`.
    pub fn refresh_packet_instances(&self, pkt: &mut laika_viewer_render::ScenePacket) -> bool {
        let n = self.records.len();
        if pkt.instances.len() != n
            || pkt.world_translations_mm.len() != n
            || pkt.local_bounds.len() != n
        {
            return false;
        }
        let world_xforms = self.session.world_xforms();
        let vis_layers = self.layer_visibility_map();
        let sel_set: HashSet<_> = self.selection.selected.iter().copied().collect();
        let mut solid_min_z: Option<f64> = None;
        for (row, rec) in self.records.iter().enumerate() {
            let raw_xf = world_xforms
                .get(&rec.guid)
                .cloned()
                .unwrap_or_else(Xform::identity);
            let lo_orig = pkt.local_origins_mm.get(row).copied().unwrap_or([0.0; 3]);
            let xf = if lo_orig == [0.0; 3] {
                raw_xf
            } else {
                &raw_xf * &Xform::translation(lo_orig[0], lo_orig[1], lo_orig[2])
            };
            let (model, wt) = split_world_xform(&xf);
            (pkt.instances[row].model, pkt.world_translations_mm[row]) = (model, wt);
            let prev_flags = pkt.instances[row].flags;
            let was_hidden = (prev_flags & FLAG_HIDDEN) != 0;
            let vis = self
                .session
                .get_object(&rec.guid)
                .is_some_and(Geometry::is_visible);
            let now_hidden =
                !vis_layers.get(&rec.layer).copied().unwrap_or(true) || !vis || !rec.visible;
            let is_trans_row = rec.alpha.is_some_and(|a| {
                let c = a.clamp(0.0, 1.0);
                c > 0.001 && c < 0.999
            });
            if pkt.has_translucent && is_trans_row && was_hidden != now_hidden {
                return false;
            }
            let mut flags = prev_flags
                & !(FLAG_SELECTED
                    | FLAG_HOVERED
                    | FLAG_HIDDEN
                    | FLAG_FACE_OVERRIDE
                    | FLAG_EDGE_OVERRIDE);
            if now_hidden {
                flags |= FLAG_HIDDEN;
            }
            if sel_set.contains(&rec.id) {
                flags |= FLAG_SELECTED;
            } else if self.selection.hovered == Some(rec.id) {
                flags |= FLAG_HOVERED;
            }
            if let Some([r, g, b, a]) = rec.face_color {
                flags |= FLAG_FACE_OVERRIDE;
                pkt.instances[row].tint_rgba = [r, g, b, a].map(|v| f32::from(v) / 255.0);
            } else {
                pkt.instances[row].tint_rgba = [1.0; 4];
            }
            if let Some([r, g, b, _]) = rec.edge_color {
                flags |= FLAG_EDGE_OVERRIDE;
                let [rf, gf, bf] = [r, g, b].map(|v| f32::from(v) / 255.0);
                pkt.instances[row].reserved[1] = rf;
                pkt.instances[row].reserved[2] = gf;
                pkt.instances[row].reserved[3] = bf;
            } else {
                pkt.instances[row].reserved[1] = 0.0;
                pkt.instances[row].reserved[2] = 0.0;
                pkt.instances[row].reserved[3] = 0.0;
            }
            pkt.instances[row].flags = flags;
            if (flags & FLAG_HIDDEN) == 0
                && pkt.solid_rows.get(row).copied().unwrap_or(false)
                && let Some((lo, _)) = pkt.row_world_bounds(row)
            {
                solid_min_z = Some(solid_min_z.map_or(lo[2], |cur| cur.min(lo[2])));
            }
        }
        (pkt.solid_min_z_mm, pkt.revision) = (solid_min_z, self.revision);
        true
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use laika_rs::{BRep, Primitives};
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
        assert!(!pkt.nurbs.surfaces.is_empty() && !pkt.nurbs.curves.is_empty());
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

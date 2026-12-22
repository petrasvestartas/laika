//! `Session` tree-to-layer loader for objects and instances (`load_session`) and GPU
//! section-plane integration tests.

use crate::document::{Document, EntityRecord};
use crate::world::{row_guids, row_label};
use laika_rs::{Color, Geometry, Session};
use laika_viewer_model::{EntityId, LayerId, Rgba8};
use std::collections::HashMap;

impl Document {
    /// Replace `self.session` from an imported `laika_rs::Session` and index all live objects.
    pub fn load_session(&mut self, session: Session, layer: LayerId) {
        self.park_wholesale_session();
        self.batch_cache.borrow_mut().clear();
        self.session = session;
        self.records.clear();
        self.arrays.map.clear();
        self.selection.clear();
        self.next_entity = 1;
        let colour = self
            .layer(layer)
            .map_or(Rgba8::rgb(212, 212, 208), |l| l.color);
        let mut group_layers: HashMap<String, LayerId> = HashMap::new();
        for guid in row_guids(&self.session) {
            let mut path: Vec<(String, Option<Rgba8>)> = Vec::new();
            if let Some(node) = self.session.get_node(&guid) {
                for group in node.borrow().ancestors().iter().rev().skip(1) {
                    let g = group.borrow();
                    let object_name = self.session.get_object(&g.name).map(Geometry::name);
                    let seg = match object_name {
                        Some(name) if !name.is_empty() && !name.starts_with("my_") => {
                            name.to_owned()
                        }
                        _ => g.name.clone(),
                    };
                    let byte = |channel: f32| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
                    let to_rgb = |c: &Color| Rgba8::rgb(byte(c.r), byte(c.g), byte(c.b));
                    let gc = g.color.as_ref().map(to_rgb);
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
                let names: Vec<&str> = path[..depth].iter().map(|(n, _)| n.as_str()).collect();
                let key = names.join("/");
                let (seg_name, seg_col) = (&path[depth - 1].0, path[depth - 1].1.unwrap_or(colour));
                let parent = object_layer;
                object_layer = match group_layers.get(&key).copied() {
                    Some(id) => id,
                    None => {
                        let existing = self
                            .layers
                            .iter()
                            .find(|l| l.name == *seg_name && l.parent == Some(parent));
                        let id = match existing {
                            Some(found) => found.id,
                            None => self.create_layer(seg_name.clone(), seg_col, Some(parent)),
                        };
                        group_layers.insert(key, id);
                        id
                    }
                };
            }
            if let Some((kind, raw_name, visible)) = row_label(&self.session, &guid) {
                let id = EntityId(self.next_entity);
                self.next_entity += 1;
                let name = if raw_name.is_empty() || raw_name.starts_with("my_") {
                    format!("{kind}_{}", id.0)
                } else {
                    raw_name.to_owned()
                };
                self.records.push(EntityRecord {
                    id,
                    guid,
                    name,
                    kind: kind.to_owned(),
                    layer: object_layer,
                    visible,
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
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use laika_rs::{BRep, Primitives, Xform};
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
        let out_dir = match std::env::var_os("CARGO_TARGET_DIR") {
            Some(dir) => PathBuf::from(dir),
            None => Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"),
        };
        std::fs::create_dir_all(&out_dir).unwrap();
        std::fs::write(
            out_dir.join("tutorial-06-section.png"),
            encode_rgba_png(640, 360, &rgba).unwrap(),
        )
        .unwrap();
    }
}

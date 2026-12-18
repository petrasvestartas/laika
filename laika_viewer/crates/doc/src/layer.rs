//! Hierarchical CAD `Layer` table with independent parent/child visibility lamps,
//! inherited locking, `Rgba8` colour synchronization, subtree deletion, and duplication.

use crate::document::{Document, EntityRecord};
use laika_viewer_model::{EntityId, Error, LayerId, Result, Rgba8, ThemeTokens};
use serde::{Deserialize, Serialize};

/// Named organizational layer inside `Document`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layer {
    pub id: LayerId,
    pub name: String,
    pub parent: Option<LayerId>,
    pub visible: bool,
    pub locked: bool,
    pub color: Rgba8,
}

impl Layer {
    pub fn default_root(tokens: &ThemeTokens) -> Self {
        Self {
            id: LayerId::DEFAULT,
            name: "Default".to_owned(),
            parent: None,
            visible: true,
            locked: false,
            color: tokens.surface_clay,
        }
    }
}

impl Document {
    /// Bounded hierarchy depth (`0` for root layers, capped at `32` hops).
    pub fn layer_depth(&self, mut id: LayerId) -> usize {
        let mut depth = 0_usize;
        for _ in 0..32 {
            let Some(parent) = self.layer(id).and_then(|l| l.parent) else {
                break;
            };
            if self.layer(parent).is_none() {
                break;
            }
            depth += 1;
            id = parent;
        }
        depth
    }

    /// Collect `root` and all transitive child `LayerId`s in pre-order (bounded at `4,096` layers).
    pub fn descendant_layers(&self, root: LayerId) -> Vec<LayerId> {
        let mut out = Vec::new();
        let mut stack = vec![root];
        while let Some(curr) = stack.pop() {
            if out.contains(&curr) || out.len() >= 4_096 {
                continue;
            }
            out.push(curr);
            let mut children: Vec<LayerId> = self
                .layers
                .iter()
                .filter(|l| l.parent == Some(curr))
                .map(|l| l.id)
                .collect();
            children.reverse();
            stack.extend(children);
        }
        out
    }

    /// Set `layer.color` and clear its objects' `TreeNode` colours so imported solids show the swatch.
    pub fn set_layer_color_and_sync(&mut self, id: LayerId, color: Rgba8) -> Result<()> {
        let sub = self.descendant_layers(id);
        let Some(layer) = self.layer_mut(id) else {
            return Err(Error::not_found(format!("LayerId({}) not found", id.0)));
        };
        layer.color = color;
        let guids: Vec<String> = self
            .records
            .iter()
            .filter(|r| sub.contains(&r.layer))
            .map(|r| r.guid.clone())
            .collect();
        for guid in guids {
            if let Some(node) = self.session.get_node(&guid) {
                let _ = self.session.set_node_color(&node, None);
            }
        }
        self.bump_revision();
        Ok(())
    }

    /// Delete `id`, all of its sublayers, and all objects assigned to those layers.
    pub fn delete_layer_tree(&mut self, id: LayerId) -> Result<usize> {
        if id == LayerId::DEFAULT {
            return Err(Error::invalid("cannot delete the Default root layer"));
        }
        if self.layer(id).is_none() {
            return Err(Error::not_found(format!("LayerId({}) not found", id.0)));
        }
        if self.layers.len() <= 1 {
            return Err(Error::invalid("document must retain at least one layer"));
        }
        let parent_fallback = self
            .layer(id)
            .and_then(|l| l.parent)
            .unwrap_or(LayerId::DEFAULT);
        let doomed = self.descendant_layers(id);
        let session = &mut self.session;
        self.records.retain(|r| {
            let doomed_rec = doomed.contains(&r.layer);
            if doomed_rec {
                session.remove_object(&r.guid);
            }
            !doomed_rec
        });
        self.rebuild_record_index();
        let id_map = &self.id_index;
        self.selection.selected.retain(|s| id_map.contains_key(s));
        let before = self.layers.len();
        self.layers.retain(|l| !doomed.contains(&l.id));
        if doomed.contains(&self.active_layer) {
            self.active_layer = if self.layer(parent_fallback).is_some() {
                parent_fallback
            } else {
                self.layers
                    .first()
                    .map_or(LayerId::DEFAULT, |first| first.id)
            };
        }
        self.sync_clipping_planes();
        self.bump_revision();
        Ok(before.saturating_sub(self.layers.len()))
    }

    /// Duplicate `id` (plus its sublayers and live objects) under the same parent.
    pub fn duplicate_layer(&mut self, id: LayerId) -> Result<LayerId> {
        let Some(src_root) = self.layer(id).cloned() else {
            return Err(Error::not_found(format!("LayerId({}) not found", id.0)));
        };
        let subtree = self.descendant_layers(id);
        let mut id_map: Vec<(LayerId, LayerId)> = Vec::with_capacity(subtree.len());
        for &old_lid in &subtree {
            let Some(old) = self.layer(old_lid).cloned() else {
                continue;
            };
            let new_parent = if old_lid == id {
                src_root.parent
            } else {
                old.parent.and_then(|p| {
                    id_map
                        .iter()
                        .find_map(|&(k, v)| (k == p).then_some(v))
                        .or(Some(p))
                })
            };
            let new_name = if old_lid == id {
                format!("{} Copy", old.name)
            } else {
                old.name
            };
            let new_lid = self.create_layer(new_name, old.color, new_parent);
            if let Some(created) = self.layer_mut(new_lid) {
                created.visible = old.visible;
                created.locked = false;
            }
            id_map.push((old_lid, new_lid));
        }
        let source_records: Vec<EntityRecord> = self
            .records
            .iter()
            .filter(|r| subtree.contains(&r.layer))
            .cloned()
            .collect();
        for rec in source_records {
            let Some(&(_, dst_layer)) = id_map.iter().find(|&&(k, _)| k == rec.layer) else {
                continue;
            };
            let Some(source) = self.session.get_object(&rec.guid).cloned() else {
                continue;
            };
            let new_eid = EntityId(self.next_entity);
            self.next_entity += 1;
            let new_guid = format!("{}-copy-{}", rec.guid, new_eid.0);
            let xf = self.session.world_xform(&rec.guid);
            insert_geometry_copy(self, &source, &new_guid);
            self.session.set_xform(&new_guid, xf);
            self.records.push(EntityRecord {
                id: new_eid,
                guid: new_guid,
                name: format!("{} Copy", rec.name),
                kind: rec.kind,
                layer: dst_layer,
                visible: rec.visible,
                locked: rec.locked,
                face_color: rec.face_color,
                edge_color: rec.edge_color,
                alpha: rec.alpha,
                text: rec.text,
                text_size_pt: rec.text_size_pt,
            });
        }
        let new_root = id_map.first().map_or(id, |&(_, v)| v);
        self.active_layer = new_root;
        self.rebuild_record_index();
        self.bump_revision();
        Ok(new_root)
    }
}

/// Add `source` under `guid`, drawn from `source`'s cached batches.
fn insert_geometry_copy(doc: &mut Document, source: &laika_rs::Geometry, guid: &str) {
    use laika_rs::Geometry as G;
    let (mut geo, session) = (source.clone(), &mut doc.session);
    geo.set_guid(guid);
    match geo {
        G::Point(g) => _ = session.add_point((*g).clone(), None),
        G::Line(g) => _ = session.add_line((*g).clone(), None),
        G::Plane(g) => _ = session.add_plane((*g).clone(), None),
        G::OBB(g) => _ = session.add_obb((*g).clone()),
        G::Polyline(g) => _ = session.add_polyline((*g).clone(), None),
        G::PointCloud(g) => _ = session.add_pointcloud((*g).clone(), None),
        G::Mesh(g) => _ = session.add_mesh((*g).clone(), None),
        G::NurbsCurve(g) => _ = session.add_nurbscurve((*g).clone(), None),
        G::NurbsSurface(g) => _ = session.add_nurbssurface((*g).clone(), None),
        G::BRep(g) => _ = session.add_brep((*g).clone(), None),
        G::Element(g) => _ = session.add_element((*g).clone(), None),
    }
    if let Some(copy) = doc.session.get_object(guid) {
        doc.batch_cache.get_mut().share(source, copy);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_rs::BRep;

    #[test]
    fn parent_lamp_hides_descendants_without_overwriting_child_lamp_state() {
        let mut doc = Document::new();
        let parent = doc.create_layer("Assembly", Rgba8::rgb(200, 160, 120), None);
        let child = doc.create_layer("Beams", Rgba8::rgb(60, 170, 100), Some(parent));
        doc.active_layer = child;
        doc.add_brep(BRep::create_box(100.0, 100.0, 100.0), "BeamA")
            .unwrap();

        doc.layer_mut(parent).unwrap().visible = false;
        assert!(doc.layer(child).unwrap().visible);
        assert!(!doc.is_layer_visible(child));

        doc.layer_mut(parent).unwrap().visible = true;
        assert!(doc.is_layer_visible(child));

        let dup = doc.duplicate_layer(parent).unwrap();
        assert_eq!(doc.records.len(), 2);
        assert!(doc.delete_layer_tree(dup).unwrap() >= 2);
        assert_eq!(doc.records.len(), 1);
    }

    #[test]
    fn layer_delete_and_duplicate_keep_o1_record_indexes_exact() {
        let exact = |doc: &Document| {
            doc.records.iter().enumerate().all(|(i, r)| {
                doc.id_index.get(&r.id) == Some(&i) && doc.guid_index.get(&r.guid) == Some(&i)
            })
        };
        let mut doc = Document::new();
        let a = doc.create_layer("A", Rgba8::rgb(1, 2, 3), None);
        let b = doc.create_layer("B", Rgba8::rgb(4, 5, 6), None);
        for (layer, x) in [(a, 0.0), (b, 1.0), (b, 2.0)] {
            doc.active_layer = layer;
            doc.add_point(laika_rs::Point::new(x, 0.0, 0.0), "p");
        }
        doc.duplicate_layer(b).unwrap();
        assert!(exact(&doc), "copies missing from indexes");
        doc.delete_layer_tree(a).unwrap();
        assert_eq!(doc.records.len(), 4);
        assert!(exact(&doc), "shifted rows stale in indexes");
    }
}

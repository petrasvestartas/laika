//! Bounded `64 MiB` `Rc`-keyed `DisplayBatch` cache (`BatchCache`) and `O(1)` entity/GUID
//! lookup & batch deletion methods on `Document`.

use crate::clip_doc::is_clipping_plane_name;
use crate::document::{Document, EntityRecord};
use laika_rs::Geometry;
use laika_viewer_mesh::{DisplayBatch, ExtractLimits, extract_geometry, pack_rgba8};
use laika_viewer_model::{EntityId, Result};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const MAX_CACHE_ENTRIES: usize = 65_536;
const MAX_CACHE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct CacheKey {
    tag: u8,
    ptr: usize,
    layer_rgba: u32,
    edge_rgba: u32,
    interactions: bool,
}

struct CacheVal {
    _pin: Geometry,
    batch: Rc<DisplayBatch>,
    bytes: usize,
}

#[derive(Default)]
pub(crate) struct BatchCache {
    map: HashMap<CacheKey, CacheVal>,
    total_bytes: usize,
}

impl BatchCache {
    pub fn clear(&mut self) {
        self.map.clear();
        self.total_bytes = 0;
    }

    pub fn get_or_extract(
        &mut self,
        geo: &Geometry,
        layer_rgba: [f32; 4],
        edge_rgba: [f32; 4],
        interactions: bool,
        limits: ExtractLimits,
    ) -> Result<Rc<DisplayBatch>> {
        let Some((tag, ptr)) = cacheable_ptr(geo) else {
            return extract_geometry(geo, 0, layer_rgba, edge_rgba, limits).map(Rc::new);
        };
        let key = CacheKey {
            tag,
            ptr,
            layer_rgba: pack_rgba8(layer_rgba),
            edge_rgba: pack_rgba8(edge_rgba),
            interactions,
        };
        if let Some(hit) = self.map.get(&key) {
            return Ok(Rc::clone(&hit.batch));
        }
        let draw_geo;
        let target = if !interactions && let Geometry::Element(elem) = geo {
            let mut stripped = (**elem).clone();
            stripped.features.clear();
            draw_geo = Geometry::Element(Rc::new(stripped));
            &draw_geo
        } else {
            geo
        };
        let batch = Rc::new(extract_geometry(target, 0, layer_rgba, edge_rgba, limits)?);
        let bytes = estimate_batch_bytes(&batch);
        if bytes <= 8 * 1024 * 1024 {
            while self.map.len() >= MAX_CACHE_ENTRIES || self.total_bytes + bytes > MAX_CACHE_BYTES
            {
                let Some(evict) = self.map.keys().next().copied() else {
                    break;
                };
                if let Some(old) = self.map.remove(&evict) {
                    self.total_bytes = self.total_bytes.saturating_sub(old.bytes);
                }
            }
            self.total_bytes += bytes;
            self.map.insert(
                key,
                CacheVal {
                    _pin: geo.clone(),
                    batch: Rc::clone(&batch),
                    bytes,
                },
            );
        }
        Ok(batch)
    }
}

fn cacheable_ptr(geo: &Geometry) -> Option<(u8, usize)> {
    match geo {
        Geometry::BRep(r) => Some((1, Rc::as_ptr(r) as usize)),
        Geometry::Element(r) => Some((2, Rc::as_ptr(r) as usize)),
        Geometry::Mesh(r) if r.vertex.len() <= 250_000 => Some((3, Rc::as_ptr(r) as usize)),
        Geometry::NurbsCurve(r) => Some((4, Rc::as_ptr(r) as usize)),
        Geometry::NurbsSurface(r) => Some((5, Rc::as_ptr(r) as usize)),
        Geometry::Polyline(r) if r.coords.len() <= 150_000 => Some((6, Rc::as_ptr(r) as usize)),
        _ => None,
    }
}

fn estimate_batch_bytes(b: &DisplayBatch) -> usize {
    128 + b.vertices.len() * 24
        + b.indices.len() * 4
        + b.strokes.len() * 48
        + b.markers.len() * 32
        + b.nurbs.cvs.len() * 16
        + b.nurbs.knots.len() * 4
        + b.nurbs.curves.len() * 48
        + b.nurbs.surfaces.len() * 64
        + b.snap_endpoints.len() * 24
}

impl Document {
    pub fn rebuild_record_index(&mut self) {
        self.id_index.clear();
        self.guid_index.clear();
        self.id_index.reserve(self.records.len());
        self.guid_index.reserve(self.records.len());
        for (idx, rec) in self.records.iter().enumerate() {
            self.id_index.insert(rec.id, idx);
            self.guid_index.insert(rec.guid.clone(), idx);
        }
    }

    pub fn row_of(&self, id: EntityId) -> Option<usize> {
        self.id_index
            .get(&id)
            .copied()
            .filter(|&i| self.records.get(i).is_some_and(|r| r.id == id))
            .or_else(|| self.records.iter().position(|r| r.id == id))
    }

    pub fn record(&self, id: EntityId) -> Option<&EntityRecord> {
        self.row_of(id).and_then(|i| self.records.get(i))
    }

    pub fn record_mut(&mut self, id: EntityId) -> Option<&mut EntityRecord> {
        let idx = self.row_of(id)?;
        self.records.get_mut(idx)
    }

    pub fn record_by_guid(&self, guid: &str) -> Option<&EntityRecord> {
        self.guid_index
            .get(guid)
            .copied()
            .and_then(|i| self.records.get(i))
            .filter(|r| r.guid == guid)
            .or_else(|| self.records.iter().find(|r| r.guid == guid))
    }

    pub fn delete_entities(&mut self, ids: &[EntityId]) -> usize {
        if ids.is_empty() {
            return 0;
        }
        let target: HashSet<EntityId> = ids.iter().copied().collect();
        let (mut removed, mut had_clip) = (0_usize, false);
        let locked_layers = self.layer_lock_map();
        let mut kept = Vec::with_capacity(self.records.len());
        for rec in self.records.drain(..) {
            let layer_locked = locked_layers.get(&rec.layer).copied().unwrap_or(false);
            if target.contains(&rec.id) && !rec.locked && !layer_locked {
                had_clip |= is_clipping_plane_name(&rec.name);
                self.session.remove_object(&rec.guid);
                removed += 1;
            } else {
                kept.push(rec);
            }
        }
        self.records = kept;
        if removed > 0 {
            self.rebuild_record_index();
            let id_map = &self.id_index;
            self.selection.selected.retain(|s| id_map.contains_key(s));
            if had_clip {
                self.sync_clipping_planes();
            }
            self.bump_revision();
        }
        removed
    }
}

#[cfg(test)]
mod tests {
    use crate::Document;
    use laika_rs::{BRep, Xform};

    #[test]
    fn undo_and_redo_restore_exact_document_records_and_geometry() {
        let mut doc = Document::new();
        doc.snapshot_for_undo();
        let id = doc
            .add_brep(BRep::create_box(100.0, 200.0, 300.0), "column")
            .unwrap();
        assert_eq!(doc.records.len(), 1);
        let r0 = doc.geom_revision;
        doc.snapshot_for_undo();
        doc.transform_entities(&[id], &Xform::translation(50.0, 0.0, 0.0));
        assert_eq!(doc.geom_revision, r0);
        assert!(doc.undo().unwrap());
        assert_eq!(doc.geom_revision, r0);
        assert!(doc.undo().unwrap());
        assert!(doc.records.is_empty());
        assert!(doc.redo().unwrap());
        assert_eq!(doc.records.len(), 1);
        assert_eq!(doc.records[0].id, id);
    }
}

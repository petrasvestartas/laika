//! Bounded `256 MiB` shape-keyed `DisplayBatch` cache (`BatchCache`) and `O(1)` entity/GUID
//! lookup & batch deletion methods on `Document`.

use crate::clip_doc::is_clipping_plane_name;
use crate::document::{Document, EntityRecord};
use laika_rs::Geometry;
use laika_viewer_mesh::{DisplayBatch, ExtractLimits, extract_geometry, pack_rgba8};
use laika_viewer_model::{EntityId, Result};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const MAX_SHAPES: usize = 1 << 20;
const MAX_CACHE_BYTES: usize = 256 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct BatchKey {
    shape: u64,
    layer_rgba: u32,
    edge_rgba: u32,
    interactions: bool,
}

/// `pin` keeps the keyed `Rc` alive, so a freed address can never alias other geometry.
struct Shape {
    pin: Geometry,
    id: u64,
}

struct Cached {
    batch: Rc<DisplayBatch>,
    bytes: usize,
    pass: u64,
}

/// Geometry `Rc` -> shape id -> `DisplayBatch`: copies and instances share one shape, so one tessellation.
#[derive(Default)]
pub(crate) struct BatchCache {
    shapes: HashMap<(u8, usize), Shape>,
    batches: HashMap<BatchKey, Cached>,
    next_shape: u64,
    total_bytes: usize,
    pass: u64,
    credit: usize,
}

impl BatchCache {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    #[cfg(test)]
    pub fn batch_count(&self) -> usize {
        self.batches.len()
    }

    /// Start a packet build; batches unused for a whole build become evictable.
    pub fn begin_pass(&mut self) {
        self.pass += 1;
    }

    /// Draw `copy` with the batches of `source` (same shape, new guid); a temporary `source` is skipped.
    pub fn share(&mut self, source: &Geometry, copy: &Geometry) {
        let (Some((src, refs)), Some((dst, _))) = (cacheable(source), cacheable(copy)) else {
            return;
        };
        if (refs > 1 || self.shapes.contains_key(&src))
            && let Some(id) = self.shape(src, source, None)
        {
            self.shape(dst, copy, Some(id));
        }
    }

    /// Shape id of `geo`, registered as `reuse` (else a fresh id) when first seen.
    fn shape(&mut self, key: (u8, usize), geo: &Geometry, reuse: Option<u64>) -> Option<u64> {
        if let Some(s) = self.shapes.get(&key) {
            return Some(s.id);
        }
        if !self.room(|c| c.shapes.len() < MAX_SHAPES) {
            return None;
        }
        self.next_shape += 1;
        let (pin, id) = (geo.clone(), reuse.unwrap_or(self.next_shape));
        self.shapes.insert(key, Shape { pin, id });
        Some(id)
    }

    /// Whether `fits` holds, after an amortised sweep of dead shapes and batches idle for a full build.
    fn room(&mut self, fits: impl Fn(&Self) -> bool) -> bool {
        if fits(self) {
            return true;
        }
        if self.credit > 0 {
            self.credit -= 1;
            return false;
        }
        self.shapes
            .retain(|_, s| cacheable(&s.pin).is_some_and(|(_, refs)| refs > 1));
        let live: HashSet<u64> = self.shapes.values().map(|s| s.id).collect();
        let (pass, mut freed) = (self.pass, 0);
        self.batches.retain(|k, c| {
            let keep = live.contains(&k.shape) && c.pass + 1 >= pass;
            freed += if keep { 0 } else { c.bytes };
            keep
        });
        self.total_bytes = self.total_bytes.saturating_sub(freed);
        self.credit = self.batches.len() / 2 + 64;
        fits(self)
    }

    pub fn get_or_extract(
        &mut self,
        geo: &Geometry,
        layer_rgba: [f32; 4],
        edge_rgba: [f32; 4],
        interactions: bool,
        limits: ExtractLimits,
    ) -> Result<Rc<DisplayBatch>> {
        let shape = cacheable(geo).and_then(|(geo_key, _)| self.shape(geo_key, geo, None));
        let key = shape.map(|shape| BatchKey {
            shape,
            layer_rgba: pack_rgba8(layer_rgba),
            edge_rgba: pack_rgba8(edge_rgba),
            interactions,
        });
        if let Some(hit) = key.and_then(|k| self.batches.get_mut(&k)) {
            hit.pass = self.pass;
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
        if let Some(key) = key
            && bytes <= 8 * 1024 * 1024
            && self.room(|c| c.total_bytes + bytes <= MAX_CACHE_BYTES)
        {
            self.total_bytes += bytes;
            let pass = self.pass;
            let batch = Rc::clone(&batch);
            self.batches.insert(key, Cached { batch, bytes, pass });
        }
        Ok(batch)
    }
}

/// `((kind tag, Rc address), strong count)` of a cacheable geometry.
fn cacheable(geo: &Geometry) -> Option<((u8, usize), usize)> {
    fn id<T>(tag: u8, r: &Rc<T>) -> Option<((u8, usize), usize)> {
        Some(((tag, Rc::as_ptr(r) as usize), Rc::strong_count(r)))
    }
    match geo {
        Geometry::BRep(r) => id(1, r),
        Geometry::Element(r) => id(2, r),
        Geometry::Mesh(r) if r.vertex.len() <= 250_000 => id(3, r),
        Geometry::NurbsCurve(r) => id(4, r),
        Geometry::NurbsSurface(r) => id(5, r),
        Geometry::Polyline(r) if r.coords.len() <= 150_000 => id(6, r),
        _ => None,
    }
}

fn estimate_batch_bytes(b: &DisplayBatch) -> usize {
    128 + b.vertices.len() * 24
        + b.indices.len() * 4
        + b.strokes.len() * 48
        + b.markers.len() * 32
        + b.cloud_nodes.len() * 20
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
        if let Some(&row) = self.id_index.get(&id)
            && let Some(rec) = self.records.get(row)
            && rec.id == id
        {
            return Some(row);
        }
        // The index can be stale: fall back to a search.
        self.records.iter().position(|r| r.id == id)
    }

    pub fn record(&self, id: EntityId) -> Option<&EntityRecord> {
        self.row_of(id).and_then(|i| self.records.get(i))
    }

    pub fn record_mut(&mut self, id: EntityId) -> Option<&mut EntityRecord> {
        let idx = self.row_of(id)?;
        self.records.get_mut(idx)
    }

    pub fn record_by_guid(&self, guid: &str) -> Option<&EntityRecord> {
        if let Some(&row) = self.guid_index.get(guid)
            && let Some(rec) = self.records.get(row)
            && rec.guid == guid
        {
            return Some(rec);
        }
        self.records.iter().find(|r| r.guid == guid)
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
            self.prune_to_records();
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

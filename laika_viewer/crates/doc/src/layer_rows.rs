//! Layer -> packet rows index: a layer lamp marks only that layer's record rows and array copy
//! rows instead of scanning every record. `register_object` appends to it; any other structure
//! or layer change advances `geom_revision`, and the next lookup rebuilds it in one pass.

use crate::document::Document;
use laika_viewer_model::{EntityId, LayerId};
use std::collections::HashMap;

/// Record rows as coalesced `[start, end)` ranges and arrays per layer, exact while `key`
/// equals `(geom_revision, records)`.
#[derive(Default)]
pub(crate) struct LayerRows {
    key: (u64, usize),
    records: HashMap<LayerId, Vec<[u32; 2]>>,
    arrays: HashMap<LayerId, Vec<EntityId>>,
    /// Benchmarks switch the index off to measure the record scan it replaces.
    #[cfg(test)]
    pub off: bool,
}

impl LayerRows {
    fn push_row(&mut self, layer: LayerId, row: u32) {
        let ranges = self.records.entry(layer).or_default();
        match ranges.last_mut() {
            Some(last) if last[1] == row => last[1] += 1,
            _ => ranges.push([row, row + 1]),
        }
    }

    /// Append record `row` on `layer` when the index was exact before it (`geom` is the revision
    /// before `register_object` bumps it).
    pub fn append(&mut self, geom: u64, row: usize, layer: LayerId) {
        if self.key == (geom, row) {
            self.push_row(layer, row as u32);
            self.key = (geom.wrapping_add(1).max(1), row + 1);
        }
    }
}

impl Document {
    fn layer_rows_fresh(&self, idx: &mut LayerRows) {
        let key = (self.geom_revision, self.records.len());
        if idx.key == key {
            return;
        }
        idx.records.clear();
        idx.arrays.clear();
        for (r, rec) in self.records.iter().enumerate() {
            idx.push_row(rec.layer, r as u32);
            if self.is_instance_array(rec.id) {
                idx.arrays.entry(rec.layer).or_default().push(rec.id);
            }
        }
        idx.key = key;
    }

    /// Packet rows drawn on any of `layers`, or `None` beyond `cap` rows (refresh whole).
    pub(crate) fn rows_on_layers(&self, layers: &[LayerId], cap: usize) -> Option<Vec<u32>> {
        let Ok(mut idx) = self.arrays.layer_rows.try_borrow_mut() else {
            return self.scan_layer_rows(layers, cap);
        };
        #[cfg(test)]
        if idx.off {
            return self.scan_layer_rows(layers, cap);
        }
        self.layer_rows_fresh(&mut idx);
        let spans = self.array_rows();
        let mut out = Vec::new();
        for l in layers {
            for &[a, b] in idx.records.get(l).into_iter().flatten() {
                out.extend(a..b);
            }
            for &id in idx.arrays.get(l).into_iter().flatten() {
                if let Some(s) = spans.span_of(id) {
                    out.extend(s.first_row..s.first_row + s.count);
                }
            }
            if out.len() > cap {
                return None;
            }
        }
        Some(out)
    }

    /// The record scan the index replaces (`O(records)` per layer toggle).
    fn scan_layer_rows(&self, layers: &[LayerId], cap: usize) -> Option<Vec<u32>> {
        let spans = self.array_rows();
        let mut out = Vec::new();
        for (r, rec) in self.records.iter().enumerate() {
            if layers.contains(&rec.layer) {
                out.push(r as u32);
                if let Some(s) = spans.span_of(rec.id) {
                    out.extend(s.first_row..s.first_row + s.count);
                }
                if out.len() > cap {
                    return None;
                }
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use crate::Document;
    use laika_rs::{BRep, Geometry, Xform};
    use laika_viewer_model::{InstanceArray, LayerId, Rgba8};
    use std::rc::Rc;

    #[test]
    fn layer_index_follows_appends_reassignments_and_arrays() {
        let mut doc = Document::new();
        let a = doc.create_layer("A", Rgba8::rgb(1, 2, 3), None);
        for i in 0..6 {
            doc.active_layer = if i % 2 == 0 { a } else { LayerId::DEFAULT };
            doc.add_brep(BRep::create_box(1.0, 1.0, 1.0), "b").unwrap();
        }
        assert_eq!(doc.rows_on_layers(&[a], 100), Some(vec![0, 2, 4]));
        doc.add_brep(BRep::create_box(1.0, 1.0, 1.0), "b").unwrap();
        let exact = (doc.geom_revision, doc.records.len());
        assert_eq!(
            doc.arrays.layer_rows.borrow().key,
            exact,
            "appended in place"
        );
        assert_eq!(doc.rows_on_layers(&[a], 100), Some(vec![0, 2, 4]));
        doc.records[1].layer = a;
        doc.bump_revision();
        let box_geo = Geometry::BRep(Rc::new(BRep::create_box(2.0, 2.0, 2.0)));
        let t = Xform::translation(5.0, 0.0, 0.0).m;
        let arr = InstanceArray::new(vec![t; 3]).unwrap();
        doc.add_instance_array(box_geo, arr, "arr", a).unwrap();
        let rows = doc.rows_on_layers(&[a], 100).unwrap();
        assert_eq!(rows, vec![0, 1, 2, 4, 7, 8, 9, 10]);
        assert_eq!(rows, doc.scan_layer_rows(&[a], 100).unwrap());
        assert_eq!(doc.rows_on_layers(&[a], 4), None);
    }
}

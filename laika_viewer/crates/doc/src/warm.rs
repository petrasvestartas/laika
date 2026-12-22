//! Resumable tessellation: `prepare_shapes` fills the `BatchCache` a few rows at a time, so a page
//! can load a large scene over several frames instead of freezing in `build_scene_packet`.

use crate::cache::{BatchCache, cacheable};
use crate::document::Document;
use crate::world::{node_rgba, row_geometry};
use laika_rs::Geometry;
use laika_viewer_mesh::{DisplayBatch, ExtractLimits, extract_geometry, push_element_features};
use laika_viewer_model::Result;

impl BatchCache {
    /// Element features are added to the cached plain solid, so switching them on is instant.
    pub fn extract(
        &mut self,
        geo: &Geometry,
        layer_rgba: [f32; 4],
        edge_rgba: [f32; 4],
        limits: ExtractLimits,
    ) -> Result<DisplayBatch> {
        if let Geometry::Element(element) = geo
            && limits.element_features
        {
            let mut plain = limits;
            plain.element_features = false;
            let solid = self.get_or_extract(geo, layer_rgba, edge_rgba, plain)?;
            // Far from the origin the solid was shifted, and its outlines must shift with it.
            if solid.local_origin_mm == [0.0; 3] {
                let mut batch = (*solid).clone();
                push_element_features(&mut batch, element, 0, limits)?;
                return Ok(batch);
            }
        }
        extract_geometry(geo, 0, layer_rgba, edge_rgba, limits)
    }
}

impl Document {
    /// Extraction caps plus the display settings that decide what is drawn of a shape.
    pub(crate) fn extract_limits(&self) -> ExtractLimits {
        ExtractLimits {
            element_features: self.display.element_interactions,
            ..ExtractLimits::default()
        }
    }

    /// Tessellate rows from `first_row` until `has_time` says no; returns the row to continue from.
    ///
    /// Each call prepares at least one row. `records.len()` means every row is ready.
    pub fn prepare_shapes(&self, first_row: usize, mut has_time: impl FnMut() -> bool) -> usize {
        let row_count = self.records.len();
        let limits = self.extract_limits();
        let edge_rgba = self.theme.edge_ink.to_f32_array();
        let mut cache = self.batch_cache.borrow_mut();
        for row in first_row..row_count {
            if cache.is_full() {
                return row_count;
            }
            let guid = &self.records[row].guid;
            let Some(geometry) = row_geometry(&self.session, guid) else {
                continue;
            };
            if cacheable(geometry).is_none() {
                continue;
            }
            let rgba = self.row_rgba(row);
            // A shape that fails here fails again in `build_scene_packet`, which draws it empty.
            let _ = cache.get_or_extract(geometry, rgba, edge_rgba, limits);
            if !has_time() {
                return row + 1;
            }
        }
        row_count
    }

    /// Surface colour of a row: its own, else its layer's, else the theme clay.
    fn row_rgba(&self, row: usize) -> [f32; 4] {
        let record = &self.records[row];
        if let Some(rgba) = node_rgba(&self.session, &record.guid) {
            return rgba;
        }
        match self.layer(record.layer) {
            Some(layer) => layer.color.to_f32_array(),
            None => self.theme.surface_clay.to_f32_array(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Document;
    use laika_rs::element::ElementFeature;
    use laika_rs::{BRep, Element, Geometry, Polyline, Session};
    use laika_viewer_model::LayerId;

    #[test]
    fn prepared_slices_build_the_same_packet_without_more_tessellation() {
        let mut session = Session::new("boxes");
        for i in 1..=5 {
            let size = f64::from(i) * 100.0;
            let _ = session.add_brep(BRep::create_box(size, size, size), None);
        }
        let mut whole = Document::new();
        whole.load_session(session.clone(), LayerId::DEFAULT);
        let mut sliced = Document::new();
        sliced.load_session(session, LayerId::DEFAULT);

        let mut next = 0;
        let mut calls = 0;
        while next < sliced.records.len() {
            next = sliced.prepare_shapes(next, || false);
            calls += 1;
        }
        assert_eq!(calls, 5, "one row per call when there is no time left");
        assert_eq!(sliced.batch_cache.borrow().batch_count(), 5);

        let a = whole.build_scene_packet().unwrap().0;
        let b = sliced.build_scene_packet().unwrap().0;
        assert_eq!(sliced.batch_cache.borrow().batch_count(), 5);
        assert_eq!(a.vertices, b.vertices);
        assert_eq!(a.indices, b.indices);
        assert_eq!(a.strokes, b.strokes);
        assert_eq!(Document::new().prepare_shapes(7, || true), 0);
    }

    #[test]
    fn element_features_are_hidden_until_switched_on() {
        let points = [[0.0, 0.0], [50.0, 0.0], [50.0, 50.0], [0.0, 0.0]];
        let outline = Polyline::new(
            points
                .map(|p| laika_rs::Point::new(p[0], p[1], 0.0))
                .to_vec(),
        );
        let mut beam = Element::from_brep(BRep::create_box(100.0, 100.0, 900.0), "beam");
        beam.add_feature(ElementFeature::new("cut", -1, vec![outline], "cut"));
        let beam = Geometry::Element(std::rc::Rc::new(beam));
        for distance_mm in [0.0, 1.0e6] {
            let shift = [distance_mm, 0.0, 0.0];
            let beam = laika_viewer_mesh::shift_geometry_f64(&beam, shift);
            let mut doc = Document::new();
            doc.add_geometry(beam.clone(), "beam", LayerId::DEFAULT)
                .unwrap();
            let hidden = doc.build_scene_packet().unwrap().0;
            doc.display.element_interactions = true;
            let shown = doc.build_scene_packet().unwrap().0;
            assert_eq!(shown.strokes.len(), hidden.strokes.len() + 3);
            // Adding outlines to the cached solid equals extracting both together.
            let rgba = doc.row_rgba(0);
            let ink = doc.theme.edge_ink.to_f32_array();
            let limits = doc.extract_limits();
            let whole = laika_viewer_mesh::extract_geometry(&beam, 0, rgba, ink, limits).unwrap();
            assert_eq!(shown.strokes, whole.strokes);
            assert_eq!(shown.vertices, whole.vertices);
            assert_eq!(shown.local_bounds.len(), 1);
        }
    }
}

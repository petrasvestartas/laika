//! Unit tests for Window/Crossing box selection, Liang–Barsky clipping, and `CPlane`
//! direct object dragging.

use crate::box_select::{BoxMode, segment_intersects_rect, select_entities_in_box};
use crate::object_drag::ObjectDragState;
use eframe::egui;
use laika_viewer_doc::Document;
use laika_viewer_geometry::StandardView;
use laika_viewer_geometry::laika_rs::{BRep, Line, Point};

#[test]
fn window_vs_crossing_and_liang_barsky_clipping_classify_objects_accurately() {
    let (r0, r1) = ([10.0, 10.0], [50.0, 50.0]);
    assert!(segment_intersects_rect([0.0, 30.0], [80.0, 30.0], r0, r1));
    assert!(segment_intersects_rect([20.0, 20.0], [30.0, 30.0], r0, r1));
    assert!(!segment_intersects_rect([0.0, 5.0], [80.0, 5.0], r0, r1));

    let mut doc = Document::new();
    doc.camera.set_standard_view(StandardView::Top);
    (
        doc.camera.orthographic,
        doc.camera.target_m,
        doc.camera.distance_m,
    ) = (true, [0.0; 3], 1.0);
    let inside = doc.add_line(
        Line::from_points(&Point::new(-40.0, -40.0, 0.0), &Point::new(40.0, 40.0, 0.0)),
        "in",
    );
    let across = doc.add_line(
        Line::from_points(&Point::new(-400.0, 0.0, 0.0), &Point::new(400.0, 0.0, 0.0)),
        "sp",
    );
    let (pkt, _, _) = doc.build_scene_packet().unwrap();
    let vp = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
    let b = egui::Rect::from_min_max(egui::pos2(300.0, 200.0), egui::pos2(500.0, 400.0));
    assert_eq!(
        select_entities_in_box(&doc, &pkt, vp, b, BoxMode::Window),
        vec![inside]
    );
    assert_eq!(
        select_entities_in_box(&doc, &pkt, vp, b, BoxMode::Crossing),
        vec![inside, across]
    );
}

#[test]
fn direct_object_drag_translates_along_cplane_and_records_single_undo_step() {
    let mut doc = Document::new();
    doc.camera.set_standard_view(StandardView::Top);
    (
        doc.camera.orthographic,
        doc.camera.target_m,
        doc.camera.distance_m,
    ) = (true, [0.0; 3], 1.0);
    let id = doc
        .add_brep(BRep::create_box(100.0, 100.0, 100.0), "Box")
        .unwrap();
    doc.selection.select_single(id, None);
    let (pkt, _, _) = doc.build_scene_packet().unwrap();
    let vp = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
    let mut drag = ObjectDragState::default();
    assert!(drag.try_start(egui::pos2(400.0, 300.0), vp, &mut doc, &pkt));
    assert!(drag.drag(egui::pos2(450.0, 300.0), vp, &mut doc, &pkt));
    assert!(drag.drag(egui::pos2(500.0, 300.0), vp, &mut doc, &pkt));
    assert!(drag.end(&mut doc).is_some());
    assert!(doc.undo().unwrap() && !doc.undo().unwrap());
}

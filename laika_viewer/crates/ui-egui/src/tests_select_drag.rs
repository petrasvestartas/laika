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
        select_entities_in_box(&doc, &pkt, vp, b, BoxMode::Window)
            .iter()
            .map(|t| t.entity)
            .collect::<Vec<_>>(),
        vec![inside]
    );
    assert_eq!(
        select_entities_in_box(&doc, &pkt, vp, b, BoxMode::Crossing)
            .iter()
            .map(|t| t.entity)
            .collect::<Vec<_>>(),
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

#[test]
fn mobile_touch_gizmo_drags_handle_taps_number_box_and_cancels_on_pinch() {
    use crate::number_box::{GizmoDragSession, GizmoNumberBox, commit_number_box};
    use crate::picking::pointer_ray;
    use crate::state::UiState;
    use crate::touch::{TouchAction, TouchState};
    use eframe::egui::TouchPhase::{End, Move, Start};
    use laika_viewer_geometry::{GizmoAxis, GizmoHandle};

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
    let vp = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(390.0, 844.0));
    let (vw, vh) = (f64::from(vp.width()), f64::from(vp.height()));
    let g = doc.active_gizmo().unwrap();

    // 14 CSS px off the +X shaft misses desktop 8 px `hit_handle`, but hits 18 px `hit_handle_touch`!
    let p_down = egui::pos2(195.0 + 60.0, 422.0 + 14.0);
    let p_move = egui::pos2(195.0 + 135.0, 422.0 + 14.0);
    let r0 = pointer_ray(&doc, &vp, p_down, vw, vh);
    assert_eq!(g.hit_handle(r0, &doc.camera, vh), None);
    let hx = GizmoHandle::Translate(GizmoAxis::X);
    assert_eq!(g.hit_handle_touch(r0, &doc.camera, vh), Some(hx));

    let (mut ts, yaw0) = (TouchState::default(), doc.camera.yaw_rad);
    assert_eq!(
        ts.step_gizmo(&mut doc.camera, 1, Start, p_down, vp, 0.0, |_| Some(hx)),
        TouchAction::GizmoDown(p_down, hx)
    );
    assert_eq!(
        ts.step_gizmo(&mut doc.camera, 1, Move, p_move, vp, 16.0, |_| None),
        TouchAction::GizmoMove {
            down: p_down,
            pos: p_move
        }
    );
    assert_eq!(doc.camera.yaw_rad, yaw0);
    let r1 = pointer_ray(&doc, &vp, p_move, vw, vh);
    let mut sess = GizmoDragSession::begin(&doc, &g, hx, r0, vh).unwrap();
    assert!(sess.update(&mut doc, r1, false));
    assert_eq!(
        ts.step_gizmo(&mut doc.camera, 1, End, p_move, vp, 32.0, |_| None),
        TouchAction::GizmoEnd
    );
    assert!(doc.active_gizmo().unwrap().origin_mm[0] > 50.0);
    assert!(doc.undo().unwrap() && doc.active_gizmo().unwrap().origin_mm[0].abs() < 1e-6);

    // Single-tap on handle opens GizmoNumberBox; 2nd finger mid-gesture cancels Gizmo into pinch.
    let mut state = UiState::default();
    let _ = ts.step_gizmo(&mut doc.camera, 2, Start, p_down, vp, 100.0, |_| Some(hx));
    assert_eq!(
        ts.step_gizmo(&mut doc.camera, 2, End, p_down, vp, 140.0, |_| None),
        TouchAction::GizmoTap(p_down)
    );
    state.gizmo_number_box = Some(GizmoNumberBox::open(hx, [p_down.x, p_down.y]));
    state.gizmo_number_box.as_mut().unwrap().input = "75".into();
    assert!(commit_number_box(&mut doc, &mut state).unwrap().is_some());
    assert!((doc.active_gizmo().unwrap().origin_mm[0] - 75.0).abs() < 1e-6);

    let g2 = doc.active_gizmo().unwrap();
    let _ = ts.step_gizmo(&mut doc.camera, 3, Start, p_down, vp, 300.0, |_| Some(hx));
    let (r2a, r2b) = (
        pointer_ray(&doc, &vp, p_down, vw, vh),
        pointer_ray(&doc, &vp, p_move, vw, vh),
    );
    let mut s2 = GizmoDragSession::begin(&doc, &g2, hx, r2a, vh).unwrap();
    s2.update(&mut doc, r2b, false);
    assert_eq!(
        ts.step_gizmo(
            &mut doc.camera,
            4,
            Start,
            egui::pos2(100.0, 422.0),
            vp,
            312.0,
            |_| None
        ),
        TouchAction::GizmoCancel
    );
    s2.cancel(&mut doc);
    assert!((doc.active_gizmo().unwrap().origin_mm[0] - 75.0).abs() < 1e-6);
}

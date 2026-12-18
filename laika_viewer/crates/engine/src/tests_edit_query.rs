//! Headless unit tests for `transform.copy`, `transform.orient3`, `edit.{explode,trim,
//! extend,split,project}`, `group.add`, `graph.add_edge`, `measure.{length,area,length_bbox}`,
//! `select.{by_name,small,lock,unlock}`, `element.*`, `snap.*`, locking, and undo/redo.

use crate::run_command_line;
use laika_rs::{Geometry, Point, PointCloud};
use laika_viewer_doc::Document;
use std::f64::consts::PI;

#[test]
fn copy_orient3_explode_trim_extend_split_project_group_and_graph() {
    let mut doc = Document::new();

    // Copy (3-scalar & @delta) + Orient 3 Points
    let bx = run_command_line(&mut doc, "Box 0,0,0 100 80 60")
        .unwrap()
        .created[0];
    let cp = run_command_line(&mut doc, "Copy 200 0 0").unwrap().created[0];
    assert_ne!(bx, cp);
    let _cp2 = run_command_line(&mut doc, "Copy @0,180,0").unwrap().created[0];

    doc.selection.select_single(cp, None);
    run_command_line(
        &mut doc,
        "Orient 3 Points 200,0,0 300,0,0 200,80,0 500,500,0 500,600,0 420,500,0",
    )
    .unwrap();
    let oriented_bb = doc.entity_world_bounds(cp).unwrap();
    assert!((oriented_bb.center()[0] - 500.0).abs() < 60.0);

    // Collinear Orient 3 Points is rejected
    assert!(
        run_command_line(
            &mut doc,
            "Orient 3 Points 0,0,0 10,0,0 20,0,0 0,0,0 0,10,0 0,0,10"
        )
        .is_err()
    );

    // Explode on BRep (6 faces), Polyline (3 lines), Mesh (4 faces), and PointCloud (3 points)
    doc.selection.select_single(bx, None);
    let exp_brep = run_command_line(&mut doc, "Explode").unwrap();
    assert_eq!(exp_brep.created.len(), 6);
    run_command_line(&mut doc, "Undo").unwrap();
    assert!(doc.record(bx).is_some());

    let _pl = run_command_line(&mut doc, "Polyline 0,0,0 100,0,0 100,100,0 0,100,0")
        .unwrap()
        .created[0];
    let exp_pl = run_command_line(&mut doc, "Explode").unwrap();
    assert_eq!(exp_pl.created.len(), 3);

    let tet_m = run_command_line(&mut doc, "Tetrahedron Mesh 0,0,300 60")
        .unwrap()
        .created[0];
    doc.selection.select_single(tet_m, None);
    assert_eq!(
        run_command_line(&mut doc, "Explode").unwrap().created.len(),
        4
    );

    let cloud = PointCloud::new(
        vec![
            Point::new(0.0, 0.0, 0.0),
            Point::new(10.0, 0.0, 0.0),
            Point::new(0.0, 10.0, 0.0),
        ],
        Vec::new(),
        Vec::new(),
    );
    let pc_id = doc.add_point_cloud(cloud, "Scan").unwrap();
    doc.selection.select_single(pc_id, None);
    assert_eq!(
        run_command_line(&mut doc, "Explode").unwrap().created.len(),
        3
    );

    // Trim & Extend on Line and NURBS curve
    let ln = run_command_line(&mut doc, "Line 0,0,0 100,0,0")
        .unwrap()
        .created[0];
    run_command_line(&mut doc, "Trim 0.2 0.8").unwrap();
    let len_trimmed = run_command_line(&mut doc, "Length").unwrap();
    assert!((len_trimmed.data["length_mm"].as_f64().unwrap() - 60.0).abs() < 1.0e-6);

    run_command_line(&mut doc, "Extend 20").unwrap();
    let len_ext = run_command_line(&mut doc, "Length").unwrap();
    assert!((len_ext.data["length_mm"].as_f64().unwrap() - 100.0).abs() < 1.0e-6);
    run_command_line(&mut doc, "Extend -0.5 1.5").unwrap();
    assert!(
        (run_command_line(&mut doc, "Length").unwrap().data["length_mm"]
            .as_f64()
            .unwrap()
            - 200.0)
            .abs()
            < 1.0e-6
    );
    assert!(run_command_line(&mut doc, "Trim -0.1 0.5").is_err());
    assert!(run_command_line(&mut doc, "Trim 0.8 0.2").is_err());

    // Split by parameter, by cutter curve, and by plane on BRep
    doc.selection.select_single(ln, None);
    let sp_t = run_command_line(&mut doc, "Split 0.5").unwrap();
    assert_eq!(sp_t.created.len(), 2);

    let tgt = run_command_line(&mut doc, "Line -50,0,0 50,0,0")
        .unwrap()
        .created[0];
    let cut = run_command_line(&mut doc, "Line 0,-50,0 0,50,0")
        .unwrap()
        .created[0];
    doc.selection.selected = vec![tgt, cut];
    assert_eq!(
        run_command_line(&mut doc, "Split").unwrap().created.len(),
        2
    );

    doc.selection.select_single(bx, None);
    let sp_brep = run_command_line(&mut doc, "edit.split origin=0,0,30 normal=0,0,1").unwrap();
    assert_eq!(sp_brep.created.len(), 2);

    // Project To Plane XY
    let tilted = run_command_line(&mut doc, "Polyline 0,0,50 100,0,90 100,100,130")
        .unwrap()
        .created[0];
    doc.selection.select_single(tilted, None);
    run_command_line(&mut doc, "Project To Plane XY").unwrap();
    let Some(Geometry::Polyline(flat)) = doc.session.get_object(&doc.record(tilted).unwrap().guid)
    else {
        panic!("expected Polyline");
    };
    assert!(flat.get_points().iter().all(|p| p[2].abs() < 1.0e-9));

    // Add Group & Add Edge + Undo/Redo
    doc.selection.selected = vec![sp_brep.created[0], sp_brep.created[1]];
    run_command_line(&mut doc, "Add Group SplitHalves").unwrap();
    assert!(doc.session.tree.get_node_by_name("SplitHalves").is_some());
    run_command_line(&mut doc, "Add Edge").unwrap();
    assert_eq!(doc.session.graph.number_of_edges(), 1);
    assert!(run_command_line(&mut doc, "Add Edge").is_err());
    run_command_line(&mut doc, "Undo").unwrap();
    assert_eq!(doc.session.graph.number_of_edges(), 0);
    run_command_line(&mut doc, "Redo").unwrap();
    assert_eq!(doc.session.graph.number_of_edges(), 1);
}

#[test]
fn measure_select_lock_element_snap_and_outline_commands() {
    let mut doc = Document::new();

    // Exact NURBS cylinder area (2 * pi * R * H) and BRep box area
    let c0 = run_command_line(&mut doc, "curve.circle 0,0,0 100")
        .unwrap()
        .created[0];
    let c1 = run_command_line(&mut doc, "curve.circle 0,0,250 100")
        .unwrap()
        .created[0];
    doc.selection.selected = vec![c0, c1];
    let cyl_srf = run_command_line(&mut doc, "Nurbs Surface Loft Straight")
        .unwrap()
        .created[0];
    doc.selection.select_single(cyl_srf, None);
    let area = run_command_line(&mut doc, "Area").unwrap();
    let expected_mm2 = 2.0 * PI * 100.0 * 250.0;
    assert!((area.data["area_mm2"].as_f64().unwrap() - expected_mm2).abs() < 1.0);

    // Length BoundingBox
    let _tiny = run_command_line(&mut doc, "solid.box 500,0,0 10 10 10")
        .unwrap()
        .created[0];
    let lbb = run_command_line(&mut doc, "Length BoundingBox").unwrap();
    assert!(lbb.message.contains("X 10 · Y 10 · Z 10 mm"));

    // Select By Name & Select Small
    run_command_line(&mut doc, "element.box 0,500,0 400 100 120").unwrap();
    let by_name = run_command_line(&mut doc, "Select By Name timber").unwrap();
    assert_eq!(by_name.data["count"], 1);
    let small = run_command_line(&mut doc, "Select Small 30").unwrap();
    assert_eq!(small.data["count"], 1);

    // Lock blocks edits; Lock Off / Unlock restores editability
    run_command_line(&mut doc, "Lock").unwrap();
    assert!(doc.selection.selected.is_empty());
    doc.selection.select_single(_tiny, None);
    assert!(run_command_line(&mut doc, "Copy 50 0 0").is_err());
    assert!(run_command_line(&mut doc, "Explode").is_err());
    run_command_line(&mut doc, "Lock Off").unwrap();
    doc.selection.select_single(_tiny, None);
    assert!(run_command_line(&mut doc, "Copy 50 0 0").is_ok());

    // Element Attributes, Element Interactions, Snap, Grid Snap & Outline
    assert_eq!(
        run_command_line(&mut doc, "Element Attributes")
            .unwrap()
            .message,
        "Element Attributes On"
    );
    assert_eq!(
        run_command_line(&mut doc, "Element Interactions Off")
            .unwrap()
            .message,
        "Element Interactions Off"
    );
    assert_eq!(
        run_command_line(&mut doc, "Snap End").unwrap().message,
        "Snap End Off"
    );
    assert_eq!(
        run_command_line(&mut doc, "Snap Off").unwrap().message,
        "Snap Off"
    );
    assert_eq!(
        run_command_line(&mut doc, "Grid Snap 25").unwrap().message,
        "Grid Snap On · 25 mm"
    );
    assert_eq!(
        run_command_line(&mut doc, "Outline Off").unwrap().message,
        "Outline Off"
    );
    assert_eq!(
        run_command_line(&mut doc, "Outline On").unwrap().message,
        "Outline On"
    );

    // Empty selection & oversized line errors
    doc.selection.clear();
    assert!(run_command_line(&mut doc, "Length").is_err());
    assert!(run_command_line(&mut doc, "Area").is_err());
    assert!(run_command_line(&mut doc, &"x".repeat(70_000)).is_err());
}

#[test]
fn selection_color_and_layer_toggles_preserve_geom_revision() {
    let mut doc = Document::new();
    run_command_line(&mut doc, "solid.box 0,0,0 100 100 100").unwrap();
    run_command_line(&mut doc, "layer.create Timber").unwrap();
    let g0 = doc.geom_revision;
    for cmd in [
        "select.all",
        "Select By Name box",
        "Select Small 500",
        "edit.color #cc6238",
        "layer.rename 1 Timber2",
        "layer.set_visible 1 false",
        "layer.set_locked 1 true",
        "layer.set_current 0",
    ] {
        let r_prev = doc.revision;
        run_command_line(&mut doc, cmd).unwrap();
        assert!(doc.revision > r_prev, "revision did not advance on `{cmd}`");
        assert_eq!(doc.geom_revision, g0, "geom_revision bumped on `{cmd}`");
    }
}

#[test]
fn hide_and_lock_of_40k_selected_objects_stay_linear() {
    let mut doc = Document::new();
    for i in 0..40_000 {
        doc.add_point(Point::new(f64::from(i), 0.0, 0.0), "p");
    }
    let t = std::time::Instant::now();
    for cmd in [
        "select.all",
        "select.hide",
        "select.show",
        "select.all",
        "select.lock",
    ] {
        run_command_line(&mut doc, cmd).unwrap();
    }
    assert!(doc.records.iter().all(|r| r.visible && r.locked));
    let secs = t.elapsed().as_secs_f64();
    assert!(
        secs < 1.5,
        "hide + lock of 40k objects took {secs:.2} s (quadratic scan)"
    );
}

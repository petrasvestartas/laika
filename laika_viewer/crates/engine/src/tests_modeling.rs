//! Headless unit tests for all extended curve, Platonic/mesh solid, and NURBS surface
//! commands, multi-word Session Viewer grammar, hostile inputs, and undo/redo.

use crate::{run_by_id, run_command_line};
use laika_rs::{Arrowhead, Geometry};
use laika_viewer_doc::Document;
use laika_viewer_render::DisplayStyle;
use serde_json::json;

#[test]
fn curves_ext_grammar_closing_arrowheads_and_hostile_inputs() {
    let mut doc = Document::new();

    // Open & auto-closed NURBS curves + Close command
    let c1 = run_command_line(&mut doc, "Curve 0,0,0 60,120,40 140,80,20 200,0,0").unwrap();
    assert_eq!(c1.command_id, "curve.nurbs");
    run_command_line(&mut doc, "Close").unwrap();
    let guid = &doc.records[0].guid;
    let Some(Geometry::NurbsCurve(nc)) = doc.session.get_object(guid) else {
        panic!("expected NurbsCurve");
    };
    assert!(nc.is_closed());

    // Polyline Close + Undo/Redo round-trip
    run_command_line(&mut doc, "Polyline 0,0,0 100,0,0 100,100,0").unwrap();
    run_command_line(&mut doc, "curve.close").unwrap();
    run_command_line(&mut doc, "Undo").unwrap();
    let pg = &doc.records[1].guid;
    let Some(Geometry::Polyline(pl)) = doc.session.get_object(pg) else {
        panic!("expected Polyline");
    };
    assert!(!pl.is_closed());
    run_command_line(&mut doc, "Redo").unwrap();
    let Some(Geometry::Polyline(pl2)) = doc.session.get_object(&doc.records[1].guid) else {
        panic!("expected Polyline");
    };
    assert!(pl2.is_closed());

    // Ellipse, Circle, Arc, Parabola (span/height AND 3-point), Arrow & Arrowhead
    run_command_line(&mut doc, "Nurbs Curve Circle 0,0,0 200").unwrap();
    run_command_line(&mut doc, "Nurbs Curve Ellipse 0,0,10 180 90").unwrap();
    run_command_line(&mut doc, "Nurbs Curve Arc 0,0,0 100,80,0 200,0,0").unwrap();
    run_command_line(&mut doc, "Nurbs Curve Parabola 0,0,0 160 60").unwrap();
    run_command_line(&mut doc, "curve.parabola 0,0,0 80,50,30 160,0,0").unwrap();
    let arr = run_command_line(&mut doc, "Arrow 0,0,0 0,0,250").unwrap();
    let ag = &doc.record(arr.created[0]).unwrap().guid;
    let Some(Geometry::Line(ln)) = doc.session.get_object(ag) else {
        panic!("expected Line");
    };
    assert_eq!(ln.arrowhead, Arrowhead::END);

    run_command_line(&mut doc, "Arrowhead Both").unwrap();
    let Some(Geometry::Line(ln2)) = doc.session.get_object(&doc.records.last().unwrap().guid)
    else {
        panic!("expected Line");
    };
    assert_eq!(ln2.arrowhead, Arrowhead::BOTH);

    // Hostile inputs: 0-length arrow, collinear parabola, NaN/Inf JSON, bad Arrowhead
    assert!(run_command_line(&mut doc, "Arrow 10,10,10 10,10,10").is_err());
    assert!(run_command_line(&mut doc, "curve.parabola 0,0,0 50,0,0 100,0,0").is_err());
    assert!(run_command_line(&mut doc, "curve.nurbs 5,5,5 5,5,5 5,5,5").is_err());
    assert!(run_command_line(&mut doc, "Arrowhead sideways").is_err());
    assert!(
        run_by_id(
            &mut doc,
            "curve.ellipse",
            &json!({"rx": f64::NAN, "ry": 50.0})
        )
        .is_err()
    );
    assert!(
        run_by_id(
            &mut doc,
            "curve.ellipse",
            &json!({"rx": f64::INFINITY, "ry": 50.0})
        )
        .is_err()
    );
}

#[test]
fn solids_ext_platonic_brep_and_mesh_variants_and_bounds() {
    let mut doc = Document::new();
    let cases = [
        ("Pyramid 0,0,0 120 180", "BRep", 5_usize),
        ("Tetrahedron 250,0,0 90", "BRep", 4),
        ("Octahedron 500,0,0 90", "BRep", 8),
        ("Dodecahedron 750,0,0 90", "BRep", 12),
        ("Icosahedron 1000,0,0 90", "BRep", 20),
    ];
    for (line, expected_kind, expected_faces) in cases {
        let out = run_command_line(&mut doc, line).unwrap();
        let rec = doc.record(out.created[0]).unwrap();
        assert_eq!(rec.kind, expected_kind);
        let Some(Geometry::BRep(b)) = doc.session.get_object(&rec.guid) else {
            panic!("expected BRep for {line}");
        };
        assert_eq!(b.face_count(), expected_faces);
        assert!(b.is_solid());
    }

    // Mesh mode option + Quad Sphere + Capsule + Block With Hole + Box
    let tet_m = run_command_line(&mut doc, "Tetrahedron Mesh 0,300,0 80").unwrap();
    assert_eq!(doc.record(tet_m.created[0]).unwrap().kind, "Mesh");

    let qs = run_command_line(&mut doc, "Quad Sphere 300,300,0 100").unwrap();
    assert_eq!(qs.data["faces"], 384);

    let cap = run_command_line(&mut doc, "Capsule 600,300,0 45 220").unwrap();
    let cb = doc.entity_world_bounds(cap.created[0]).unwrap();
    assert!((cb.max_point()[2] - cb.min_point()[2] - 220.0).abs() < 1.0e-6);

    run_command_line(&mut doc, "Box 0,600,0 100 80 60").unwrap();
    run_command_line(&mut doc, "Block With Hole 300,600,0 240 240 80 60").unwrap();

    // Hostile solid inputs: capsule height <= 2*radius, negative/0 radius
    assert!(run_command_line(&mut doc, "Capsule 0,0,0 60 120").is_err());
    assert!(run_command_line(&mut doc, "Quad Sphere 0,0,0 0").is_err());
    assert!(run_command_line(&mut doc, "Pyramid 0,0,0 -10 50").is_err());
}

#[test]
fn surfaces_ext_loft_sweep1_sweep2_network_4pt_and_revolve() {
    let mut doc = Document::new();

    // 1. Loft (Nurbs Surface Loft) across 3 arcs
    let a0 = run_command_line(&mut doc, "curve.arc 0,0,0 50,0,35 100,0,0")
        .unwrap()
        .created[0];
    let a1 = run_command_line(&mut doc, "curve.arc 0,80,0 50,80,65 100,80,0")
        .unwrap()
        .created[0];
    let a2 = run_command_line(&mut doc, "curve.arc 0,160,0 50,160,35 100,160,0")
        .unwrap()
        .created[0];
    doc.selection.selected = vec![a0, a1, a2];
    let loft = run_command_line(&mut doc, "Nurbs Surface Loft").unwrap();
    assert_eq!(loft.command_id, "surface.loft");
    assert_eq!(doc.record(loft.created[0]).unwrap().kind, "NurbsSurface");

    // 2. Sweep1: rail + profile circle
    let rail = run_command_line(&mut doc, "Curve 300,0,0 350,80,40 420,160,0")
        .unwrap()
        .created[0];
    let prof = run_command_line(&mut doc, "curve.circle 300,0,0 18")
        .unwrap()
        .created[0];
    doc.selection.selected = vec![rail, prof];
    let sw1 = run_command_line(&mut doc, "Nurbs Surface Sweep1").unwrap();
    assert_eq!(sw1.command_id, "surface.sweep1");

    // 3. Sweep2: 2 rails + 1 arch shape
    let r1 = run_command_line(&mut doc, "Line 600,0,0 600,160,0")
        .unwrap()
        .created[0];
    let r2 = run_command_line(&mut doc, "Line 720,0,0 720,160,30")
        .unwrap()
        .created[0];
    let sh = run_command_line(&mut doc, "curve.arc 600,0,0 660,0,40 720,0,0")
        .unwrap()
        .created[0];
    doc.selection.selected = vec![r1, r2, sh];
    let sw2 = run_command_line(&mut doc, "Nurbs Surface Sweep2").unwrap();
    assert_eq!(sw2.command_id, "surface.sweep2");

    // 4. Network surface (Coons 4-boundary loop via `Nurbs Nurbs Network` alias!)
    let b0 = run_command_line(&mut doc, "Line 0,300,0 120,300,0")
        .unwrap()
        .created[0];
    let b1 = run_command_line(&mut doc, "Line 120,300,0 120,420,40")
        .unwrap()
        .created[0];
    let b2 = run_command_line(&mut doc, "Line 120,420,40 0,420,0")
        .unwrap()
        .created[0];
    let b3 = run_command_line(&mut doc, "Line 0,420,0 0,300,0")
        .unwrap()
        .created[0];
    doc.selection.selected = vec![b0, b1, b2, b3];
    let net = run_command_line(&mut doc, "Nurbs Nurbs Network").unwrap();
    assert_eq!(net.command_id, "surface.network");

    // 5. 4-point bilinear patch + selected-curve Revolve
    let p4 = run_command_line(
        &mut doc,
        "Nurbs Surface 4 Points 300,300,0 440,300,0 440,440,55 300,440,10",
    )
    .unwrap();
    assert_eq!(p4.command_id, "surface.four_points");

    let prof_ln = run_command_line(&mut doc, "Line 640,300,0 660,300,120")
        .unwrap()
        .created[0];
    doc.selection.select_single(prof_ln, None);
    let rev =
        run_command_line(&mut doc, "Nurbs Surface Revolve 600,300,0 600,300,120 180").unwrap();
    assert_eq!(rev.command_id, "surface.revolve");

    // Hostile surface inputs: degenerate 4-point quad, empty selection loft, zero-axis revolve
    assert!(
        run_command_line(
            &mut doc,
            "Nurbs Surface 4 Points 0,0,0 10,0,0 20,0,0 30,0,0"
        )
        .is_err()
    );
    doc.selection.clear();
    assert!(run_command_line(&mut doc, "Loft").is_err());
    doc.selection.select_single(prof_ln, None);
    assert!(run_command_line(&mut doc, "Nurbs Surface Revolve 0,0,0 0,0,0 90").is_err());
}

#[test]
fn realistic_display_style_reachable_by_id_alias_and_shorthand() {
    let mut doc = Document::new();
    for line in [
        "view.display_mode realistic",
        "Realistic",
        "Rendered",
        "view rendered",
    ] {
        doc.display.style = DisplayStyle::Shaded;
        let out = run_command_line(&mut doc, line).unwrap();
        assert_eq!(out.command_id, "view.display_mode", "{line}");
        assert_eq!(doc.display.style, DisplayStyle::Realistic, "{line}");
    }
    let json = run_by_id(
        &mut doc,
        "view.display_mode",
        &json!({ "style": "Rendered" }),
    )
    .unwrap();
    assert!(json.message.contains("Realistic"));
    assert!(doc.display.uses_ao() && !doc.display.to_render_options().outlines);
    assert!(run_command_line(&mut doc, "view.display_mode photoreal").is_err());
}

#[test]
fn view_commands_switch_between_default_flat_and_arctic() {
    let mut doc = Document::new();
    assert!(doc.display.lighting);
    let edges = DisplayStyle::ShadedEdges;
    for (line, style, lighting, outlines) in [
        ("View Flat", edges, false, false),
        ("View Arctic", DisplayStyle::Arctic, true, true),
        ("View Default", edges, true, false),
        ("Flat", edges, false, false),
        ("Default", edges, true, false),
        ("View Wireframe On", DisplayStyle::Wireframe, true, false),
        ("View Wireframe Off", edges, true, false),
    ] {
        run_command_line(&mut doc, line).unwrap();
        let d = &doc.display;
        assert_eq!(
            (d.style, d.lighting, d.outlines),
            (style, lighting, outlines),
            "{line}"
        );
    }
}

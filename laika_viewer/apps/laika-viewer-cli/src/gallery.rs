//! Pure-Rust generator for all 12 real `wgpu` tutorial viewport screenshots (`t01..t12.png`)
//! and all 12 Wood-style 3-panel technical diagrams (`explain-01..12.png`), using authentic
//! `laika_rs` BRep, trimmed hole, plane-cut, rational NURBS curve/surface, and `Element` geometry.

use crate::sheets::tutorial_sheets;
use laika_rs::element::ElementFeature;
use laika_rs::{
    Arrowhead, BRep, Element, Line, Plane, Point, PointCloud, Polyline, Primitives, Vector, Xform,
};
use laika_viewer_doc::Document;
use laika_viewer_engine::{run_by_id, run_command_line};
use laika_viewer_geometry::{Gizmo, GizmoAxis, GizmoHandle};
use laika_viewer_model::{Rgba8, ThemeTokens};
use laika_viewer_render::{
    DisplayStyle, GizmoDrawState, RenderDevice, encode_rgba_png, render_scene_rgba8,
    render_technical_sheet_png,
};
use serde_json::json;
use std::path::Path;

pub fn render_all_tutorials(out_dir: &Path) -> Result<Vec<String>, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let viewer_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let font_path = viewer_root.join("assets/text/NotoSans-Regular.ttf");
    let font_bytes = std::fs::read(&font_path)
        .map_err(|e| format!("cannot read {}: {e}", font_path.display()))?;
    let tokens = ThemeTokens::wood_light();
    let rd = RenderDevice::open_headless().map_err(|e| e.to_string())?;

    let mut written = Vec::new();
    for (slug, sheet) in tutorial_sheets() {
        let png =
            render_technical_sheet_png(&sheet, &tokens, &font_bytes).map_err(|e| e.to_string())?;
        let file = out_dir.join(format!("explain-{slug}.png"));
        std::fs::write(&file, png).map_err(|e| e.to_string())?;
        written.push(file.display().to_string());
    }

    for stage in 1..=12_u8 {
        let (doc, gizmo) = build_stage_scene(stage)?;
        let (pkt, _, _) = doc.build_scene_packet().map_err(|e| e.to_string())?;
        let rgba = render_scene_rgba8(
            &rd,
            &pkt,
            &doc.camera,
            &doc.cplane,
            1_280,
            720,
            doc.theme.viewport_bg,
            doc.display.style,
            doc.display.opacity,
            doc.display.section_plane,
            gizmo.as_ref(),
            doc.display.show_grid,
        )
        .map_err(|e| e.to_string())?;
        let png = encode_rgba_png(1_280, 720, &rgba).map_err(|e| e.to_string())?;
        let file = out_dir.join(format!("t{stage:02}.png"));
        std::fs::write(&file, png).map_err(|e| e.to_string())?;
        written.push(file.display().to_string());
    }
    Ok(written)
}

fn build_stage_scene(stage: u8) -> Result<(Document, Option<GizmoDrawState>), String> {
    let mut doc = Document::new();
    let mut gizmo = None;
    match stage {
        1 => {
            let timber = doc.create_layer("Timber", Rgba8::rgb(212, 178, 136), None);
            let steel = doc.create_layer("Steel", Rgba8::rgb(138, 174, 196), None);
            doc.active_layer = timber;
            run_command_line(&mut doc, "solid.box -320,0,0 200 200 420")
                .map_err(|e| e.to_string())?;
            doc.active_layer = steel;
            run_command_line(&mut doc, "solid.block_with_hole 30,0,0 260 260 96 72")
                .map_err(|e| e.to_string())?;
            run_command_line(&mut doc, "solid.sphere 360,0,120 120").map_err(|e| e.to_string())?;
            doc.selection.clear();
            let _ = run_by_id(&mut doc, "view.fit", &json!({}));
        }
        2 => {
            let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
            doc.camera.orthographic = true;
            gizmo = Some(GizmoDrawState {
                gizmo: Gizmo::world_at([0.0, -320.0, 580.0]),
                active_handle: Some(GizmoHandle::Translate(GizmoAxis::Z)),
            });
        }
        3 => {
            let bronze = doc.create_layer("Machined", Rgba8::rgb(206, 174, 134), None);
            let shell = doc.create_layer("Rings", Rgba8::rgb(132, 174, 198), None);
            let crv_layer = doc.create_layer("Spiral", Rgba8::rgb(0, 124, 85), None);
            doc.active_layer = bronze;
            run_command_line(&mut doc, "solid.block_with_hole -380,0,0 280 280 130 84")
                .map_err(|e| e.to_string())?;
            doc.active_layer = shell;
            run_command_line(&mut doc, "solid.torus 20,0,80 165 48").map_err(|e| e.to_string())?;
            doc.active_layer = crv_layer;
            let mut spiral = Primitives::spiral(95.0, 95.0, 105.0, 2.5);
            spiral.transform(&Xform::translation(380.0, 0.0, 0.0));
            doc.add_nurbs_curve(spiral, "HelixRail")
                .map_err(|e| e.to_string())?;
            doc.selection.clear();
            let _ = run_by_id(&mut doc, "view.fit", &json!({}));
        }
        4 => {
            for sx in [-360.0, 360.0] {
                for sy in [-320.0, 320.0] {
                    run_command_line(&mut doc, &format!("solid.cylinder {sx},{sy},0 42 460"))
                        .map_err(|e| e.to_string())?;
                }
            }
            run_command_line(&mut doc, "surface.revolve 0,0,0 145 310")
                .map_err(|e| e.to_string())?;
            run_command_line(&mut doc, "surface.wave 0,0,500 840 85").map_err(|e| e.to_string())?;
            doc.selection.clear();
            doc.display.style = DisplayStyle::Arctic;
            let _ = run_by_id(&mut doc, "view.fit", &json!({}));
            doc.camera.pitch_rad = 0.34;
        }
        5 => {
            let warm = doc.create_layer("Assembly", Rgba8::rgb(212, 178, 138), None);
            let cool = doc.create_layer("Core", Rgba8::rgb(126, 170, 198), None);
            doc.active_layer = warm;
            let main_id = run_command_line(&mut doc, "solid.block_with_hole 0,0,0 440 440 180 135")
                .map_err(|e| e.to_string())?
                .created[0];
            doc.active_layer = cool;
            run_command_line(&mut doc, "solid.cone 0,0,180 120 260").map_err(|e| e.to_string())?;
            run_command_line(&mut doc, "solid.torus 0,0,90 290 36").map_err(|e| e.to_string())?;
            doc.selection.select_single(main_id, None);
            doc.display.style = DisplayStyle::XRay;
            let bounds = doc.build_scene_packet().map_err(|e| e.to_string())?.1;
            let _ = doc.camera.fit_bounds(&bounds, 16.0 / 9.0);
        }
        6 => {
            let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
            doc.display.section_plane = Some([0.0, 0.0, -1.0, 595.0]);
        }
        7 => {
            let mut cloud = PointCloud::default();
            for ix in -14..=14 {
                for iy in -14..=14 {
                    let (x, y) = (f64::from(ix) * 34.0, f64::from(iy) * 34.0);
                    let r = (x * x + y * y).sqrt() / 240.0;
                    cloud.add_point(&Point::new(x, y, 290.0 + 95.0 * r.cos()));
                }
            }
            let surf_layer = doc.create_layer("Scan", Rgba8::rgb(64, 132, 168), None);
            let solid_layer = doc.create_layer("Monument", Rgba8::rgb(212, 180, 140), None);
            doc.active_layer = surf_layer;
            doc.add_point_cloud(cloud, "ScanDome")
                .map_err(|e| e.to_string())?;
            doc.active_layer = solid_layer;
            run_command_line(&mut doc, "solid.block_with_hole 0,0,0 320 320 64 90")
                .map_err(|e| e.to_string())?;
            run_command_line(&mut doc, "solid.cone 0,0,64 85 190").map_err(|e| e.to_string())?;
            doc.selection.clear();
            let _ = run_by_id(&mut doc, "view.fit", &json!({}));
        }
        8 => {
            let solids = doc.create_layer("Solids", Rgba8::rgb(212, 180, 140), None);
            let nurbs = doc.create_layer("NURBS", Rgba8::rgb(132, 174, 198), None);
            doc.active_layer = solids;
            run_command_line(&mut doc, "solid.box -640,0,0 180 180 280")
                .map_err(|e| e.to_string())?;
            run_command_line(&mut doc, "solid.block_with_hole -320,0,0 220 220 120 62")
                .map_err(|e| e.to_string())?;
            let picked = run_command_line(&mut doc, "solid.cylinder 0,0,0 95 260")
                .map_err(|e| e.to_string())?
                .created[0];
            doc.active_layer = nurbs;
            run_command_line(&mut doc, "surface.revolve 320,0,0 110 260")
                .map_err(|e| e.to_string())?;
            run_command_line(&mut doc, "solid.torus 640,0,110 125 38")
                .map_err(|e| e.to_string())?;
            run_command_line(&mut doc, "curve.arc -640,0,340 0,0,520 640,0,340")
                .map_err(|e| e.to_string())?;
            doc.selection.clear();
            let _ = run_by_id(&mut doc, "view.fit", &json!({}));
            doc.selection.select_single(picked, None);
            gizmo = Some(GizmoDrawState {
                gizmo: Gizmo::world_at([0.0, 0.0, 260.0]),
                active_handle: None,
            });
        }
        9 => {
            let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
            gizmo = Some(GizmoDrawState {
                gizmo: Gizmo::world_at([0.0, -320.0, 580.0]),
                active_handle: None,
            });
        }
        10 => build_mcp_timber_portal_scene(&mut doc)?,
        11 => {
            let solids = doc.create_layer("CutSolids", Rgba8::rgb(212, 178, 136), None);
            let shells = doc.create_layer("Shells", Rgba8::rgb(132, 174, 198), None);
            doc.active_layer = solids;

            let mut box_b = BRep::create_box(220.0, 220.0, 400.0);
            box_b.transform(&Xform::translation(-360.0, 0.0, 200.0));
            let cut1 = box_b.cut_by_plane(&Plane::from_point_normal(
                Point::new(-360.0, 0.0, 270.0),
                Vector::new(0.32, -0.28, -0.90),
                Some(true),
            ));
            doc.add_brep(cut1, "BevelColumn")
                .map_err(|e| e.to_string())?;

            let pyr_b = BRep::create_pyramid(280.0, 360.0);
            let cut2 = pyr_b.cut_by_plane(&Plane::from_point_normal(
                Point::new(0.0, 0.0, 210.0),
                Vector::new(-0.18, 0.22, -0.96),
                Some(true),
            ));
            doc.add_brep(cut2, "TruncatedFrustum")
                .map_err(|e| e.to_string())?;

            doc.active_layer = shells;
            let arc = Primitives::arc(
                &Point::new(280.0, -170.0, 0.0),
                &Point::new(430.0, 0.0, 0.0),
                &Point::new(280.0, 170.0, 0.0),
            );
            let wall = Primitives::create_extrusion(&arc, &Vector::new(0.0, 0.0, 320.0));
            doc.add_nurbs_surface(wall, "CurvedWall")
                .map_err(|e| e.to_string())?;
            doc.selection.clear();
            let _ = run_by_id(&mut doc, "view.fit", &json!({}));
        }
        _ => build_two_bay_colonnade_scene(&mut doc)?,
    }
    Ok((doc, gizmo))
}

fn build_mcp_timber_portal_scene(doc: &mut Document) -> Result<(), String> {
    let bases = doc.create_layer("SteelBases", Rgba8::rgb(142, 162, 178), None);
    let timber = doc.create_layer("TimberFrame", Rgba8::rgb(214, 178, 132), None);
    let canopy = doc.create_layer("NurbsRoof", Rgba8::rgb(128, 174, 200), None);
    let notes = doc.create_layer("Vectors", Rgba8::rgb(0, 124, 85), None);

    for sx in [-420.0_f64, 420.0_f64] {
        for sy in [-280.0_f64, 280.0_f64] {
            doc.active_layer = bases;
            let mut plate = BRep::create_block_with_hole(190.0, 190.0, 36.0, 36.0);
            plate.transform(&Xform::translation(sx, sy, 18.0));
            doc.add_brep(plate, "AnchorPlate")
                .map_err(|e| e.to_string())?;

            doc.active_layer = timber;
            let mut post = Element::from_brep(BRep::create_box(96.0, 96.0, 480.0), "TimberPost");
            post.place(&Xform::translation(sx, sy, 276.0));
            doc.add_element(post, "TimberPost");
        }
    }

    doc.active_layer = timber;
    let mut selected_beam = None;
    for sy in [-280.0_f64, 280.0_f64] {
        let mut beam = Element::from_brep(BRep::create_box(1_040.0, 96.0, 120.0), "TieBeam");
        let y_face = if sy < 0.0 { -48.4 } else { 48.4 };
        let s = if sy < 0.0 { 1.0 } else { -1.0 };
        let pockets: Vec<Polyline> = [-420.0_f64, 0.0, 420.0]
            .into_iter()
            .map(|cx| {
                Polyline::new(vec![
                    Point::new(cx - 48.0 * s, y_face, -60.0),
                    Point::new(cx + 48.0 * s, y_face, -60.0),
                    Point::new(cx + 48.0 * s, y_face, 10.0),
                    Point::new(cx - 48.0 * s, y_face, 10.0),
                    Point::new(cx - 48.0 * s, y_face, -60.0),
                ])
            })
            .collect();
        beam.features
            .push(ElementFeature::new("joint", 0, pockets, "mortise_housing"));
        let id = doc.add_element(beam, "TieBeam");
        doc.transform_entities(&[id], &Xform::translation(0.0, sy, 576.0));
        if sy < 0.0 {
            selected_beam = Some(id);
        }
    }

    for sx in [-420.0_f64, 0.0, 420.0] {
        let mut rafter = Element::from_brep(BRep::create_box(80.0, 680.0, 80.0), "TransverseTie");
        rafter.place(&Xform::translation(sx, 0.0, 676.0));
        doc.add_element(rafter, "TransverseTie");
    }

    doc.active_layer = canopy;
    let r0 = Primitives::arc(
        &Point::new(-500.0, -350.0, 722.0),
        &Point::new(-500.0, 0.0, 865.0),
        &Point::new(-500.0, 350.0, 722.0),
    );
    let r1 = Primitives::arc(
        &Point::new(0.0, -370.0, 722.0),
        &Point::new(0.0, 0.0, 920.0),
        &Point::new(0.0, 370.0, 722.0),
    );
    let r2 = Primitives::arc(
        &Point::new(500.0, -350.0, 722.0),
        &Point::new(500.0, 0.0, 865.0),
        &Point::new(500.0, 350.0, 722.0),
    );
    doc.add_nurbs_surface(Primitives::create_loft(&[r0, r1, r2], 2), "BarrelShell")
        .map_err(|e| e.to_string())?;

    doc.active_layer = notes;
    for sx in [-420.0, 0.0, 420.0] {
        let z_tip = if sx == 0.0 { 925.0 } else { 870.0 };
        let mut load = Line::new(sx, 0.0, z_tip + 145.0, sx, 0.0, z_tip + 6.0);
        load.arrowhead = Arrowhead::END;
        load.width = 2.4;
        doc.add_line(load, "PointLoad");
    }

    doc.selection.clear();
    let _ = run_by_id(doc, "view.fit", &json!({}));
    if let Some(id) = selected_beam {
        doc.selection.select_single(id, None);
    }
    Ok(())
}

fn build_two_bay_colonnade_scene(doc: &mut Document) -> Result<(), String> {
    let timber = doc.create_layer("Solids", Rgba8::rgb(212, 180, 140), None);
    let shells = doc.create_layer("Vaults", Rgba8::rgb(132, 174, 198), None);
    let notes = doc.create_layer("Annotations", Rgba8::rgb(0, 124, 85), None);

    doc.active_layer = timber;
    for sx in [-720.0, 0.0, 720.0] {
        for sy in [-300.0, 300.0] {
            let mut col = BRep::create_cylinder(42.0, 500.0);
            col.transform(&Xform::translation(sx, sy, 0.0));
            doc.add_brep(col, "Column").map_err(|e| e.to_string())?;
        }
    }
    for sy in [-300.0, 300.0] {
        let mut beam = BRep::create_box(1_580.0, 92.0, 110.0);
        beam.transform(&Xform::translation(0.0, sy, 555.0));
        doc.add_brep(beam, "ContinuousBeam")
            .map_err(|e| e.to_string())?;
    }
    for cx in [-360.0, 360.0] {
        let mut plinth = BRep::create_block_with_hole(280.0, 280.0, 42.0, 82.0);
        plinth.transform(&Xform::translation(cx, 0.0, 21.0));
        doc.add_brep(plinth, "BayPlinth")
            .map_err(|e| e.to_string())?;

        doc.active_layer = shells;
        let a0 = Primitives::arc(
            &Point::new(cx - 340.0, -320.0, 615.0),
            &Point::new(cx - 340.0, 0.0, 790.0),
            &Point::new(cx - 340.0, 320.0, 615.0),
        );
        let a1 = Primitives::arc(
            &Point::new(cx, -345.0, 615.0),
            &Point::new(cx, 0.0, 875.0),
            &Point::new(cx, 345.0, 615.0),
        );
        let a2 = Primitives::arc(
            &Point::new(cx + 340.0, -320.0, 615.0),
            &Point::new(cx + 340.0, 0.0, 790.0),
            &Point::new(cx + 340.0, 320.0, 615.0),
        );
        doc.add_nurbs_surface(Primitives::create_loft(&[a0, a1, a2], 2), "BayVault")
            .map_err(|e| e.to_string())?;
        doc.active_layer = timber;
    }

    doc.active_layer = notes;
    doc.add_nurbs_curve(
        Primitives::ellipse(0.0, 0.0, 1.5, 920.0, 500.0),
        "PerimeterEllipse",
    )
    .map_err(|e| e.to_string())?;
    doc.selection.clear();
    let _ = run_by_id(doc, "view.fit", &json!({}));
    Ok(())
}

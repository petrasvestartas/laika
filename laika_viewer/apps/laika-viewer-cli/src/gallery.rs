//! Pure-Rust generator for all 12 real `wgpu` tutorial viewport screenshots (`t01..t12.png`)
//! and all 12 Wood-style 3-panel technical diagrams (`explain-01..12.png`), using authentic
//! `laika_rs` BRep, trimmed hole, plane-cut, rational NURBS curve/surface, and `Element` geometry.

use laika_rs::element::ElementFeature;
use laika_rs::{
    Arrowhead, BRep, Element, Line, Plane, Point, PointCloud, Polyline, Primitives, Vector, Xform,
};
use laika_viewer_doc::Document;
use laika_viewer_engine::{run_by_id, run_command_line};
use laika_viewer_geometry::{Gizmo, GizmoAxis, GizmoHandle};
use laika_viewer_model::{Rgba8, ThemeTokens};
use laika_viewer_render::diagram::DiagramVisual;
use laika_viewer_render::{
    DiagramCard, DisplayStyle, GizmoDrawState, RenderDevice, TechnicalSheet, encode_rgba_png,
    render_scene_rgba8, render_technical_sheet_png,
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
        // Stage 01 (L0 Model): SI/mm calibrated triad — timber BRep prism, perforated BRep block, and BRep sphere.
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
        // Stage 02 (L1 Geometry): Scale-matched Orthographic isometric pavilion + active 3D Gumball.
        2 => {
            let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
            doc.camera.orthographic = true;
            gizmo = Some(GizmoDrawState {
                gizmo: Gizmo::world_at([0.0, -320.0, 580.0]),
                active_handle: Some(GizmoHandle::Translate(GizmoAxis::Z)),
            });
        }
        // Stage 03 (L1 Mesh): Analytic `oct32` BRep block-with-hole, torus, and rational NURBS helix.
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
        // Stage 04 (L1 Render): Arctic clay dome shading on a bicubic NURBS wave canopy + revolved vessel + columns.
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
        // Stage 05 (L1 Picking): X-Ray Fresnel translucency revealing internal through-hole & torus/cone assembly.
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
        // Stage 06 (L3 Document): Live horizontal section plane (`z <= 590 mm`) slicing the multi-layer pavilion.
        6 => {
            let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
            doc.display.section_plane = Some([0.0, 0.0, -1.0, 595.0]);
        }
        // Stage 07 (L4 Formats): Lit normal-bearing survey PointCloud dome over BRep cylinder & cone monument.
        7 => {
            let mut cloud = PointCloud::default();
            for ix in -14..=14 {
                for iy in -14..=14 {
                    let x = f64::from(ix) * 34.0;
                    let y = f64::from(iy) * 34.0;
                    let r = (x * x + y * y).sqrt() / 240.0;
                    let z = 290.0 + 95.0 * r.cos();
                    cloud.add_point(&Point::new(x, y, z));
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
        // Stage 08 (L5 Commands): Clean parametric catalog row created purely via `<area>.<thing>` commands.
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
        // Stage 09 (L6 UI): Full showcase pavilion with selected PrimaryBeam & live Gumball.
        9 => {
            let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
            gizmo = Some(GizmoDrawState {
                gizmo: Gizmo::world_at([0.0, -320.0, 580.0]),
                active_handle: None,
            });
        }
        // Stage 10 (L6 MCP): Agent-authored timber portal frame with perforated steel base plates,
        // mortised timber `Element` posts & beams, and a lofted NURBS barrel roof (zero overlap!).
        10 => {
            build_mcp_timber_portal_scene(&mut doc)?;
        }
        // Stage 11 (Apps CLI): Analytical `BRep::cut_by_plane` bevelled planar BReps + perforated block + NURBS wall.
        11 => {
            let solids = doc.create_layer("CutSolids", Rgba8::rgb(212, 178, 136), None);
            let shells = doc.create_layer("Shells", Rgba8::rgb(132, 174, 198), None);
            doc.active_layer = solids;

            // `BRep::cut_by_plane` keeps the half-space the plane normal points toward.
            let mut box_b = BRep::create_box(220.0, 220.0, 400.0);
            box_b.transform(&Xform::translation(-360.0, 0.0, 200.0));
            let cut1 = box_b.cut_by_plane(&Plane::from_point_normal(
                Point::new(-360.0, 0.0, 270.0),
                Vector::new(0.32, -0.28, -0.90),
                Some(true),
            ));
            doc.add_brep(cut1, "BevelColumn")
                .map_err(|e| e.to_string())?;

            let mut pyr_b = BRep::create_pyramid(280.0, 360.0);
            pyr_b.transform(&Xform::translation(0.0, 0.0, 0.0));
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
        // Stage 12 (Root Web): Two-bay NURBS vault & timber/BRep colonnade for browser WebGPU.
        _ => {
            build_two_bay_colonnade_scene(&mut doc)?;
        }
    }
    Ok((doc, gizmo))
}

fn build_mcp_timber_portal_scene(doc: &mut Document) -> Result<(), String> {
    let bases = doc.create_layer("SteelBases", Rgba8::rgb(142, 162, 178), None);
    let timber = doc.create_layer("TimberFrame", Rgba8::rgb(214, 178, 132), None);
    let canopy = doc.create_layer("NurbsRoof", Rgba8::rgb(128, 174, 200), None);
    let notes = doc.create_layer("Vectors", Rgba8::rgb(0, 124, 85), None);

    // 4 perforated steel base plates (`z = 0..36 mm`) + 4 timber `Element` posts (`z = 36..516 mm`).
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

    // 2 longitudinal `Element` beams (`z = 516..636 mm`) with exterior cross-lap joint pockets.
    doc.active_layer = timber;
    let mut selected_beam = None;
    for sy in [-280.0_f64, 280.0_f64] {
        let mut beam = Element::from_brep(BRep::create_box(1_040.0, 96.0, 120.0), "TieBeam");
        let y_face = if sy < 0.0 { -48.4 } else { 48.4 };
        let pockets: Vec<Polyline> = [-420.0_f64, 0.0, 420.0]
            .into_iter()
            .map(|cx| {
                if sy < 0.0 {
                    Polyline::new(vec![
                        Point::new(cx - 48.0, y_face, -60.0),
                        Point::new(cx + 48.0, y_face, -60.0),
                        Point::new(cx + 48.0, y_face, 10.0),
                        Point::new(cx - 48.0, y_face, 10.0),
                        Point::new(cx - 48.0, y_face, -60.0),
                    ])
                } else {
                    Polyline::new(vec![
                        Point::new(cx + 48.0, y_face, -60.0),
                        Point::new(cx - 48.0, y_face, -60.0),
                        Point::new(cx - 48.0, y_face, 10.0),
                        Point::new(cx + 48.0, y_face, 10.0),
                        Point::new(cx + 48.0, y_face, -60.0),
                    ])
                }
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

    // 3 transverse timber rafters (`z = 636..716 mm`) supporting a smooth NURBS roof shell (`z = 720..900 mm`).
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
    let roof = Primitives::create_loft(&[r0, r1, r2], 2);
    doc.add_nurbs_surface(roof, "BarrelShell")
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
        let vault = Primitives::create_loft(&[a0, a1, a2], 2);
        doc.add_nurbs_surface(vault, "BayVault")
            .map_err(|e| e.to_string())?;
        doc.active_layer = timber;
    }

    doc.active_layer = notes;
    let ring = Primitives::ellipse(0.0, 0.0, 1.5, 920.0, 500.0);
    doc.add_nurbs_curve(ring, "PerimeterEllipse")
        .map_err(|e| e.to_string())?;
    doc.selection.clear();
    let _ = run_by_id(doc, "view.fit", &json!({}));
    Ok(())
}

fn card(
    badge: &str,
    title: &str,
    formula: &str,
    bullets: [&str; 3],
    kind: DiagramVisual,
) -> DiagramCard {
    DiagramCard {
        badge: badge.to_owned(),
        title: title.to_owned(),
        formula: formula.to_owned(),
        bullets: bullets.into_iter().map(str::to_owned).collect(),
        kind,
    }
}

fn tutorial_sheets() -> Vec<(&'static str, TechnicalSheet)> {
    vec![
        (
            "01-model",
            TechnicalSheet {
                kicker: "TUTORIAL 01 · L0 LAIKA-VIEWER-MODEL".to_owned(),
                heading: "Layered Craft Workspace, SI Units, and Theme Tokens".to_owned(),
                subtitle: "Strict L0->L6 crate DAG, hostile-input finiteness guards, and zero-hardcode ThemeTokens.".to_owned(),
                cards: [
                    card("L0->L6", "Acyclic Crate Stack", "lower -> higher = forbidden", ["Zero egui/wgpu/laika_rs in L0", "wasm32 clean below native apps", "Result<T> everywhere, zero unwrap"], DiagramVisual::LayeredStack),
                    card("SI / MM", "Boundary Unit Contract", "1.0 m = 1,000.0 mm (Z is up)", ["Camera & volume in SI m / m^3", "CAD geometry in millimetres", "|coord| <= 10^10 mm guard"], DiagramVisual::UnitScaleAndBounds),
                    card("IDS", "Dotted Command Grammar", "<area>.<thing>[.<variant>]", ["solid.box, view.fit, doc.undo", "1-based EntityId GPU pick slot", "Wood-light drafting ThemeTokens"], DiagramVisual::DottedCommandBus),
                ],
            },
        ),
        (
            "02-geometry",
            TechnicalSheet {
                kicker: "TUTORIAL 02 · L1 LAIKA-VIEWER-GEOMETRY".to_owned(),
                heading: "Reverse-Z SI Camera, CPlane, OSnap, and 13-Handle Gumball".to_owned(),
                subtitle: "Matched Perspective/Ortho scale, cursor-pinned zoom, and skew-ray gizmo axis solver.".to_owned(),
                cards: [
                    card("REV-Z", "Infinite Reverse-Z", "z_ndc = z_near / (-z_cam)", ["z_near = 0.02 * dist -> 1.0..0.0", "Eliminates distant z-fighting", "Ortho h = d * tan(fov_y / 2)"], DiagramVisual::ReverseZFrustum),
                    card("CPLANE", "Orthonormal CAD Frame", "P_world = O + u*X + v*Y + w*Z", ["Gram-Schmidt 3-point constructor", "Local, w-world, @rel, r<deg polar", "6-tier OSnap within 12 px"], DiagramVisual::UnitScaleAndBounds),
                    card("GIZMO", "Skew-Ray Axis Solver", "s* = (b*e - c*d) / (a*c - b^2)", ["Bijective handle IDs 0..=12", "Grazing guard |u x v|^2 > 1e-8", "Pivot conjugation T(p)*R*T(-p)"], DiagramVisual::SkewRayGizmo),
                ],
            },
        ),
        (
            "03-mesh",
            TechnicalSheet {
                kicker: "TUTORIAL 03 · L1 LAIKA-VIEWER-MESH".to_owned(),
                heading: "Cigolle oct32 Normals, Analytic BRep/NURBS, and Edge Facing".to_owned(),
                subtitle: "Per-face BRep tessellation, exact NURBS normal_at(u,v), and oct16x2 silhouette culling.".to_owned(),
                cards: [
                    card("OCT32", "Octahedral Unit Normals", "Snorm16x2 -> < 0.014 deg error", ["24 B GpuVertex, 112 B InstanceRow", "48 B StrokeSegment (facing_oct)", "Analytic BRep & NURBS normals"], DiagramVisual::OctahedralSphere),
                    card("REBASE", "f64 Camera Rebasing", "t_gpu = f32(T_world - anchor_mm)", ["1 ULP at 10^7 mm is 1.0 mm in f32", "Subtracting f64 anchor restores um", "Re-anchors only every 50 metres"], DiagramVisual::AnchorRebasePrecision),
                    card("BREP", "Topological CAD Edges", "face_meshes_q + m_curves_3d", ["Zero normal bleed across 90 deg", "Suppresses periodic cylinder seams", "Packs (n0, n1) oct16 facing pair"], DiagramVisual::StudioShadingLobes),
                ],
            },
        ),
        (
            "04-render",
            TechnicalSheet {
                kicker: "TUTORIAL 04 · L1 LAIKA-VIEWER-RENDER (PASSES)".to_owned(),
                heading: "WGPU 29 Studio Shading, Arctic Dome, and Hidden-Line Ribbons".to_owned(),
                subtitle: "Cofactor normal transforms, section clipping, and backface-culled screen-space strokes.".to_owned(),
                cards: [
                    card("UBO", "144 B FrameUniform", "16-byte WebGPU struct alignment", ["Headless + windowed RenderDevice", "256 MiB portable buffer cap", "Naga-validated WGSL shader suite"], DiagramVisual::LayeredStack),
                    card("SHADE", "Cofactor & Arctic Modes", "n_w = normalize(adj(M) * n_local)", ["Preserves perpendicularity under scale", "Arctic clay dome + X-Ray Fresnel", "Section plane backface cut tint"], DiagramVisual::StudioShadingLobes),
                    card("RIBBON", "Hidden-Line Ribbon Pass", "dot(n0,V)>0 || dot(n1,V)>0", ["Culls back-facing solid edges", "0.04% multiplicative Reverse-Z bias", "Procedural Z-up CPlane grid fade"], DiagramVisual::ReverseZFrustum),
                ],
            },
        ),
        (
            "05-picking",
            TechnicalSheet {
                kicker: "TUTORIAL 05 · L1 LAIKA-VIEWER-RENDER (PICK & DIAGRAMS)".to_owned(),
                heading: "Cropped Rg32Uint GPU Picking and Pure-Rust Technical Sheets".to_owned(),
                subtitle: "19x19 scissor ID readback, offscreen RGBA8 PNG snapshots, and ab_glyph drafting.".to_owned(),
                cards: [
                    card("PICK", "19x19 Scissor ID Window", "Rg32Uint = (entity_slot, sub_id)", ["256-byte row-aligned GPU readback", "Section-plane discard parity", "Handles both solids and thin curves"], DiagramVisual::CroppedPickWindow),
                    card("SNAP", "Offscreen PNG Verification", "render_scene_rgba8 -> encode_png", ["Identical Rgba8Unorm + Depth32Float", "Drives CLI --render & regression tests", "Zero window server required"], DiagramVisual::StudioShadingLobes),
                    card("SHEET", "Wood-Style Vector Cards", "ab_glyph + AA line rasterizer", ["100% pure Rust (zero JS/Mermaid)", "Styled from ThemeTokens::wood_light", "Deterministic PNG documentation"], DiagramVisual::LayeredStack),
                ],
            },
        ),
        (
            "06-document",
            TechnicalSheet {
                kicker: "TUTORIAL 06 · L3 LAIKA-VIEWER-DOC".to_owned(),
                heading: "Session-Backed Document, Layer Tree, and Lossless Undo Ring".to_owned(),
                subtitle: "Authoritative scene state mapping monotonic EntityIds to laika_rs::Session GUIDs.".to_owned(),
                cards: [
                    card("DOC", "Session + EntityIndex", "EntityId(1..N) <-> Session GUID", ["Hierarchical Layer color/visibility", "Object / Edge / Face SelectionState", "Incremental revision counter"], DiagramVisual::LayeredStack),
                    card("UNDO", "64-Step Protobuf Ring", "pb_dumps() <-> pb_loads()", ["Captures exact geometry + xforms", "Restores layers & entity records", "Prunes stale selection IDs safely"], DiagramVisual::UndoSnapshotRing),
                    card("SYNC", "ScenePacket Extraction", "(ScenePacket, AABB, Vec<Snap>)", ["Splits 3x3 model vs f64 translation", "Inherits layer colors cleanly", "Collects endpoint OSnap candidates"], DiagramVisual::AnchorRebasePrecision),
                ],
            },
        ),
        (
            "07-formats",
            TechnicalSheet {
                kicker: "TUTORIAL 07 · L4 LAIKA-VIEWER-IO".to_owned(),
                heading: "Hostile-Input Gates, laika_proto .pb/.json, .obj/.xyz, and .laika".to_owned(),
                subtitle: "128 MiB ceiling, 500k object cap, finiteness checks, and full-project .laika archives.".to_owned(),
                cards: [
                    card("GATE", "Hostile-Input Firewall", "bytes <= 128 MiB, objs <= 500k", ["Rejects NaN/Inf world transforms", "Bounds-checks negative/OOB OBJ faces", "Caps line loops at 5M lines"], DiagramVisual::WireEnvelopeGuard),
                    card("PROTO", "Cross-Language Kernel IO", "laika_cpp <-> laika_py <-> laika_rs", ["Binary .pb & sorted canonical .json", "Merged world-space .obj export", "Double-precision .xyz point clouds"], DiagramVisual::OctahedralSphere),
                    card("ARCHIVE", "Versioned .laika Envelope", "camera + layers + session_pb_hex", ["Round-trips view, CPlane & styles", "Preserves custom layer assignments", "Parses YAML scene & stage manifests"], DiagramVisual::UndoSnapshotRing),
                ],
            },
        ),
        (
            "08-commands",
            TechnicalSheet {
                kicker: "TUTORIAL 08 · L5 LAIKA-VIEWER-ENGINE".to_owned(),
                heading: "Dotted Lowercase Engine Commands and Dual Shorthand/JSON Parser".to_owned(),
                subtitle: "38 deterministic commands (<area>.<thing>) backed by laika_rs BRep & NURBS kernels.".to_owned(),
                cards: [
                    card("SPEC", "Self-Describing Registry", "id + label + params + json_schema()", ["Validated <area>.<thing> grammar", "Auto-snapshots undo on mutates_doc", "Zero modal dialogs in engine calls"], DiagramVisual::DottedCommandBus),
                    card("PARSE", "CAD Shorthand + JSON", "solid.box 120 240 600 == {\"dx\":...}", ["Resolves CPlane/w/@/polar tokens", "Supports key=value overrides", "Fuzzy prefix/label dock completion"], DiagramVisual::UnitScaleAndBounds),
                    card("OPS", "BRep, NURBS & Measure", "block_with_hole | cut_plane | revolve", ["Box, Cylinder, Sphere, Cone, Torus", "Arc, Circle, Extrude, Wave, Revolve", "Exact SI m^3 volume & distance"], DiagramVisual::SkewRayGizmo),
                ],
            },
        ),
        (
            "09-ui",
            TechnicalSheet {
                kicker: "TUTORIAL 09 · L6 LAIKA-VIEWER-UI-EGUI".to_owned(),
                heading: "Data-Driven egui Workbench and Offscreen Reverse-Z Viewport".to_owned(),
                subtitle: "Serde UiState, ThemeTokens styling, and register_native_texture 3D integration.".to_owned(),
                cards: [
                    card("STATE", "Serializable UiState", "Serialize + Deserialize pure view", ["Panel toggles, dock draft & log", "Zero hidden widget geometry state", "Readable & drivable from CLI/MCP"], DiagramVisual::LayeredStack),
                    card("VIEW", "Offscreen Rgba8 + Depth32F", "Clear(0.0) + Compare::GreaterEqual", ["Registered as egui::TextureId", "Identical on Vulkan, Metal & WebGPU", "Live Gumball drag + slab ray pick"], DiagramVisual::CroppedPickWindow),
                    card("DOCK", "Toolbar, Panels & Dock", "Every button invokes engine::run_by_id", ["Layers visibility & object browser", "SI camera readout & quick primitives", "Interactive completion pills"], DiagramVisual::DottedCommandBus),
                ],
            },
        ),
        (
            "10-mcp",
            TechnicalSheet {
                kicker: "TUTORIAL 10 · L6 LAIKA-VIEWER-MCP".to_owned(),
                heading: "Pure-Rust Model Context Protocol (MCP) JSON-RPC 2.0 Server".to_owned(),
                subtitle: "Zero-Python/JS agent automation auto-generated from COMMANDS and serde UiState.".to_owned(),
                cards: [
                    card("RPC", "JSON-RPC 2.0 Transport", "initialize / tools/* / resources/*", ["Protocol revision 2024-11-05", "Graceful structured parse errors", "Stateless notifications ignored"], DiagramVisual::DottedCommandBus),
                    card("TOOLS", "Zero-Drift Tool Catalog", "COMMANDS[i].json_schema()", ["38 tools always match UI & CLI", "Drives BRep, NURBS & Element ops", "isError=true on domain Result::Err"], DiagramVisual::LayeredStack),
                    card("RES", "Live Document & UI URI", "laika://document/summary & ui/state", ["Exposes objects, layers & camera", "Reads serde UiState directly", "Drives headless & agent workflows"], DiagramVisual::UndoSnapshotRing),
                ],
            },
        ),
        (
            "11-cli",
            TechnicalSheet {
                kicker: "TUTORIAL 11 · APPS/LAIKA-VIEWER & LAIKA-VIEWER-CLI".to_owned(),
                heading: "Native Desktop Window, Headless CLI, and Layer-Boundary Linter".to_owned(),
                subtitle: "Local wgpu desktop workbench plus batch scripting, PNG rendering, and stage verifier.".to_owned(),
                cards: [
                    card("APP", "Native Desktop App", "eframe::run_native + Renderer::Wgpu", ["Opens .laika, .pb, .json, .obj, .xyz", "Boots showcase CAD scene by default", "Wayland + X11 + Metal + DX12"], DiagramVisual::WebAndDesktopParity),
                    card("CLI", "Batch & Render Subcommands", "exec | mcp | schema | render-tutorials", ["Chains --open, --cmd, --save, --render", "Renders headless 1280x720 PNGs", "Dumps full JSON command catalog"], DiagramVisual::CroppedPickWindow),
                    card("AUDIT", "Automated Rule Enforcement", "architecture_tests + verify-stages", ["Verifies L0->L6 Cargo.toml DAG", "Compiles Tutorials 1..=12 one-by-one", "Checks native + clippy + wasm32"], DiagramVisual::LayeredStack),
                ],
            },
        ),
        (
            "12-web",
            TechnicalSheet {
                kicker: "TUTORIAL 12 · ROOT LAIKA_VIEWER WASM & GITHUB PAGES".to_owned(),
                heading: "Zero-JS WebAssembly Viewer, Trunk Bundle, and Chrome WebGPU".to_owned(),
                subtitle: "One Rust codebase compiled to native desktop, CLI/MCP, and browser WebGPU.".to_owned(),
                cards: [
                    card("WASM", "eframe::WebRunner Entry", "#[wasm_bindgen(start)] pub fn run_web()", ["Mounts full-viewport #canvas", "Parses ?cmd=, ?style=, ?ortho= URLs", "Exports execute_command_json()"], DiagramVisual::WebAndDesktopParity),
                    card("HTML", "Zero-JS Trunk Shell", "<link data-trunk rel=\"rust\" .../>", ["Zero handwritten .js/.ts in viewer", "Copies NotoSans & stage YAML decks", "Corner link opens /laika/docs/"], DiagramVisual::LayeredStack),
                    card("CI", "Verified Pages Pipeline", "viewer-check.yml -> viewer-pages.yml", ["wasm32 + xtest + clippy -D warnings", "wasm-opt -O3 + SPA 404.html route", "Verified in Chrome Vulkan WebGPU"], DiagramVisual::DottedCommandBus),
                ],
            },
        ),
    ]
}

//! Architectural and synthetic scenes for `laika-viewer-cli render-tutorials`,
//! plus TrueType font discovery (`load_diagram_font`).

use laika_rs::element::ElementFeature;
use laika_rs::{
    Arrowhead, BRep, Element, Line, Plane, Point, PointCloud, Polyline, Primitives, Vector, Xform,
};
use laika_viewer_doc::Document;
use laika_viewer_engine::{run_by_id, run_command_line};
use laika_viewer_model::Rgba8;
use serde_json::json;
use std::path::{Path, PathBuf};

pub(crate) const WOOD_GREY: Rgba8 = Rgba8::rgb(214, 214, 212);
pub(crate) const WOOD_TIMBER: Rgba8 = Rgba8::rgb(180, 148, 110);
pub(crate) const WOOD_GREEN: Rgba8 = Rgba8::rgb(0, 124, 85);

/// Locate a sans-serif `.ttf` font in `assets/text/` or standard Linux/macOS system paths.
pub fn load_diagram_font(viewer_root: &Path) -> Result<Vec<u8>, String> {
    let candidates = [
        viewer_root.join("assets/text/NotoSans-Regular.ttf"),
        viewer_root.join("assets/text/NotoSans-Regular.subset.ttf"),
        PathBuf::from("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf"),
        PathBuf::from("/usr/share/fonts/noto/NotoSans-Regular.ttf"),
        PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
        PathBuf::from("/System/Library/Fonts/Supplemental/Arial.ttf"),
    ];
    for path in &candidates {
        if let Ok(bytes) = std::fs::read(path) {
            return Ok(bytes);
        }
    }
    Err(
        "no TrueType font found; place a .ttf at assets/text/NotoSans-Regular.ttf or install fonts-noto-core"
            .to_owned(),
    )
}

pub fn build_mcp_timber_portal_scene(doc: &mut Document) -> Result<(), String> {
    let bases = doc.create_layer("SteelBases", WOOD_GREY, None);
    let timber = doc.create_layer("TimberFrame", WOOD_TIMBER, None);
    let canopy = doc.create_layer("NurbsRoof", WOOD_GREY, None);
    let notes = doc.create_layer("Vectors", WOOD_GREEN, None);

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
    for sy in [-280.0_f64, 280.0_f64] {
        let mut beam = Element::from_brep(BRep::create_box(1_040.0, 96.0, 120.0), "TieBeam");
        let (y_face, sign) = if sy < 0.0 { (-48.4, 1.0) } else { (48.4, -1.0) };
        let pockets: Vec<Polyline> = [-420.0_f64, 0.0, 420.0]
            .into_iter()
            .map(|cx| {
                Polyline::new(vec![
                    Point::new(cx - 48.0 * sign, y_face, -60.0),
                    Point::new(cx + 48.0 * sign, y_face, -60.0),
                    Point::new(cx + 48.0 * sign, y_face, 10.0),
                    Point::new(cx - 48.0 * sign, y_face, 10.0),
                    Point::new(cx - 48.0 * sign, y_face, -60.0),
                ])
            })
            .collect();
        beam.features
            .push(ElementFeature::new("joint", 0, pockets, "mortise_housing"));
        let id = doc.add_element(beam, "TieBeam");
        doc.transform_entities(&[id], &Xform::translation(0.0, sy, 576.0));
    }

    for sx in [-420.0_f64, 0.0, 420.0] {
        let mut rafter = Element::from_brep(BRep::create_box(80.0, 680.0, 80.0), "TransverseTie");
        rafter.place(&Xform::translation(sx, 0.0, 676.0));
        doc.add_element(rafter, "TransverseTie");
    }

    doc.active_layer = canopy;
    let arch = |x: f64, y: f64, z1: f64| {
        Primitives::arc(
            &Point::new(x, -y, 722.0),
            &Point::new(x, 0.0, z1),
            &Point::new(x, y, 722.0),
        )
    };
    let shell = Primitives::create_loft(
        &[
            arch(-500.0, 350.0, 865.0),
            arch(0.0, 370.0, 920.0),
            arch(500.0, 350.0, 865.0),
        ],
        2,
    );
    doc.add_nurbs_surface(shell, "BarrelShell")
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
    doc.camera.distance_m *= 1.08;
    Ok(())
}

pub fn build_two_bay_colonnade_scene(doc: &mut Document) -> Result<(), String> {
    let grey = doc.create_layer("Columns", WOOD_GREY, None);
    let timber = doc.create_layer("TimberBeams", WOOD_TIMBER, None);
    let notes = doc.create_layer("Annotations", WOOD_GREEN, None);

    doc.active_layer = grey;
    for sx in [-720.0, 0.0, 720.0] {
        for sy in [-300.0, 300.0] {
            let mut col = BRep::create_cylinder(42.0, 500.0);
            col.transform(&Xform::translation(sx, sy, 0.0));
            doc.add_brep(col, "Column").map_err(|e| e.to_string())?;
        }
    }
    doc.active_layer = timber;
    for sy in [-300.0, 300.0] {
        let mut beam = BRep::create_box(1_580.0, 92.0, 110.0);
        beam.transform(&Xform::translation(0.0, sy, 555.0));
        doc.add_brep(beam, "ContinuousBeam")
            .map_err(|e| e.to_string())?;
    }
    for cx in [-360.0, 360.0] {
        doc.active_layer = grey;
        let mut plinth = BRep::create_block_with_hole(280.0, 280.0, 42.0, 82.0);
        plinth.transform(&Xform::translation(cx, 0.0, 21.0));
        doc.add_brep(plinth, "BayPlinth")
            .map_err(|e| e.to_string())?;

        let arch = |x: f64, y: f64, z1: f64| {
            Primitives::arc(
                &Point::new(x, -y, 615.0),
                &Point::new(x, 0.0, z1),
                &Point::new(x, y, 615.0),
            )
        };
        let vault = Primitives::create_loft(
            &[
                arch(cx - 340.0, 320.0, 790.0),
                arch(cx, 345.0, 875.0),
                arch(cx + 340.0, 320.0, 790.0),
            ],
            2,
        );
        doc.add_nurbs_surface(vault, "BayVault")
            .map_err(|e| e.to_string())?;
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

pub fn build_potree_dome_scene(doc: &mut Document) -> Result<(), String> {
    let mut coords = Vec::new();
    let mut colors = Vec::new();
    for ix in -64..=64 {
        for iy in -64..=64 {
            let x = f64::from(ix) * 7.5;
            let y = f64::from(iy) * 7.5;
            let r2 = x * x + y * y;
            if !(68.0 * 68.0..=480.0 * 480.0).contains(&r2) {
                continue;
            }
            let rib = (y.atan2(x) * 6.0).cos() * 22.0;
            let z = 110.0 + 220.0 * (1.0 - r2 / (480.0 * 480.0)).max(0.0).sqrt() + rib;
            coords.extend_from_slice(&[x + 240.0, y, z]);
            let t = ((z - 100.0) / 250.0).clamp(0.0, 1.0);
            colors.extend_from_slice(&[
                (150.0 + 42.0 * t) as i32,
                (148.0 + 38.0 * t) as i32,
                (142.0 + 34.0 * t) as i32,
                255,
            ]);
        }
    }
    let mut cloud = PointCloud::from_coords(coords, colors, Vec::new());
    cloud.point_size = 3.6;
    cloud.build_lod(24.0, 2_048);
    let plinth = doc.create_layer("Monument", WOOD_TIMBER, None);
    doc.active_layer = plinth;
    doc.add_point_cloud(cloud, "PotreeRibbedDome")
        .map_err(|e| e.to_string())?;
    run_command_line(doc, "solid.block_with_hole -460,0,0 320 320 96 95")
        .map_err(|e| e.to_string())?;
    doc.selection.clear();
    Ok(())
}

pub fn build_plane_cut_scene(doc: &mut Document) -> Result<(), String> {
    let timber = doc.create_layer("CutSolids", WOOD_TIMBER, None);
    let grey = doc.create_layer("Shells", WOOD_GREY, None);
    doc.active_layer = timber;

    let mut box_b = BRep::create_box(220.0, 220.0, 400.0);
    box_b.transform(&Xform::translation(-360.0, 0.0, 200.0));
    let p1 = Plane::from_point_normal(
        Point::new(-360.0, 0.0, 270.0),
        Vector::new(0.32, -0.28, -0.90),
        Some(true),
    );
    doc.add_brep(box_b.cut_by_plane(&p1), "BevelColumn")
        .map_err(|e| e.to_string())?;

    let pyr_b = BRep::create_pyramid(280.0, 360.0);
    let p2 = Plane::from_point_normal(
        Point::new(0.0, 0.0, 210.0),
        Vector::new(-0.18, 0.22, -0.96),
        Some(true),
    );
    doc.add_brep(pyr_b.cut_by_plane(&p2), "TruncatedFrustum")
        .map_err(|e| e.to_string())?;

    doc.active_layer = grey;
    let arc = Primitives::arc(
        &Point::new(280.0, -170.0, 0.0),
        &Point::new(430.0, 0.0, 0.0),
        &Point::new(280.0, 170.0, 0.0),
    );
    let wall = Primitives::create_extrusion(&arc, &Vector::new(0.0, 0.0, 320.0));
    doc.add_nurbs_surface(wall, "CurvedWall")
        .map_err(|e| e.to_string())?;
    doc.selection.clear();
    doc.display.lighting = true;
    Ok(())
}

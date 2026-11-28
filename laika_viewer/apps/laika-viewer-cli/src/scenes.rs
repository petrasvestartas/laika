//! Multi-element architectural assemblies for Tutorials 10 & 12 (`build_mcp_timber_portal_scene`,
//! `build_two_bay_colonnade_scene`) and graceful TrueType font discovery (`load_diagram_font`).

use laika_rs::element::ElementFeature;
use laika_rs::{Arrowhead, BRep, Element, Line, Point, Polyline, Primitives, Xform};
use laika_viewer_doc::Document;
use laika_viewer_engine::run_by_id;
use laika_viewer_model::Rgba8;
use serde_json::json;
use std::path::{Path, PathBuf};

/// Locate a sans-serif `.ttf` font in `assets/text/` or standard Linux/macOS system paths so
/// `render-tutorials` works both inside the monorepo and in a standalone learner directory.
pub fn load_diagram_font(viewer_root: &Path) -> Result<Vec<u8>, String> {
    let candidates = [
        viewer_root.join("assets/text/NotoSans-Regular.ttf"),
        viewer_root.join("assets/text/NotoSans-Regular.subset.ttf"),
        PathBuf::from("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf"),
        PathBuf::from("/usr/share/fonts/noto/NotoSans-Regular.ttf"),
        PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
        PathBuf::from("/System/Library/Fonts/Supplemental/Arial.ttf"),
    ];
    for p in &candidates {
        if let Ok(bytes) = std::fs::read(p) {
            return Ok(bytes);
        }
    }
    Err(
        "no TrueType font found; place a .ttf at assets/text/NotoSans-Regular.ttf or install fonts-noto-core"
            .to_owned(),
    )
}

pub fn build_mcp_timber_portal_scene(doc: &mut Document) -> Result<(), String> {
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
        let (y_face, s) = if sy < 0.0 { (-48.4, 1.0) } else { (48.4, -1.0) };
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
    doc.camera.distance_m *= 1.12;
    if let Some(id) = selected_beam {
        doc.selection.select_single(id, None);
    }
    Ok(())
}

pub fn build_two_bay_colonnade_scene(doc: &mut Document) -> Result<(), String> {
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

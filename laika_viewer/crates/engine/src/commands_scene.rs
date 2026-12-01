//! Timber `Element` joinery (`element.box`, `element.attributes`, `element.interactions`)
//! and document lifecycle commands (`doc.demo_scene`, `doc.undo`, `doc.redo`, `doc.clear`).

use crate::commands_solids::{opt_vec3, place_origin, pos_f64};
use crate::spec::CommandOutput;
use laika_rs::element::ElementFeature;
use laika_rs::{Arrowhead, BRep, Element, Line, Point, Polyline, Primitives, Session};
use laika_viewer_doc::Document;
use laika_viewer_model::{LayerId, Result, Rgba8};
use serde_json::{Value, json};

pub fn cmd_element_box(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let (dx, dy, dz) = (
        pos_f64(args, "dx")?,
        pos_f64(args, "dy")?,
        pos_f64(args, "dz")?,
    );
    let mut elem = Element::from_brep(BRep::create_box(dx, dy, dz), "TimberBeam");
    let (y_front, pw, pd, z_top) = (-dy * 0.5 - 0.4, dx * 0.16, dz * 0.45, dz * 0.5);
    let front_pocket = Polyline::new(vec![
        Point::new(-pw, y_front, z_top - pd),
        Point::new(pw, y_front, z_top - pd),
        Point::new(pw, y_front, z_top),
        Point::new(-pw, y_front, z_top),
        Point::new(-pw, y_front, z_top - pd),
    ]);
    let z_seat = dz * 0.5 + 0.4;
    let top_seat = Polyline::new(vec![
        Point::new(-pw, -dy * 0.5, z_seat),
        Point::new(pw, -dy * 0.5, z_seat),
        Point::new(pw, dy * 0.5, z_seat),
        Point::new(-pw, dy * 0.5, z_seat),
        Point::new(-pw, -dy * 0.5, z_seat),
    ]);
    elem.features.push(ElementFeature::new(
        "joint",
        0,
        vec![front_pocket, top_seat],
        "cross_lap",
    ));
    let id = doc.add_element(elem, "TimberBeam");
    place_origin(doc, id, [origin[0], origin[1], origin[2] + dz * 0.5]);
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "element.box".to_owned(),
        message: format!("Created Timber Element #{} with cross-lap joinery", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

/// Populate an architectural showcase pavilion uniting `laika_rs` BReps, jointed timber
/// `Element` beams, a double-curved NURBS lofted vault canopy, and directional annotations.
pub fn cmd_doc_demo_scene(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    let keep_layers_panel = doc.display.layers_panel;
    let fresh = Document::new();
    doc.session = fresh.session;
    doc.records = fresh.records;
    doc.layers = fresh.layers;
    doc.active_layer = fresh.active_layer;
    doc.selection = fresh.selection;
    doc.camera = fresh.camera;
    doc.cplane = fresh.cplane;
    doc.gizmo = fresh.gizmo;
    doc.display = fresh.display;
    doc.display.layers_panel = keep_layers_panel;
    let solids_layer = doc.create_layer("Solids", Rgba8::rgb(212, 180, 140), None);
    let beams_layer = doc.create_layer(
        "Timber Beams",
        Rgba8::rgb(212, 180, 140),
        Some(solids_layer),
    );
    let surfaces_layer = doc.create_layer("Surfaces", Rgba8::rgb(132, 174, 198), None);
    let curves_layer = doc.create_layer("Annotations", Rgba8::rgb(0, 124, 85), None);

    let mut created = Vec::new();
    doc.active_layer = solids_layer;
    for sx in [-450.0, 450.0] {
        for sy in [-320.0, 320.0] {
            let col = doc.add_brep(BRep::create_cylinder(44.0, 520.0), "Column")?;
            place_origin(doc, col, [sx, sy, 0.0]);
            created.push(col);
        }
    }
    doc.active_layer = beams_layer;
    for sy in [-320.0_f64, 320.0_f64] {
        let mut beam = Element::from_brep(BRep::create_box(1_060.0, 96.0, 120.0), "PrimaryBeam");
        let (y_out, s) = if sy < 0.0 { (-48.4, 1.0) } else { (48.4, -1.0) };
        let notch = Polyline::new(vec![
            Point::new(-75.0 * s, y_out, 0.0),
            Point::new(75.0 * s, y_out, 0.0),
            Point::new(75.0 * s, y_out, 60.0),
            Point::new(-75.0 * s, y_out, 60.0),
            Point::new(-75.0 * s, y_out, 0.0),
        ]);
        beam.features
            .push(ElementFeature::new("joint", 0, vec![notch], "cross_lap"));
        let id = doc.add_element(beam, "PrimaryBeam");
        place_origin(doc, id, [0.0, sy, 580.0]);
        created.push(id);
    }

    doc.active_layer = solids_layer;
    let plinth = doc.add_brep(
        BRep::create_block_with_hole(340.0, 340.0, 46.0, 95.0),
        "OculusPlinth",
    )?;
    place_origin(doc, plinth, [0.0, 0.0, 23.0]);
    created.push(plinth);

    doc.active_layer = surfaces_layer;
    let arch = |x: f64, y: f64, z0: f64, z1: f64| {
        Primitives::arc(
            &Point::new(x, -y, z0),
            &Point::new(x, 0.0, z1),
            &Point::new(x, y, z0),
        )
    };
    let vault = Primitives::create_loft(
        &[
            arch(-500.0, 355.0, 645.0, 825.0),
            arch(0.0, 385.0, 650.0, 915.0),
            arch(500.0, 355.0, 645.0, 825.0),
        ],
        2,
    );
    created.push(doc.add_nurbs_surface(vault, "VaultCanopy")?);

    doc.active_layer = curves_layer;
    created.push(doc.add_nurbs_curve(Primitives::circle(0.0, 0.0, 1.5, 660.0), "PlanCircle")?);
    let mut load_vec = Line::new(0.0, 0.0, 1_095.0, 0.0, 0.0, 925.0);
    load_vec.arrowhead = Arrowhead::END;
    load_vec.width = 2.6;
    created.push(doc.add_line(load_vec, "LoadVector"));

    let bounds = doc.selection_or_scene_bounds();
    if bounds.is_valid() {
        let _ = doc.camera.fit_bounds(&bounds, 16.0 / 9.0);
    }
    if let Some(&primary) = created.get(4) {
        doc.selection.select_single(primary, None);
    }
    Ok(CommandOutput {
        command_id: "doc.demo_scene".to_owned(),
        message: format!(
            "Built showcase CAD scene ({} objects across {} layers)",
            created.len(),
            doc.layers.len()
        ),
        created,
        data: json!({ "layers": doc.layers.len() }),
    })
}

pub fn cmd_doc_undo(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    let did = doc.undo()?;
    let msg = if did {
        "Undid last command"
    } else {
        "Nothing to undo"
    };
    Ok(CommandOutput {
        command_id: "doc.undo".to_owned(),
        message: msg.to_owned(),
        created: Vec::new(),
        data: json!({ "undone": did }),
    })
}

pub fn cmd_doc_redo(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    let did = doc.redo()?;
    let msg = if did {
        "Redid command"
    } else {
        "Nothing to redo"
    };
    Ok(CommandOutput {
        command_id: "doc.redo".to_owned(),
        message: msg.to_owned(),
        created: Vec::new(),
        data: json!({ "redone": did }),
    })
}

pub fn cmd_doc_clear(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    doc.load_session(Session::new("laika_document"), LayerId::DEFAULT);
    Ok(CommandOutput {
        command_id: "doc.clear".to_owned(),
        message: "Cleared scene objects".to_owned(),
        created: Vec::new(),
        data: json!({}),
    })
}

pub fn cmd_element_attributes(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let on = args
        .get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(!doc.display.element_attributes);
    doc.display.element_attributes = on;
    doc.bump_revision();
    let s = if on { "On" } else { "Off" };
    Ok(CommandOutput {
        command_id: "element.attributes".to_owned(),
        message: format!("Element Attributes {s}"),
        created: Vec::new(),
        data: json!({ "enabled": on }),
    })
}

pub fn cmd_element_interactions(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let on = args
        .get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(!doc.display.element_interactions);
    doc.display.element_interactions = on;
    doc.bump_revision();
    let s = if on { "On" } else { "Off" };
    Ok(CommandOutput {
        command_id: "element.interactions".to_owned(),
        message: format!("Element Interactions {s}"),
        created: Vec::new(),
        data: json!({ "enabled": on }),
    })
}

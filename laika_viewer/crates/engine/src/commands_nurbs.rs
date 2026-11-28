//! Rational NURBS curve & surface commands (`curve.*`, `surface.*`) and the multi-layer
//! `doc.demo_scene` showcase pavilion built with `laika_rs::Primitives`.

use crate::commands_solids::{opt_vec3, place_origin, pos_f64, req_vec3, val_to_vec3};
use crate::spec::{CommandOutput, ParamSpec};
use laika_rs::element::ElementFeature;
use laika_rs::{Arrowhead, BRep, Element, Line, Point, Polyline, Primitives, Vector, Xform};
use laika_viewer_doc::Document;
use laika_viewer_model::{Error, Result, Rgba8, ensure_finite};
use serde_json::{Value, json};

pub const P_POINT: &[ParamSpec] = &[ParamSpec {
    name: "p",
    kind: "vec3",
    required: true,
    description: "Point [x,y,z] mm",
}];

pub const P_LINE: &[ParamSpec] = &[
    ParamSpec {
        name: "start",
        kind: "vec3",
        required: true,
        description: "Start [x,y,z] mm",
    },
    ParamSpec {
        name: "end",
        kind: "vec3",
        required: true,
        description: "End [x,y,z] mm",
    },
    ParamSpec {
        name: "arrow",
        kind: "bool",
        required: false,
        description: "Draw end arrowhead",
    },
];

pub const P_ARC: &[ParamSpec] = &[
    ParamSpec {
        name: "start",
        kind: "vec3",
        required: true,
        description: "Arc start [x,y,z] mm",
    },
    ParamSpec {
        name: "mid",
        kind: "vec3",
        required: true,
        description: "Arc interior point [x,y,z] mm",
    },
    ParamSpec {
        name: "end",
        kind: "vec3",
        required: true,
        description: "Arc end [x,y,z] mm",
    },
];

pub const P_POLY: &[ParamSpec] = &[ParamSpec {
    name: "points",
    kind: "points",
    required: true,
    description: "Array of [x,y,z] vertices in mm",
}];

pub const P_CIRCLE: &[ParamSpec] = &[
    ParamSpec {
        name: "center",
        kind: "vec3",
        required: false,
        description: "Center [x,y,z] mm",
    },
    ParamSpec {
        name: "radius",
        kind: "f64",
        required: true,
        description: "Radius (mm)",
    },
];

pub const P_EXTRUDE: &[ParamSpec] = &[
    ParamSpec {
        name: "radius",
        kind: "f64",
        required: false,
        description: "Profile radius (mm)",
    },
    ParamSpec {
        name: "direction",
        kind: "vec3",
        required: true,
        description: "Extrusion vector [dx,dy,dz] mm",
    },
];

pub const P_WAVE: &[ParamSpec] = &[
    ParamSpec {
        name: "origin",
        kind: "vec3",
        required: false,
        description: "Center [x,y,z] mm",
    },
    ParamSpec {
        name: "size",
        kind: "f64",
        required: true,
        description: "Plan span (mm)",
    },
    ParamSpec {
        name: "amplitude",
        kind: "f64",
        required: true,
        description: "Wave amplitude (mm)",
    },
];

pub const P_REVOLVE: &[ParamSpec] = &[
    ParamSpec {
        name: "origin",
        kind: "vec3",
        required: false,
        description: "Base center [x,y,z] mm",
    },
    ParamSpec {
        name: "radius",
        kind: "f64",
        required: true,
        description: "Outer profile radius (mm)",
    },
    ParamSpec {
        name: "height",
        kind: "f64",
        required: true,
        description: "Height along Z (mm)",
    },
];

pub fn cmd_curve_point(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let p = req_vec3(args, "p")?;
    let id = doc.add_point(Point::new(p[0], p[1], p[2]), "Point");
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "curve.point".to_owned(),
        message: format!("Created Point #{}", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

pub fn cmd_curve_line(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let (a, b) = (req_vec3(args, "start")?, req_vec3(args, "end")?);
    let mut line = Line::new(a[0], a[1], a[2], b[0], b[1], b[2]);
    if args.get("arrow").and_then(Value::as_bool).unwrap_or(false) {
        line.arrowhead = Arrowhead::END;
    }
    let id = doc.add_line(line, "Line");
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "curve.line".to_owned(),
        message: format!("Created Line #{}", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

pub fn cmd_curve_arc(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let (a, m, b) = (
        req_vec3(args, "start")?,
        req_vec3(args, "mid")?,
        req_vec3(args, "end")?,
    );
    let arc = Primitives::arc(
        &Point::new(a[0], a[1], a[2]),
        &Point::new(m[0], m[1], m[2]),
        &Point::new(b[0], b[1], b[2]),
    );
    let id = doc.add_nurbs_curve(arc, "Arc")?;
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "curve.arc".to_owned(),
        message: format!("Created Rational NURBS Arc #{}", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

pub fn cmd_curve_polyline(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let arr = args
        .get("points")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::invalid("missing `points` array"))?;
    if !(2..=100_000).contains(&arr.len()) {
        return Err(Error::invalid(
            "`points` requires between 2 and 100,000 vertices",
        ));
    }
    let mut pts = Vec::with_capacity(arr.len());
    for item in arr {
        let xyz = val_to_vec3(item, "polyline vertex")?;
        pts.push(Point::new(xyz[0], xyz[1], xyz[2]));
    }
    let id = doc.add_polyline(Polyline::new(pts), "Polyline")?;
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "curve.polyline".to_owned(),
        message: format!("Created Polyline #{}", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

pub fn cmd_curve_circle(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let c = opt_vec3(args, "center", [0.0, 0.0, 0.0])?;
    let r = pos_f64(args, "radius")?;
    let id = doc.add_nurbs_curve(Primitives::circle(c[0], c[1], c[2], r), "Circle")?;
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "curve.circle".to_owned(),
        message: format!("Created NURBS Circle #{} (R={r} mm)", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

pub fn cmd_surface_extrude(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let r = args.get("radius").and_then(Value::as_f64).unwrap_or(180.0);
    ensure_finite(r, "radius")?;
    if r <= 0.0 {
        return Err(Error::invalid("radius must be positive"));
    }
    let dir = req_vec3(args, "direction")?;
    let profile = Primitives::circle(0.0, 0.0, 0.0, r);
    let srf = Primitives::create_extrusion(&profile, &Vector::new(dir[0], dir[1], dir[2]));
    let id = doc.add_nurbs_surface(srf, "ExtrudedSurface")?;
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "surface.extrude".to_owned(),
        message: format!("Created Extruded NURBS Surface #{}", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

pub fn cmd_surface_wave(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let (size, amp) = (pos_f64(args, "size")?, pos_f64(args, "amplitude")?);
    let mut srf = Primitives::wave_surface(size, amp);
    srf.transform(&Xform::translation(
        origin[0] - size * 0.5,
        origin[1] - size * 0.5,
        origin[2],
    ));
    let id = doc.add_nurbs_surface(srf, "WaveCanopy")?;
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "surface.wave".to_owned(),
        message: format!("Created Bicubic NURBS Wave Surface #{}", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

pub fn cmd_surface_revolve(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let (r, h) = (pos_f64(args, "radius")?, pos_f64(args, "height")?);
    let profile = Primitives::arc(
        &Point::new(origin[0] + r * 0.58, origin[1], origin[2]),
        &Point::new(origin[0] + r, origin[1], origin[2] + h * 0.48),
        &Point::new(origin[0] + r * 0.72, origin[1], origin[2] + h),
    );
    let srf = Primitives::create_revolve(
        &profile,
        &Point::new(origin[0], origin[1], origin[2]),
        &Vector::new(0.0, 0.0, 1.0),
        core::f64::consts::TAU,
    );
    let id = doc.add_nurbs_surface(srf, "RevolvedShell")?;
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "surface.revolve".to_owned(),
        message: format!("Created Revolved NURBS Surface #{}", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

/// Populate a structurally coherent architectural showcase pavilion demonstrating `laika_rs`
/// BReps (cylinders + perforated plinth), timber `Element` beams with face-mounted joinery,
/// a double-curved NURBS arch-lofted vault canopy, and directional annotations.
pub fn cmd_doc_demo_scene(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    *doc = Document::new();
    let solids_layer = doc.create_layer("Solids", Rgba8::rgb(212, 180, 140), None);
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
    for sy in [-320.0_f64, 320.0_f64] {
        let mut beam = Element::from_brep(BRep::create_box(1_060.0, 96.0, 120.0), "PrimaryBeam");
        let y_out = if sy < 0.0 { -48.4 } else { 48.4 };
        let x_sign = if sy < 0.0 { 1.0 } else { -1.0 };
        let notch = Polyline::new(vec![
            Point::new(-75.0 * x_sign, y_out, 0.0),
            Point::new(75.0 * x_sign, y_out, 0.0),
            Point::new(75.0 * x_sign, y_out, 60.0),
            Point::new(-75.0 * x_sign, y_out, 60.0),
            Point::new(-75.0 * x_sign, y_out, 0.0),
        ]);
        beam.features
            .push(ElementFeature::new("joint", 0, vec![notch], "cross_lap"));
        let id = doc.add_element(beam, "PrimaryBeam");
        place_origin(doc, id, [0.0, sy, 580.0]);
        created.push(id);
    }

    let plinth = doc.add_brep(
        BRep::create_block_with_hole(340.0, 340.0, 46.0, 95.0),
        "OculusPlinth",
    )?;
    place_origin(doc, plinth, [0.0, 0.0, 23.0]);
    created.push(plinth);

    doc.active_layer = surfaces_layer;
    let arch_w = Primitives::arc(
        &Point::new(-500.0, -355.0, 645.0),
        &Point::new(-500.0, 0.0, 825.0),
        &Point::new(-500.0, 355.0, 645.0),
    );
    let arch_m = Primitives::arc(
        &Point::new(0.0, -385.0, 650.0),
        &Point::new(0.0, 0.0, 915.0),
        &Point::new(0.0, 385.0, 650.0),
    );
    let arch_e = Primitives::arc(
        &Point::new(500.0, -355.0, 645.0),
        &Point::new(500.0, 0.0, 825.0),
        &Point::new(500.0, 355.0, 645.0),
    );
    let vault = Primitives::create_loft(&[arch_w, arch_m, arch_e], 2);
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
            "Built showcase CAD scene ({} objects across 3 layers)",
            created.len()
        ),
        created,
        data: json!({ "layers": doc.layers.len() }),
    })
}

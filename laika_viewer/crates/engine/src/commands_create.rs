//! Geometry creation commands (`solid.*`, `curve.*`, `surface.*`, `element.*`, `doc.demo_scene`)
//! backed directly by `laika_rs` BRep, rational NURBS curve/surface, and `Element` kernels.

use crate::spec::{CommandOutput, ParamSpec};
use laika_rs::element::ElementFeature;
use laika_rs::{
    Arrowhead, BRep, Element, Geometry, Line, Plane, Point, Polyline, Primitives, Vector, Xform,
};
use laika_viewer_doc::Document;
use laika_viewer_model::{Error, Result, Rgba8, VolumeM3, ensure_bounded_mm, ensure_finite};
use serde_json::{Value, json};

pub const P_BOX: &[ParamSpec] = &[
    ParamSpec {
        name: "origin",
        kind: "vec3",
        required: false,
        description: "Base center [x,y,z] mm",
    },
    ParamSpec {
        name: "dx",
        kind: "f64",
        required: true,
        description: "Width along X (mm)",
    },
    ParamSpec {
        name: "dy",
        kind: "f64",
        required: true,
        description: "Depth along Y (mm)",
    },
    ParamSpec {
        name: "dz",
        kind: "f64",
        required: true,
        description: "Height along Z (mm)",
    },
];

pub const P_BLOCK_HOLE: &[ParamSpec] = &[
    ParamSpec {
        name: "origin",
        kind: "vec3",
        required: false,
        description: "Base center [x,y,z] mm",
    },
    ParamSpec {
        name: "dx",
        kind: "f64",
        required: true,
        description: "Width along X (mm)",
    },
    ParamSpec {
        name: "dy",
        kind: "f64",
        required: true,
        description: "Depth along Y (mm)",
    },
    ParamSpec {
        name: "dz",
        kind: "f64",
        required: true,
        description: "Height along Z (mm)",
    },
    ParamSpec {
        name: "hole_radius",
        kind: "f64",
        required: true,
        description: "Through-hole radius (mm)",
    },
];

pub const P_CYL: &[ParamSpec] = &[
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
        description: "Radius (mm)",
    },
    ParamSpec {
        name: "height",
        kind: "f64",
        required: true,
        description: "Height along Z (mm)",
    },
];

pub const P_SPHERE: &[ParamSpec] = &[
    ParamSpec {
        name: "origin",
        kind: "vec3",
        required: false,
        description: "Center [x,y,z] mm",
    },
    ParamSpec {
        name: "radius",
        kind: "f64",
        required: true,
        description: "Sphere radius (mm)",
    },
];

pub const P_TORUS: &[ParamSpec] = &[
    ParamSpec {
        name: "origin",
        kind: "vec3",
        required: false,
        description: "Center [x,y,z] mm",
    },
    ParamSpec {
        name: "major_radius",
        kind: "f64",
        required: true,
        description: "Ring radius (mm)",
    },
    ParamSpec {
        name: "minor_radius",
        kind: "f64",
        required: true,
        description: "Tube radius (mm)",
    },
];

pub const P_CUT_PLANE: &[ParamSpec] = &[
    ParamSpec {
        name: "origin",
        kind: "vec3",
        required: true,
        description: "Point on cutting plane [x,y,z] mm",
    },
    ParamSpec {
        name: "normal",
        kind: "vec3",
        required: true,
        description: "Plane normal [nx,ny,nz]",
    },
];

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

pub fn cmd_solid_box(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let dx = pos_f64(args, "dx")?;
    let dy = pos_f64(args, "dy")?;
    let dz = pos_f64(args, "dz")?;
    let brep = BRep::create_box(dx, dy, dz);
    let vol = VolumeM3::from_mm3(brep.volume().abs())?;
    let id = doc.add_brep(brep, "Box")?;
    place_origin(doc, id, [origin[0], origin[1], origin[2] + dz * 0.5]);
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "solid.box".to_owned(),
        message: format!("Created Box #{} ({dx}x{dy}x{dz} mm)", id.0),
        created: vec![id],
        data: json!({ "id": id.0, "volume_m3": vol.0 }),
    })
}

pub fn cmd_solid_block_with_hole(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let dx = pos_f64(args, "dx")?;
    let dy = pos_f64(args, "dy")?;
    let dz = pos_f64(args, "dz")?;
    let r = pos_f64(args, "hole_radius")?;
    if r * 2.0 >= dx.min(dy) * 0.96 {
        return Err(Error::invalid(
            "hole_radius must fit inside min(dx, dy) / 2",
        ));
    }
    let brep = BRep::create_block_with_hole(dx, dy, dz, r);
    let vol = VolumeM3::from_mm3(brep.volume().abs())?;
    let id = doc.add_brep(brep, "PerforatedBlock")?;
    place_origin(doc, id, [origin[0], origin[1], origin[2] + dz * 0.5]);
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "solid.block_with_hole".to_owned(),
        message: format!("Created Perforated BRep #{} (R={r} mm)", id.0),
        created: vec![id],
        data: json!({ "id": id.0, "volume_m3": vol.0 }),
    })
}

pub fn cmd_solid_cylinder(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let r = pos_f64(args, "radius")?;
    let h = pos_f64(args, "height")?;
    let id = doc.add_brep(BRep::create_cylinder(r, h), "Cylinder")?;
    place_origin(doc, id, origin);
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "solid.cylinder".to_owned(),
        message: format!("Created Cylinder #{} (R={r} mm, H={h} mm)", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

pub fn cmd_solid_sphere(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let r = pos_f64(args, "radius")?;
    let id = doc.add_brep(BRep::create_sphere(r), "Sphere")?;
    place_origin(doc, id, origin);
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "solid.sphere".to_owned(),
        message: format!("Created Sphere #{} (R={r} mm)", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

pub fn cmd_solid_cone(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let r = pos_f64(args, "radius")?;
    let h = pos_f64(args, "height")?;
    let id = doc.add_brep(BRep::create_cone(r, h), "Cone")?;
    place_origin(doc, id, origin);
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "solid.cone".to_owned(),
        message: format!("Created Cone #{} (R={r} mm, H={h} mm)", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

pub fn cmd_solid_torus(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let r_maj = pos_f64(args, "major_radius")?;
    let r_min = pos_f64(args, "minor_radius")?;
    if r_min >= r_maj {
        return Err(Error::invalid(
            "minor_radius must be smaller than major_radius",
        ));
    }
    let id = doc.add_brep(BRep::create_torus(r_maj, r_min), "Torus")?;
    place_origin(doc, id, origin);
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "solid.torus".to_owned(),
        message: format!("Created Torus #{} ({r_maj}/{r_min} mm)", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

pub fn cmd_solid_cut_plane(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let o = req_vec3(args, "origin")?;
    let n = req_vec3(args, "normal")?;
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len <= 1.0e-9 {
        return Err(Error::invalid("cutting plane normal cannot be zero"));
    }
    let target = doc
        .selection
        .primary()
        .ok_or_else(|| Error::invalid("select a BRep solid before running `solid.cut_plane`"))?;
    let rec = doc
        .record(target)
        .cloned()
        .ok_or_else(|| Error::not_found("selected entity not found"))?;
    let Some(Geometry::BRep(src_brep)) = doc.session.get_object(&rec.guid).cloned() else {
        return Err(Error::invalid("selected entity is not a BRep solid"));
    };
    let xf = doc.session.xform(&rec.guid);
    let mut world_brep = (*src_brep).clone();
    world_brep.transform(&xf);
    let plane = Plane::from_point_normal(
        Point::new(o[0], o[1], o[2]),
        Vector::new(n[0] / len, n[1] / len, n[2] / len),
        Some(true),
    );
    let cut = world_brep.cut_by_plane(&plane);
    if cut.face_count() == 0 {
        return Err(Error::invalid("cutting plane removed the entire solid"));
    }
    doc.delete_entities(&[target]);
    let new_id = doc.add_brep(cut, &format!("{}_Cut", rec.name))?;
    doc.selection.select_single(new_id, None);
    Ok(CommandOutput {
        command_id: "solid.cut_plane".to_owned(),
        message: format!("Cut BRep into #{}", new_id.0),
        created: vec![new_id],
        data: json!({ "id": new_id.0 }),
    })
}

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
    let a = req_vec3(args, "start")?;
    let b = req_vec3(args, "end")?;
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
    let a = req_vec3(args, "start")?;
    let m = req_vec3(args, "mid")?;
    let b = req_vec3(args, "end")?;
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
    if arr.len() < 2 || arr.len() > 100_000 {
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
    let curve = Primitives::circle(c[0], c[1], c[2], r);
    let id = doc.add_nurbs_curve(curve, "Circle")?;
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
    let size = pos_f64(args, "size")?;
    let amp = pos_f64(args, "amplitude")?;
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
    let r = pos_f64(args, "radius")?;
    let h = pos_f64(args, "height")?;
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

pub fn cmd_element_box(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let dx = pos_f64(args, "dx")?;
    let dy = pos_f64(args, "dy")?;
    let dz = pos_f64(args, "dz")?;
    let mut elem = Element::from_brep(BRep::create_box(dx, dy, dz), "TimberBeam");
    // Exterior front-face (`-Y`) cross-lap pocket oriented CCW with outward `-Y` normal!
    let y_front = -dy * 0.5 - 0.4;
    let pw = dx * 0.16;
    let pd = dz * 0.45;
    let z_top = dz * 0.5;
    let front_pocket = Polyline::new(vec![
        Point::new(-pw, y_front, z_top - pd),
        Point::new(pw, y_front, z_top - pd),
        Point::new(pw, y_front, z_top),
        Point::new(-pw, y_front, z_top),
        Point::new(-pw, y_front, z_top - pd),
    ]);
    // Matching top-face (`+Z`) lap seat oriented CCW with outward `+Z` normal!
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
    // 4 cylindrical BRep columns resting cleanly on `z = 0..520 mm`.
    for sx in [-450.0, 450.0] {
        for sy in [-320.0, 320.0] {
            let col = doc.add_brep(BRep::create_cylinder(44.0, 520.0), "Column")?;
            place_origin(doc, col, [sx, sy, 0.0]);
            created.push(col);
        }
    }
    // 2 timber `Element` primary beams resting ON TOP of the columns (`z = 520..640 mm`).
    for sy in [-320.0_f64, 320.0_f64] {
        let mut beam = Element::from_brep(BRep::create_box(1_060.0, 96.0, 120.0), "PrimaryBeam");
        let y_out = if sy < 0.0 { -48.4 } else { 48.4 };
        let notch = if sy < 0.0 {
            Polyline::new(vec![
                Point::new(-75.0, y_out, 0.0),
                Point::new(75.0, y_out, 0.0),
                Point::new(75.0, y_out, 60.0),
                Point::new(-75.0, y_out, 60.0),
                Point::new(-75.0, y_out, 0.0),
            ])
        } else {
            Polyline::new(vec![
                Point::new(75.0, y_out, 0.0),
                Point::new(-75.0, y_out, 0.0),
                Point::new(-75.0, y_out, 60.0),
                Point::new(75.0, y_out, 60.0),
                Point::new(75.0, y_out, 0.0),
            ])
        };
        beam.features
            .push(ElementFeature::new("joint", 0, vec![notch], "cross_lap"));
        let id = doc.add_element(beam, "PrimaryBeam");
        place_origin(doc, id, [0.0, sy, 580.0]);
        created.push(id);
    }

    // Perforated BRep base plinth (`BRep::create_block_with_hole`) centered on the floor (`z = 0..46 mm`).
    let plinth = doc.add_brep(
        BRep::create_block_with_hole(340.0, 340.0, 46.0, 95.0),
        "OculusPlinth",
    )?;
    place_origin(doc, plinth, [0.0, 0.0, 23.0]);
    created.push(plinth);

    // Double-curved NURBS barrel vault lofted across 3 vertical `YZ`-plane rational NURBS arches!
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
    let base_circle = Primitives::circle(0.0, 0.0, 1.5, 660.0);
    created.push(doc.add_nurbs_curve(base_circle, "PlanCircle")?);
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

fn place_origin(doc: &mut Document, id: laika_viewer_model::EntityId, xyz: [f64; 3]) {
    if xyz != [0.0, 0.0, 0.0] {
        doc.transform_entities(&[id], &Xform::translation(xyz[0], xyz[1], xyz[2]));
    }
}

pub(crate) fn pos_f64(args: &Value, key: &str) -> Result<f64> {
    let v = args
        .get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| Error::invalid(format!("missing numeric parameter `{key}`")))?;
    ensure_finite(v, key)?;
    if v <= 0.0 || v > 1.0e8 {
        return Err(Error::out_of_bounds(format!(
            "`{key}` ({v}) must be in (0, 1e8] mm"
        )));
    }
    Ok(v)
}

pub(crate) fn req_vec3(args: &Value, key: &str) -> Result<[f64; 3]> {
    let v = args
        .get(key)
        .ok_or_else(|| Error::invalid(format!("missing `[x,y,z]` parameter `{key}`")))?;
    val_to_vec3(v, key)
}

pub(crate) fn opt_vec3(args: &Value, key: &str, default: [f64; 3]) -> Result<[f64; 3]> {
    match args.get(key) {
        Some(v) if !v.is_null() => val_to_vec3(v, key),
        _ => Ok(default),
    }
}

pub(crate) fn val_to_vec3(v: &Value, label: &str) -> Result<[f64; 3]> {
    let arr = v
        .as_array()
        .ok_or_else(|| Error::invalid(format!("`{label}` must be a 3-number array [x,y,z]")))?;
    if arr.len() != 3 {
        return Err(Error::invalid(format!("`{label}` must have 3 components")));
    }
    let x = arr[0]
        .as_f64()
        .ok_or_else(|| Error::invalid(format!("`{label}[0]` must be a number")))?;
    let y = arr[1]
        .as_f64()
        .ok_or_else(|| Error::invalid(format!("`{label}[1]` must be a number")))?;
    let z = arr[2]
        .as_f64()
        .ok_or_else(|| Error::invalid(format!("`{label}[2]` must be a number")))?;
    ensure_bounded_mm([x, y, z], label)
}

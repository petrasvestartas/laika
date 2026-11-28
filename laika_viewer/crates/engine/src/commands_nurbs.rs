//! Rational NURBS curve & surface commands (`curve.*`, `surface.*`) built on
//! `laika_rs::Primitives` (`arc`, `circle`, `create_extrusion`, `wave_surface`, `create_revolve`).

use crate::commands_solids::{opt_vec3, pos_f64, req_vec3, val_to_vec3};
use crate::spec::{CommandOutput, ParamSpec};
use laika_rs::{Arrowhead, Line, Point, Polyline, Primitives, Vector, Xform};
use laika_viewer_doc::Document;
use laika_viewer_model::{Error, Result, ensure_finite};
use serde_json::{Value, json};

pub const P_POINT: &[ParamSpec] = &[ParamSpec::req("p", "vec3", "Point [x,y,z] mm")];

pub const P_LINE: &[ParamSpec] = &[
    ParamSpec::req("start", "vec3", "Start [x,y,z] mm"),
    ParamSpec::req("end", "vec3", "End [x,y,z] mm"),
    ParamSpec::opt("arrow", "bool", "Draw end arrowhead"),
];

pub const P_ARC: &[ParamSpec] = &[
    ParamSpec::req("start", "vec3", "Arc start [x,y,z] mm"),
    ParamSpec::req("mid", "vec3", "Arc interior point [x,y,z] mm"),
    ParamSpec::req("end", "vec3", "Arc end [x,y,z] mm"),
];

pub const P_POLY: &[ParamSpec] = &[ParamSpec::req("points", "points", "Array of [x,y,z] mm")];

pub const P_CIRCLE: &[ParamSpec] = &[
    ParamSpec::opt("center", "vec3", "Center [x,y,z] mm"),
    ParamSpec::req("radius", "f64", "Radius (mm)"),
];

pub const P_EXTRUDE: &[ParamSpec] = &[
    ParamSpec::opt("radius", "f64", "Profile radius (mm)"),
    ParamSpec::req("direction", "vec3", "Extrusion vector [dx,dy,dz] mm"),
];

pub const P_WAVE: &[ParamSpec] = &[
    ParamSpec::opt("origin", "vec3", "Center [x,y,z] mm"),
    ParamSpec::req("size", "f64", "Plan span (mm)"),
    ParamSpec::req("amplitude", "f64", "Wave amplitude (mm)"),
];

pub const P_REVOLVE: &[ParamSpec] = &[
    ParamSpec::opt("origin", "vec3", "Base center [x,y,z] mm"),
    ParamSpec::req("radius", "f64", "Outer profile radius (mm)"),
    ParamSpec::req("height", "f64", "Height along Z (mm)"),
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
    if (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt() <= 1.0e-9 {
        return Err(Error::invalid("extrusion `direction` cannot be zero"));
    }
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

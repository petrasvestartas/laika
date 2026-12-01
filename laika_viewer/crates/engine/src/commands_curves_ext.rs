//! Extended NURBS curve & annotation commands (`curve.nurbs`, `curve.close`,
//! `curve.ellipse`, `curve.parabola`, `curve.arrow`, `edit.arrowhead`).

use crate::commands_edit::target_ids;
use crate::commands_solids::{opt_vec3, pos_f64, req_vec3, val_to_vec3};
use crate::spec::{CommandOutput, ParamSpec};
use laika_rs::{Arrowhead, Geometry, Line, NurbsCurve, Point, Polyline, Primitives};
use laika_viewer_doc::Document;
use laika_viewer_model::{EntityId, Error, Result, ensure_finite};
use serde_json::{Value, json};
use std::rc::Rc;

pub const P_NURBS_CURVE: &[ParamSpec] = &[
    ParamSpec::req("points", "points", "Control points [[x,y,z], ...] mm"),
    ParamSpec::opt("degree", "u64", "Curve degree (1..=11)"),
    ParamSpec::opt("closed", "bool", "Periodic closed NURBS curve"),
];
pub const P_ELLIPSE: &[ParamSpec] = &[
    ParamSpec::opt("center", "vec3", "Center [x,y,z] mm"),
    ParamSpec::req("rx", "f64", "Semi-major X radius (mm)"),
    ParamSpec::req("ry", "f64", "Semi-minor Y radius (mm)"),
];
pub const P_PARABOLA: &[ParamSpec] = &[
    ParamSpec::opt("start", "vec3", "Start point [x,y,z] mm"),
    ParamSpec::opt("span", "f64", "Chord span along +X (mm)"),
    ParamSpec::opt("height", "f64", "Apex rise along +Y (mm)"),
    ParamSpec::opt("apex", "vec3", "Explicit 3D apex [x,y,z] mm"),
    ParamSpec::opt("end", "vec3", "Explicit 3D end [x,y,z] mm"),
];
pub const P_ARROW: &[ParamSpec] = &[
    ParamSpec::req("start", "vec3", "Tail [x,y,z] mm"),
    ParamSpec::req("end", "vec3", "Tip [x,y,z] mm"),
];
pub const P_ARROWHEAD: &[ParamSpec] = &[ParamSpec::req("mode", "string", "none|start|end|both")];

fn created_out(doc: &mut Document, cmd: &str, id: EntityId, label: &str) -> Result<CommandOutput> {
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: cmd.to_owned(),
        message: format!("Created {label} #{}", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

pub fn cmd_curve_nurbs(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let arr = args
        .get("points")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::invalid("missing `points` array"))?;
    if !(2..=4_096).contains(&arr.len()) {
        return Err(Error::invalid("`points` requires between 2 and 4,096 CVs"));
    }
    let mut pts = Vec::with_capacity(arr.len());
    for item in arr {
        let [x, y, z] = val_to_vec3(item, "curve CV")?;
        pts.push(Point::new(x, y, z));
    }
    if pts.iter().all(|p| pts[0].distance(p, None) <= 1.0e-9) {
        return Err(Error::invalid("curve control points cannot all coincide"));
    }
    let req_deg = args
        .get("degree")
        .and_then(Value::as_u64)
        .map(|d| d as usize);
    let ends_meet = pts.len() >= 2 && pts[0].distance(&pts[pts.len() - 1], None) <= 1.0e-9;
    let closed = args
        .get("closed")
        .and_then(Value::as_bool)
        .unwrap_or(pts.len() >= 4 && ends_meet);
    let crv = if closed {
        let slice = if ends_meet {
            &pts[..pts.len() - 1]
        } else {
            &pts
        };
        if slice.len() < 3 {
            return Err(Error::invalid("closed NURBS curve needs >= 3 distinct CVs"));
        }
        let deg = req_deg
            .unwrap_or((slice.len() - 1).min(3))
            .clamp(1, (slice.len() - 1).min(11));
        NurbsCurve::create(true, deg, slice)
    } else {
        let deg = req_deg
            .unwrap_or((pts.len() - 1).min(3))
            .clamp(1, (pts.len() - 1).min(11));
        NurbsCurve::create(false, deg, &pts)
    };
    if !crv.is_valid() {
        return Err(Error::invalid("kernel rejected NURBS curve"));
    }
    let id = doc.add_nurbs_curve(crv, "Curve")?;
    created_out(doc, "curve.nurbs", id, "NURBS Curve")
}

pub fn cmd_curve_close(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let targets = target_ids(doc, args);
    let mut closed_cnt = 0_usize;
    for id in targets {
        if doc.is_entity_locked(id) {
            return Err(Error::invalid("selected curve is locked"));
        }
        let Some(geo) = doc
            .record(id)
            .and_then(|r| doc.session.get_object(&r.guid))
            .cloned()
        else {
            continue;
        };
        match geo {
            Geometry::Polyline(poly) if !poly.is_closed() => {
                let mut pts = poly.get_points();
                if pts.len() < 3 {
                    return Err(Error::invalid("polyline needs >= 3 points to close"));
                }
                pts.push(pts[0].clone());
                let mut next = Polyline::new(pts);
                (next.name, next.width, next.linecolor, next.arrowhead) = (
                    poly.name.clone(),
                    poly.width,
                    poly.linecolor.clone(),
                    poly.arrowhead,
                );
                doc.replace_geometry(id, Geometry::Polyline(Rc::new(next)))?;
                closed_cnt += 1;
            }
            Geometry::NurbsCurve(crv) if !crv.is_closed() => {
                let cvs: Vec<Point> = (0..crv.cv_count()).filter_map(|i| crv.get_cv(i)).collect();
                if cvs.len() < 3 {
                    return Err(Error::invalid("NURBS curve needs >= 3 CVs to close"));
                }
                let mut next = NurbsCurve::create(true, crv.degree().clamp(1, cvs.len() - 1), &cvs);
                (next.name, next.width, next.arrowhead) =
                    (crv.name.clone(), crv.width, crv.arrowhead);
                next.linecolors.clone_from(&crv.linecolors);
                doc.replace_geometry(id, Geometry::NurbsCurve(Rc::new(next)))?;
                closed_cnt += 1;
            }
            _ => {}
        }
    }
    if closed_cnt == 0 {
        return Err(Error::invalid("no open polyline or NURBS curve selected"));
    }
    Ok(CommandOutput {
        command_id: "curve.close".to_owned(),
        message: format!("Closed {closed_cnt} curve(s)"),
        created: Vec::new(),
        data: json!({ "closed": closed_cnt }),
    })
}

pub fn cmd_curve_ellipse(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let c = opt_vec3(args, "center", [0.0, 0.0, 0.0])?;
    let (rx, ry) = (pos_f64(args, "rx")?, pos_f64(args, "ry")?);
    let id = doc.add_nurbs_curve(Primitives::ellipse(c[0], c[1], c[2], rx, ry), "Ellipse")?;
    created_out(doc, "curve.ellipse", id, "NURBS Ellipse")
}

pub fn cmd_curve_parabola(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let s = opt_vec3(args, "start", [0.0, 0.0, 0.0])?;
    let (p0, p1, p2) = if args.get("apex").is_some() && args.get("end").is_some() {
        let (a, e) = (req_vec3(args, "apex")?, req_vec3(args, "end")?);
        (
            Point::new(s[0], s[1], s[2]),
            Point::new(a[0], a[1], a[2]),
            Point::new(e[0], e[1], e[2]),
        )
    } else {
        let span = pos_f64(args, "span")?;
        let h = args
            .get("height")
            .and_then(Value::as_f64)
            .ok_or_else(|| Error::invalid("missing `height`"))?;
        ensure_finite(h, "height")?;
        if h.abs() <= 1.0e-9 || h.abs() > 1.0e8 {
            return Err(Error::invalid("parabola `height` must be non-zero"));
        }
        (
            Point::new(s[0], s[1], s[2]),
            Point::new(s[0] + span * 0.5, s[1] + h, s[2]),
            Point::new(s[0] + span, s[1], s[2]),
        )
    };
    let chord = &p2 - &p0;
    if chord.magnitude() <= 1.0e-9
        || chord.cross(&(&p1 - &p0)).magnitude() <= 1.0e-9 * chord.magnitude()
    {
        return Err(Error::invalid("parabola points cannot be collinear"));
    }
    let id = doc.add_nurbs_curve(Primitives::parabola(&p0, &p1, &p2), "Parabola")?;
    created_out(doc, "curve.parabola", id, "Quadratic NURBS Parabola")
}

pub fn cmd_curve_arrow(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let (a, b) = (req_vec3(args, "start")?, req_vec3(args, "end")?);
    if ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt() <= 1.0e-9 {
        return Err(Error::invalid("arrow `start` and `end` cannot coincide"));
    }
    let mut line = Line::new(a[0], a[1], a[2], b[0], b[1], b[2]);
    line.arrowhead = Arrowhead::END;
    let id = doc.add_line(line, "Arrow");
    created_out(doc, "curve.arrow", id, "Arrow")
}

pub fn cmd_edit_arrowhead(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let raw = args.get("mode").and_then(Value::as_str).unwrap_or("");
    let (label, head) = match raw.to_ascii_lowercase().as_str() {
        "none" => ("None", Arrowhead::NONE),
        "start" => ("Start", Arrowhead::START),
        "end" => ("End", Arrowhead::END),
        "both" => ("Both", Arrowhead::BOTH),
        _ => return Err(Error::invalid("try Arrowhead None, Start, End or Both")),
    };
    let (mut curves, mut changed) = (0_usize, 0_usize);
    for id in target_ids(doc, args) {
        if doc.is_entity_locked(id) {
            return Err(Error::invalid("selected curve is locked"));
        }
        let Some(geo) = doc
            .record(id)
            .and_then(|r| doc.session.get_object(&r.guid))
            .cloned()
        else {
            continue;
        };
        if let Some((next, diff)) = with_head(&geo, head) {
            curves += 1;
            if diff {
                doc.replace_geometry(id, next)?;
                changed += 1;
            }
        }
    }
    if curves == 0 {
        return Err(Error::invalid(
            "Arrowhead needs a selected line, polyline or curve",
        ));
    }
    Ok(CommandOutput {
        command_id: "edit.arrowhead".to_owned(),
        message: format!("Arrowhead {label} on {curves} curve(s), {changed} changed"),
        created: Vec::new(),
        data: json!({ "mode": label, "curves": curves, "changed": changed }),
    })
}

fn with_head(geo: &Geometry, h: Arrowhead) -> Option<(Geometry, bool)> {
    match geo {
        Geometry::Line(l) => {
            let mut c = (**l).clone();
            c.arrowhead = h;
            Some((Geometry::Line(Rc::new(c)), l.arrowhead != h))
        }
        Geometry::Polyline(p) => {
            let mut c = (**p).clone();
            c.arrowhead = h;
            Some((Geometry::Polyline(Rc::new(c)), p.arrowhead != h))
        }
        Geometry::NurbsCurve(nc) => {
            let mut c = (**nc).clone();
            c.arrowhead = h;
            Some((Geometry::NurbsCurve(Rc::new(c)), nc.arrowhead != h))
        }
        _ => None,
    }
}

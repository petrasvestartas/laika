//! Copy, 3-point rigid orientation, and curve domain interval commands
//! (`transform.copy`, `transform.orient3`, `edit.trim`, `edit.extend`).

use crate::commands_edit::target_ids;
use crate::commands_solids::req_vec3;
use crate::spec::{CommandOutput, ParamSpec};
use laika_rs::{Geometry, Line, NurbsCurve, Point, Polyline, Vector, Xform};
use laika_viewer_doc::Document;
use laika_viewer_model::{Error, Result, ensure_finite};
use serde_json::{Value, json};
use std::rc::Rc;

pub const P_COPY: &[ParamSpec] = &[ParamSpec::req("delta", "vec3", "Translation [dx,dy,dz] mm")];
pub const P_ORIENT3: &[ParamSpec] = &[
    ParamSpec::req("s0", "vec3", "Source origin [x,y,z] mm"),
    ParamSpec::req("s1", "vec3", "Source +X point [x,y,z] mm"),
    ParamSpec::req("s2", "vec3", "Source XY-plane point [x,y,z] mm"),
    ParamSpec::req("t0", "vec3", "Target origin [x,y,z] mm"),
    ParamSpec::req("t1", "vec3", "Target +X point [x,y,z] mm"),
    ParamSpec::req("t2", "vec3", "Target XY-plane point [x,y,z] mm"),
];
pub const P_TRIM: &[ParamSpec] = &[
    ParamSpec::req("t0", "f64", "Normalized start in [0, 1)"),
    ParamSpec::req("t1", "f64", "Normalized end in (0, 1]"),
];
pub const P_EXTEND: &[ParamSpec] = &[
    ParamSpec::opt("distance", "f64", "Length added to ends (mm, > 0)"),
    ParamSpec::opt("t0", "f64", "Normalized start (<= 0)"),
    ParamSpec::opt("t1", "f64", "Normalized end (>= 1)"),
];

pub fn cmd_transform_copy(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let d = req_vec3(args, "delta")?;
    let targets = target_ids(doc, args);
    if targets.is_empty() {
        return Err(Error::invalid("nothing selected to copy"));
    }
    let shift = Xform::translation(d[0], d[1], d[2]);
    let mut created = Vec::new();
    for id in targets {
        if doc.is_entity_locked(id) {
            return Err(Error::invalid("selected object is locked"));
        }
        let Some(rec) = doc.record(id).cloned() else {
            continue;
        };
        let Some(geo) = doc.session.get_object(&rec.guid).cloned() else {
            continue;
        };
        let xf = &shift * &doc.world_xform(&rec.guid);
        let new_id = doc.add_geometry(geo, &rec.name, rec.layer)?;
        if let Some(new_guid) = doc.record(new_id).map(|r| r.guid.clone()) {
            doc.session.set_xform(&new_guid, xf);
        }
        created.push(new_id);
    }
    if created.is_empty() {
        return Err(Error::invalid("nothing could be copied"));
    }
    doc.selection.selected.clone_from(&created);
    Ok(CommandOutput {
        command_id: "transform.copy".to_owned(),
        message: format!(
            "Copied {} object(s) by [{}, {}, {}] mm",
            created.len(),
            d[0],
            d[1],
            d[2]
        ),
        data: json!({ "copied": created.len() }),
        created,
    })
}

pub fn cmd_transform_orient3(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let src = [
        req_vec3(args, "s0")?,
        req_vec3(args, "s1")?,
        req_vec3(args, "s2")?,
    ]
    .map(|v| Point::new(v[0], v[1], v[2]));
    let dst = [
        req_vec3(args, "t0")?,
        req_vec3(args, "t1")?,
        req_vec3(args, "t2")?,
    ]
    .map(|v| Point::new(v[0], v[1], v[2]));
    let sa = frame_axes(&src[0], &src[1], &src[2])
        .ok_or_else(|| Error::invalid("source 3 points are collinear"))?;
    let ta = frame_axes(&dst[0], &dst[1], &dst[2])
        .ok_or_else(|| Error::invalid("target 3 points are collinear"))?;
    let xf = &Xform::frame_to_world(&dst[0], &ta[0], &ta[1], &ta[2])
        * &Xform::world_to_frame(&src[0], &sa[0], &sa[1], &sa[2]);
    let targets = target_ids(doc, args);
    if targets.is_empty() {
        return Err(Error::invalid("nothing selected to orient"));
    }
    let count = doc.transform_entities(&targets, &xf);
    if count == 0 {
        return Err(Error::invalid("selected object(s) are locked"));
    }
    Ok(CommandOutput {
        command_id: "transform.orient3".to_owned(),
        message: format!("Oriented {count} object(s) across 3-point frames"),
        created: Vec::new(),
        data: json!({ "oriented": count }),
    })
}

pub fn cmd_edit_trim(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let t0 = args
        .get("t0")
        .and_then(Value::as_f64)
        .ok_or_else(|| Error::invalid("missing `t0`"))?;
    let t1 = args
        .get("t1")
        .and_then(Value::as_f64)
        .ok_or_else(|| Error::invalid("missing `t1`"))?;
    ensure_finite(t0, "t0")?;
    ensure_finite(t1, "t1")?;
    if t0 < 0.0 || t1 > 1.0 || t1 - t0 <= 1.0e-9 {
        return Err(Error::invalid("trim requires 0 <= t0 < t1 <= 1"));
    }
    let cnt = apply_curve_interval(doc, args, t0, t1, true)?;
    Ok(CommandOutput {
        command_id: "edit.trim".to_owned(),
        message: format!("Trimmed {cnt} curve(s) to [{t0}, {t1}]"),
        created: Vec::new(),
        data: json!({ "trimmed": cnt, "t0": t0, "t1": t1 }),
    })
}

pub fn cmd_edit_extend(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let cnt = if let (Some(t0), Some(t1)) = (
        args.get("t0").and_then(Value::as_f64),
        args.get("t1").and_then(Value::as_f64),
    ) {
        ensure_finite(t0, "t0")?;
        ensure_finite(t1, "t1")?;
        if t0 > 0.0 || t1 < 1.0 || (t0 == 0.0 && t1 == 1.0) || t0.abs() > 1.0e6 || t1.abs() > 1.0e6
        {
            return Err(Error::invalid(
                "extend interval requires t0 <= 0 and t1 >= 1",
            ));
        }
        apply_curve_interval(doc, args, t0, t1, false)?
    } else {
        let dist = args
            .get("distance")
            .and_then(Value::as_f64)
            .ok_or_else(|| Error::invalid("missing `distance` or `t0`/`t1`"))?;
        ensure_finite(dist, "distance")?;
        if dist <= 0.0 || dist > 1.0e8 {
            return Err(Error::out_of_bounds(
                "extend `distance` must be in (0, 1e8] mm",
            ));
        }
        extend_by_distance(doc, args, dist)?
    };
    Ok(CommandOutput {
        command_id: "edit.extend".to_owned(),
        message: format!("Extended {cnt} curve(s)"),
        created: Vec::new(),
        data: json!({ "extended": cnt }),
    })
}

pub(crate) fn frame_axes(a: &Point, b: &Point, c: &Point) -> Option<[Vector; 3]> {
    let (x, y) = (b - a, c - a);
    let z = x.cross(&y);
    if z.magnitude() <= 1.0e-9 * x.magnitude() * y.magnitude() || x.magnitude() <= 1.0e-9 {
        return None;
    }
    let (ux, uz) = (x.normalized(), z.normalized());
    Some([ux.clone(), uz.cross(&ux), uz])
}

fn apply_curve_interval(
    doc: &mut Document,
    args: &Value,
    t0: f64,
    t1: f64,
    trim: bool,
) -> Result<usize> {
    let mut cnt = 0_usize;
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
        let next = match geo {
            Geometry::Line(l) => {
                let mut c = Line::from_points(&l.point_at(t0), &l.point_at(t1));
                (c.name, c.width, c.dash, c.linecolor, c.arrowhead) = (
                    l.name.clone(),
                    l.width,
                    l.dash.clone(),
                    l.linecolor.clone(),
                    l.arrowhead,
                );
                Geometry::Line(Rc::new(c))
            }
            Geometry::NurbsCurve(nc) => {
                let mut c = (*nc).clone();
                let (lo, hi) = c.domain();
                let (a, b) = (lo + t0 * (hi - lo), lo + t1 * (hi - lo));
                if !(if trim { c.trim(a, b) } else { c.extend(a, b) }) {
                    return Err(Error::invalid("kernel rejected curve interval"));
                }
                Geometry::NurbsCurve(Rc::new(c))
            }
            Geometry::Polyline(p) if trim => {
                let mut c = NurbsCurve::create(false, 1, &p.get_points());
                let (lo, hi) = c.domain();
                if !c.trim(lo + t0 * (hi - lo), lo + t1 * (hi - lo)) {
                    return Err(Error::invalid("kernel rejected polyline trim"));
                }
                let cvs: Vec<Point> = (0..c.cv_count()).filter_map(|i| c.get_cv(i)).collect();
                Geometry::Polyline(Rc::new(Polyline::new(cvs)))
            }
            _ => continue,
        };
        doc.replace_geometry(id, next)?;
        cnt += 1;
    }
    (cnt > 0)
        .then_some(cnt)
        .ok_or_else(|| Error::invalid("select a line or curve first"))
}

fn extend_by_distance(doc: &mut Document, args: &Value, dist: f64) -> Result<usize> {
    let mut cnt = 0_usize;
    for id in target_ids(doc, args) {
        if doc.is_entity_locked(id) {
            return Err(Error::invalid("selected curve is locked"));
        }
        let Some(rec) = doc.record(id).cloned() else {
            continue;
        };
        let Some(geo) = doc.session.get_object(&rec.guid).cloned() else {
            continue;
        };
        let xf = doc.world_xform(&rec.guid);
        let len = match &geo {
            Geometry::Line(l) => l.transformed(&xf).length(),
            Geometry::NurbsCurve(c) => c.transformed(&xf).length(None),
            _ => 0.0,
        };
        if len > 1.0e-9 {
            let dt = dist / len;
            cnt += apply_curve_interval(doc, &json!({ "ids": [id.0] }), -dt, 1.0 + dt, false)?;
        }
    }
    (cnt > 0)
        .then_some(cnt)
        .ok_or_else(|| Error::invalid("select a line or NURBS curve to extend"))
}

//! `edit.split` command: splits curves, surfaces, and `BRep` solids by cutter curves
//! (`laika_rs::split`), analytical planes (`cut_by_plane`), or normalized curve parameter `t`.

use crate::commands_edit::target_ids;
use crate::commands_solids::req_vec3;
use crate::spec::{CommandOutput, ParamSpec};
use laika_rs::{Geometry, Line, NurbsCurve, Plane, Point, Polyline, Vector, Xform, split};
use laika_viewer_doc::Document;
use laika_viewer_model::{EntityId, Error, LayerId, Result, ensure_finite};
use serde_json::{Value, json};
use std::rc::Rc;

pub const P_SPLIT: &[ParamSpec] = &[
    ParamSpec::opt("t", "f64", "Normalized split parameter in (0, 1)"),
    ParamSpec::opt("origin", "vec3", "Cutting plane origin [x,y,z] mm"),
    ParamSpec::opt("normal", "vec3", "Cutting plane normal [nx,ny,nz]"),
];

pub fn cmd_edit_split(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let targets = target_ids(doc, args);
    if targets.is_empty() {
        return Err(Error::invalid("select an object to split"));
    }
    if targets.iter().any(|&id| doc.is_entity_locked(id)) {
        return Err(Error::invalid("selected object is locked"));
    }
    if args.get("origin").is_some() && args.get("normal").is_some() {
        return split_by_plane(doc, targets[0], args);
    }
    if targets.len() >= 2 && args.get("t").is_none() {
        return split_by_cutters(doc, targets[0], &targets[1..]);
    }
    let t = args.get("t").and_then(Value::as_f64).unwrap_or(0.5);
    ensure_finite(t, "t")?;
    if !(t > 1.0e-6 && t < 1.0 - 1.0e-6) {
        return Err(Error::invalid(
            "split parameter `t` must be strictly inside (0, 1)",
        ));
    }
    split_curve_at_t(doc, targets[0], t)
}

fn split_by_plane(doc: &mut Document, target: EntityId, args: &Value) -> Result<CommandOutput> {
    let (o, n) = (req_vec3(args, "origin")?, req_vec3(args, "normal")?);
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len <= 1.0e-9 {
        return Err(Error::invalid("cutting plane normal cannot be zero"));
    }
    let rec = doc
        .record(target)
        .cloned()
        .ok_or_else(|| Error::not_found("target missing"))?;
    let Some(Geometry::BRep(src)) = doc.session.get_object(&rec.guid).cloned() else {
        return Err(Error::invalid("plane split requires a selected BRep solid"));
    };
    let mut wb = (*src).clone();
    wb.transform(&doc.world_xform(&rec.guid));
    let pt = Point::new(o[0], o[1], o[2]);
    let u = Vector::new(n[0] / len, n[1] / len, n[2] / len);
    let p_pos = Plane::from_point_normal(pt.clone(), u.clone(), Some(true));
    let p_neg = Plane::from_point_normal(pt, Vector::new(-u[0], -u[1], -u[2]), Some(true));
    let (a, b) = (wb.cut_by_plane(&p_pos), wb.cut_by_plane(&p_neg));
    if a.face_count() == 0 || b.face_count() == 0 {
        return Err(Error::invalid("cutting plane missed the BRep solid"));
    }
    doc.delete_entities(&[target]);
    let id_a = doc.add_geometry(
        Geometry::BRep(Rc::new(a)),
        &format!("{}_A", rec.name),
        rec.layer,
    )?;
    let id_b = doc.add_geometry(
        Geometry::BRep(Rc::new(b)),
        &format!("{}_B", rec.name),
        rec.layer,
    )?;
    doc.selection.selected = vec![id_a, id_b];
    Ok(CommandOutput {
        command_id: "edit.split".to_owned(),
        message: format!("Split BRep into #{} and #{}", id_a.0, id_b.0),
        created: vec![id_a, id_b],
        data: json!({ "parts": 2 }),
    })
}

fn split_by_cutters(
    doc: &mut Document,
    target: EntityId,
    cutters: &[EntityId],
) -> Result<CommandOutput> {
    let rec = doc
        .record(target)
        .cloned()
        .ok_or_else(|| Error::not_found("target missing"))?;
    let place = doc.world_xform(&rec.guid);
    let inv = place
        .inverse()
        .ok_or_else(|| Error::invalid("singular target xform"))?;
    let mut tools: Vec<NurbsCurve> = Vec::with_capacity(cutters.len());
    for &cid in cutters {
        let mut crv = doc
            .world_nurbs_curve(cid)
            .ok_or_else(|| Error::invalid("cutters must be lines, polylines, or NURBS curves"))?;
        crv.transform(&inv);
        tools.push(crv);
    }
    let src = doc
        .session
        .get_object(&rec.guid)
        .cloned()
        .ok_or_else(|| Error::not_found("missing geo"))?;
    let pieces: Vec<Geometry> = match &src {
        Geometry::Line(l) => {
            let parts = split::split_line_by_curves(l, &tools, 1.0e-6).map_err(Error::invalid)?;
            let wrap = |part| Geometry::Line(Rc::new(part));
            parts.into_iter().map(wrap).collect()
        }
        Geometry::Polyline(p) => {
            let parts =
                split::split_polyline_by_curves(p, &tools, 1.0e-6).map_err(Error::invalid)?;
            let wrap = |part| Geometry::Polyline(Rc::new(part));
            parts.into_iter().map(wrap).collect()
        }
        Geometry::NurbsCurve(c) => {
            let parts = split::split_curve_by_curves(c, &tools, 1.0e-6).map_err(Error::invalid)?;
            let wrap = |part| Geometry::NurbsCurve(Rc::new(part));
            parts.into_iter().map(wrap).collect()
        }
        Geometry::NurbsSurface(s) => {
            let b = split::split_surface_by_curves(s, &tools, 1.0e-6).map_err(Error::invalid)?;
            vec![Geometry::BRep(Rc::new(b))]
        }
        Geometry::BRep(b) => {
            let fi = (doc.selection.active_sub_id.unwrap_or(0) as usize)
                .min(b.face_count().saturating_sub(1));
            let next =
                split::split_brep_face_by_curves(b, fi, &tools, 1.0e-6).map_err(Error::invalid)?;
            vec![Geometry::BRep(Rc::new(next))]
        }
        _ => {
            return Err(Error::invalid(
                "Split target must be curve, surface, or BRep",
            ));
        }
    };
    replace_with_parts(doc, target, &rec.name, rec.layer, &place, pieces)
}

fn split_curve_at_t(doc: &mut Document, target: EntityId, t: f64) -> Result<CommandOutput> {
    let rec = doc
        .record(target)
        .cloned()
        .ok_or_else(|| Error::not_found("target missing"))?;
    let place = doc.world_xform(&rec.guid);
    let src = doc
        .session
        .get_object(&rec.guid)
        .cloned()
        .ok_or_else(|| Error::not_found("missing geo"))?;
    let pieces = match src {
        Geometry::Line(l) => {
            let m = l.point_at(t);
            vec![
                Geometry::Line(Rc::new(Line::from_points(&l.start(), &m))),
                Geometry::Line(Rc::new(Line::from_points(&m, &l.end()))),
            ]
        }
        Geometry::NurbsCurve(nc) => {
            let (mut a, mut b) = ((*nc).clone(), (*nc).clone());
            let (lo, hi) = nc.domain();
            let mid = lo + t * (hi - lo);
            if !a.trim(lo, mid) || !b.trim(mid, hi) {
                return Err(Error::invalid("kernel rejected curve split"));
            }
            vec![
                Geometry::NurbsCurve(Rc::new(a)),
                Geometry::NurbsCurve(Rc::new(b)),
            ]
        }
        Geometry::Polyline(p) => {
            let pts = p.get_points();
            let (mut a, mut b) = (
                NurbsCurve::create(false, 1, &pts),
                NurbsCurve::create(false, 1, &pts),
            );
            let (lo, hi) = a.domain();
            let mid = lo + t * (hi - lo);
            if !a.trim(lo, mid) || !b.trim(mid, hi) {
                return Err(Error::invalid("kernel rejected polyline split"));
            }
            let cvs = |c: &NurbsCurve| (0..c.cv_count()).filter_map(|i| c.get_cv(i)).collect();
            vec![
                Geometry::Polyline(Rc::new(Polyline::new(cvs(&a)))),
                Geometry::Polyline(Rc::new(Polyline::new(cvs(&b)))),
            ]
        }
        _ => {
            return Err(Error::invalid(
                "parameter split requires a line, polyline, or curve",
            ));
        }
    };
    replace_with_parts(doc, target, &rec.name, rec.layer, &place, pieces)
}

fn replace_with_parts(
    doc: &mut Document,
    target: EntityId,
    name: &str,
    layer: LayerId,
    place: &Xform,
    pieces: Vec<Geometry>,
) -> Result<CommandOutput> {
    doc.delete_entities(&[target]);
    let mut created = Vec::with_capacity(pieces.len());
    for (i, p) in pieces.into_iter().enumerate() {
        let id = doc.add_geometry(p, &format!("{name}_part{}", i + 1), layer)?;
        if let Some(ng) = doc.record(id).map(|r| r.guid.clone()) {
            doc.session.set_xform(&ng, place.clone());
        }
        created.push(id);
    }
    doc.selection.selected.clone_from(&created);
    Ok(CommandOutput {
        command_id: "edit.split".to_owned(),
        message: format!("Split into {} piece(s)", created.len()),
        data: json!({ "parts": created.len() }),
        created,
    })
}

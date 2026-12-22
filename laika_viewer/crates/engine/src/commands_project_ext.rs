//! Planar projection (`edit.project`), `Session` tree grouping (`group.add`), and
//! relational graph edge creation (`graph.add_edge`) engine commands.

use crate::commands_edit::target_ids;
use crate::commands_edit_ext::frame_axes;
use crate::commands_solids::req_vec3;
use crate::spec::{CommandOutput, ParamSpec};
use laika_rs::{Geometry, NurbsCurve, Plane, Point, TreeNode, Vector, Xform};
use laika_viewer_doc::Document;
use laika_viewer_model::{Error, Result};
use serde_json::{Value, json};
use std::rc::Rc;

pub const P_PROJECT: &[ParamSpec] = &[
    ParamSpec::opt("plane", "string", "xy | yz | zx | cplane | 3point"),
    ParamSpec::opt("p0", "vec3", "3-point plane origin [x,y,z] mm"),
    ParamSpec::opt("p1", "vec3", "3-point plane +X [x,y,z] mm"),
    ParamSpec::opt("p2", "vec3", "3-point plane XY [x,y,z] mm"),
];
pub const P_GROUP_ADD: &[ParamSpec] = &[ParamSpec::opt(
    "name",
    "rest",
    "Group name (default Group N)",
)];
pub const P_ADD_EDGE: &[ParamSpec] =
    &[ParamSpec::opt("attribute", "string", "Optional edge label")];

pub fn cmd_edit_project(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let mode = args
        .get("plane")
        .and_then(Value::as_str)
        .unwrap_or("cplane")
        .to_ascii_lowercase();
    let pln = if mode == "3point" || mode == "3points" || args.get("p2").is_some() {
        let pts = [
            req_vec3(args, "p0")?,
            req_vec3(args, "p1")?,
            req_vec3(args, "p2")?,
        ]
        .map(|v| Point::new(v[0], v[1], v[2]));
        frame_axes(&pts[0], &pts[1], &pts[2])
            .ok_or_else(|| Error::invalid("projection plane 3 points are collinear"))?;
        Plane::from_points(pts.to_vec())
    } else {
        match mode.as_str() {
            "xy" => Plane::xy_plane(),
            "yz" => Plane::yz_plane(),
            "zx" | "xz" => Plane::xz_plane(),
            "cplane" => Plane::from_point_normal(
                Point::new(
                    doc.cplane.origin_mm[0],
                    doc.cplane.origin_mm[1],
                    doc.cplane.origin_mm[2],
                ),
                Vector::new(
                    doc.cplane.z_axis[0],
                    doc.cplane.z_axis[1],
                    doc.cplane.z_axis[2],
                ),
                None,
            ),
            other => {
                return Err(Error::invalid(format!(
                    "unknown projection plane `{other}`"
                )));
            }
        }
    };
    let mut cnt = 0_usize;
    for id in target_ids(doc, args) {
        if doc.is_entity_locked(id) {
            return Err(Error::invalid("selected object is locked"));
        }
        let Some(rec) = doc.record(id).cloned() else {
            continue;
        };
        let Some(geo) = doc.session.get_object(&rec.guid).cloned() else {
            continue;
        };
        let place = doc.world_xform(&rec.guid);
        let Some(inv) = place.inverse() else {
            continue;
        };
        let loc = &(&inv * &Xform::project_to_plane(&pln)) * &place;
        if let Some(proj) = project_geo(&geo, &loc) {
            doc.replace_geometry(id, proj)?;
            cnt += 1;
        }
    }
    if cnt == 0 {
        return Err(Error::invalid("nothing projectable in selection"));
    }
    Ok(CommandOutput {
        command_id: "edit.project".to_owned(),
        message: format!("Projected {cnt} object(s) onto `{mode}` plane"),
        created: Vec::new(),
        data: json!({ "projected": cnt, "plane": mode }),
    })
}

/// First unused name of `Group 1`, `Group 2`, ...
fn unused_group_name(doc: &Document) -> String {
    for number in 1..=4_096 {
        let name = format!("Group {number}");
        if doc.session.tree.get_node_by_name(&name).is_none() {
            return name;
        }
    }
    "Group".to_owned()
}

pub fn cmd_group_add(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let raw = args
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if raw.contains('/') {
        return Err(Error::invalid("group name cannot contain `/`"));
    }
    let targets = target_ids(doc, args);
    if targets.is_empty() {
        return Err(Error::invalid("select objects before running `group.add`"));
    }
    let name = if raw.is_empty() {
        unused_group_name(doc)
    } else if doc.session.tree.get_node_by_name(raw).is_some() {
        return Err(Error::invalid(format!("group `{raw}` already exists")));
    } else {
        raw.to_owned()
    };
    let grp = doc.session.add_group(&name);
    let mut added = 0_usize;
    for id in targets {
        if doc.is_entity_locked(id) {
            return Err(Error::invalid("selected object is locked"));
        }
        if let Some(rec) = doc.record(id).cloned() {
            let node = doc
                .session
                .tree
                .get_node_by_name(&rec.guid)
                .unwrap_or_else(|| TreeNode::new(&rec.guid));
            doc.session.add(&node, Some(&grp));
            added += 1;
        }
    }
    doc.bump_revision();
    Ok(CommandOutput {
        command_id: "group.add".to_owned(),
        message: format!("Grouped {added} object(s) under `{name}`"),
        created: Vec::new(),
        data: json!({ "group": name, "count": added }),
    })
}

pub fn cmd_graph_add_edge(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let targets = target_ids(doc, args);
    if targets.len() != 2 || targets[0] == targets[1] {
        return Err(Error::invalid(
            "`graph.add_edge` requires 2 distinct selected objects",
        ));
    }
    if targets.iter().any(|&id| doc.is_entity_locked(id)) {
        return Err(Error::invalid("selected object is locked"));
    }
    let (Some(a), Some(b)) = (
        doc.record(targets[0]).cloned(),
        doc.record(targets[1]).cloned(),
    ) else {
        return Err(Error::not_found("selected entity not found"));
    };
    if doc.session.graph.has_edge((&a.guid, &b.guid)) {
        return Err(Error::invalid(format!(
            "`{}` and `{}` are already connected",
            a.name, b.name
        )));
    }
    let attr = args.get("attribute").and_then(Value::as_str).unwrap_or("");
    doc.session.add_edge(&a.guid, &b.guid, attr);
    doc.bump_revision();
    Ok(CommandOutput {
        command_id: "graph.add_edge".to_owned(),
        message: format!("Connected `{}` and `{}`", a.name, b.name),
        created: Vec::new(),
        data: json!({ "u": a.guid, "v": b.guid, "edges": doc.session.graph.number_of_edges() }),
    })
}

/// Largest distance from the first point to any other point.
fn span(points: &[Point]) -> f64 {
    let Some(first) = points.first() else {
        return 0.0;
    };
    let mut largest = 0.0_f64;
    for point in points {
        largest = largest.max(first.distance(point, None));
    }
    largest
}

fn control_points(curve: &NurbsCurve) -> Vec<Point> {
    let indices = 0..curve.cv_count();
    indices.filter_map(|i| curve.get_cv(i)).collect()
}

/// Project one geometry; `None` when it is not projectable or collapses to a point.
fn project_geo(geo: &Geometry, loc: &Xform) -> Option<Geometry> {
    match geo {
        Geometry::Point(p) => Some(Geometry::Point(Rc::new(p.transformed(loc)))),
        Geometry::Line(l) => {
            let out = l.transformed(loc);
            let old_span = span(&[l.start(), l.end()]);
            let has_length = span(&[out.start(), out.end()]) > 1.0e-9 * old_span;
            if !has_length {
                return None;
            }
            Some(Geometry::Line(Rc::new(out)))
        }
        Geometry::Polyline(p) => {
            let out = p.transformed(loc);
            let old_span = span(&p.get_points());
            let has_length = span(&out.get_points()) > 1.0e-9 * old_span;
            if !has_length {
                return None;
            }
            Some(Geometry::Polyline(Rc::new(out)))
        }
        Geometry::NurbsCurve(c) => {
            let out = c.transformed(loc);
            let old_span = span(&control_points(c));
            let has_length = span(&control_points(&out)) > 1.0e-9 * old_span;
            if !has_length {
                return None;
            }
            Some(Geometry::NurbsCurve(Rc::new(out)))
        }
        Geometry::Mesh(m) => {
            let mut out = m.transformed(loc);
            for v in out.vertex.values_mut() {
                for k in ["nx", "ny", "nz"] {
                    v.attributes.remove(k);
                }
            }
            Some(Geometry::Mesh(Rc::new(out)))
        }
        _ => None,
    }
}

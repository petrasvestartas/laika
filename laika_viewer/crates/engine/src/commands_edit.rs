//! Rigid/scale `transform.*` and `select.*` (including `select.lasso` & `Controls`) commands.

use crate::commands_solids::{opt_vec3, req_vec3};
use crate::spec::{CommandOutput, ParamSpec, req_f64};
use laika_rs::{Point, Vector, Xform};
use laika_viewer_doc::{Document, EntityRecord, RowChange, SelectionMode};
use laika_viewer_geometry::Gizmo;
use laika_viewer_model::{EntityId, Error, Result, ensure_finite};
use serde_json::{Value, json};
use std::collections::HashSet;

pub const P_MOVE: &[ParamSpec] = &[ParamSpec::req("delta", "vec3", "Translation [dx,dy,dz] mm")];
pub const P_ROTATE: &[ParamSpec] = &[
    ParamSpec::opt("axis", "vec3", "Rotation axis [x,y,z]"),
    ParamSpec::req("angle_deg", "f64", "Angle in degrees"),
];
pub const P_SCALE: &[ParamSpec] = &[ParamSpec::req("factor", "f64", "Uniform scale factor")];
pub const P_BY_ID: &[ParamSpec] = &[ParamSpec::req("id", "u64", "1-based EntityId")];
const S_MODES: &str = "object|edge|face|controls";
pub const P_SELECT_MODE: &[ParamSpec] = &[ParamSpec::req("mode", "string", S_MODES)];

fn ok_edit(id: &str, message: impl Into<String>, data: Value) -> Result<CommandOutput> {
    Ok(CommandOutput::ok(id, message, data))
}

fn selection_pivot(doc: &Document) -> Point {
    let b = doc.selection_or_scene_bounds();
    if b.is_valid() {
        b.center()
    } else {
        Point::new(0.0, 0.0, 0.0)
    }
}

pub fn cmd_transform_move(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let d = req_vec3(args, "delta")?;
    let targets = target_ids(doc, args);
    let copies = doc.selection.copies.clone();
    if targets.is_empty() && copies.is_empty() {
        return Err(Error::invalid("nothing selected to move"));
    }
    let xf = Xform::translation(d[0], d[1], d[2]);
    let count = doc.transform_entities(&targets, &xf) + doc.transform_copies(&copies, &xf);
    let msg = format!("Moved {count} object(s) by {d:?} mm");
    ok_edit("transform.move", msg, json!({ "moved": count }))
}

pub fn cmd_transform_rotate(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let axis = opt_vec3(args, "axis", [0.0, 0.0, 1.0])?;
    let axis_len = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    if axis_len <= 1.0e-9 {
        return Err(Error::invalid("rotation `axis` cannot be zero"));
    }
    let deg = req_f64(args, "angle_deg", "missing `angle_deg`")?;
    ensure_finite(deg, "angle_deg")?;
    let targets = target_ids(doc, args);
    let copies = doc.selection.copies.clone();
    if targets.is_empty() && copies.is_empty() {
        return Err(Error::invalid("nothing selected to rotate"));
    }
    let unit = Vector::new(axis[0] / axis_len, axis[1] / axis_len, axis[2] / axis_len);
    let rot = Xform::rotation(&unit, deg.to_radians(), false);
    let xf = Gizmo::centred_about(&rot, &selection_pivot(doc));
    let count = doc.transform_entities(&targets, &xf) + doc.transform_copies(&copies, &xf);
    ok_edit(
        "transform.rotate",
        format!("Rotated {count} object(s) by {deg} deg"),
        json!({ "rotated": count }),
    )
}

pub fn cmd_transform_scale(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let s = req_f64(args, "factor", "missing `factor`")?;
    ensure_finite(s, "factor")?;
    if !(1.0e-4..=1.0e4).contains(&s) {
        return Err(Error::out_of_bounds(
            "scale `factor` must be in [1e-4, 1e4]",
        ));
    }
    let targets = target_ids(doc, args);
    let copies = doc.selection.copies.clone();
    if targets.is_empty() && copies.is_empty() {
        return Err(Error::invalid("nothing selected to scale"));
    }
    let xf = Gizmo::centred_about(&Xform::scale_xyz(s, s, s), &selection_pivot(doc));
    let count = doc.transform_entities(&targets, &xf) + doc.transform_copies(&copies, &xf);
    ok_edit(
        "transform.scale",
        format!("Scaled {count} object(s) by {s}x"),
        json!({ "scaled": count }),
    )
}

pub fn cmd_transform_delete(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let count = doc.delete_entities(&target_ids(doc, args));
    ok_edit(
        "transform.delete",
        format!("Deleted {count} object(s)"),
        json!({ "deleted": count }),
    )
}

/// Whether selection commands may pick `rec`: visible, on a visible layer and not locked.
pub(crate) fn is_selectable(doc: &Document, rec: &EntityRecord) -> bool {
    rec.visible && doc.is_layer_visible(rec.layer) && !doc.is_entity_locked(rec.id)
}

pub fn cmd_select_all(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    let mut found = Vec::new();
    for rec in &doc.records {
        if is_selectable(doc, rec) {
            found.push(rec.id);
        }
    }
    doc.selection.selected = found;
    doc.selection.sub_target = None;
    let n = doc.selection.selected.len();
    doc.touch_flags();
    ok_edit(
        "select.all",
        format!("Selected {n} object(s)"),
        json!({ "count": n }),
    )
}

pub fn cmd_select_hide(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let targets: HashSet<EntityId> = target_ids(doc, args).into_iter().collect();
    let mut rows = Vec::new();
    for (row, rec) in doc.records.iter_mut().enumerate() {
        if targets.contains(&rec.id) && rec.visible {
            rec.visible = false;
            rows.push(row);
        }
    }
    let hidden = rows.len();
    doc.selection.selected.retain(|id| !targets.contains(id));
    if hidden > 0 {
        doc.sync_clipping_planes();
        doc.touch_rows(RowChange::Visibility, rows);
    }
    ok_edit(
        "select.hide",
        format!("Hid {hidden} object(s)"),
        json!({ "hidden": hidden }),
    )
}

pub fn cmd_select_show(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    let mut rows = Vec::new();
    for (row, rec) in doc.records.iter_mut().enumerate() {
        if !rec.visible {
            rec.visible = true;
            rows.push(row);
        }
    }
    let shown = rows.len();
    if shown > 0 {
        doc.sync_clipping_planes();
        doc.touch_rows(RowChange::Visibility, rows);
    }
    ok_edit(
        "select.show",
        format!("Shown {shown} hidden object(s)"),
        json!({ "shown": shown }),
    )
}

pub fn cmd_select_by_id(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let Some(raw) = args.get("id").and_then(Value::as_u64) else {
        return Err(Error::invalid("missing `id`"));
    };
    let id = EntityId(raw);
    if doc.record(id).is_none() {
        return Err(Error::not_found(format!("EntityId({raw}) not found")));
    }
    if args.get("add").and_then(Value::as_bool).unwrap_or(false) {
        doc.selection.toggle(id);
    } else {
        doc.selection.select_single(id, None);
    }
    doc.touch_flags();
    ok_edit(
        "select.by_id",
        format!("Selected #{}", id.0),
        json!({ "id": id.0 }),
    )
}

pub fn cmd_select_clear(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    doc.selection.clear();
    doc.selection.lasso_armed = false;
    doc.touch_flags();
    ok_edit("select.clear", "Selection cleared", json!({}))
}

pub fn cmd_select_mode(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let s = args.get("mode").and_then(Value::as_str).unwrap_or("object");
    doc.selection.mode = match s.to_ascii_lowercase().as_str() {
        "object" => SelectionMode::Object,
        "edge" => SelectionMode::Edge,
        "face" => SelectionMode::Face,
        "controls" | "points" => SelectionMode::Controls,
        other => return Err(Error::invalid(format!("unknown selection mode `{other}`"))),
    };
    if doc.selection.mode == SelectionMode::Object {
        doc.selection.sub_target = None;
    }
    doc.touch_flags();
    let lbl = format!("{:?}", doc.selection.mode);
    ok_edit(
        "select.mode",
        format!("Selection mode: {lbl}"),
        json!({ "mode": lbl.to_ascii_lowercase() }),
    )
}

pub fn cmd_select_lasso(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    doc.selection.lasso_armed = true;
    ok_edit(
        "select.lasso",
        "Select Lasso — drag a loop around objects",
        json!({ "lasso_armed": true }),
    )
}

pub(crate) fn target_ids(doc: &Document, args: &Value) -> Vec<EntityId> {
    let Some(values) = args.get("ids").and_then(Value::as_array) else {
        return doc.selection.selected.clone();
    };
    let mut ids = Vec::new();
    for value in values {
        if let Some(raw) = value.as_u64() {
            ids.push(EntityId(raw));
        }
    }
    ids
}

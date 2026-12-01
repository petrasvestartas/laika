//! Rigid/scale `transform.*`, `select.*` (including `select.lasso` & `Controls`), and `layer.*` commands.

use crate::commands_solids::{opt_vec3, req_vec3};
use crate::spec::{CommandOutput, ParamSpec};
use laika_rs::{Point, Vector, Xform};
use laika_viewer_doc::{Document, SelectionMode};
use laika_viewer_geometry::Gizmo;
use laika_viewer_model::{EntityId, Error, LayerId, Result, Rgba8, ensure_finite};
use serde_json::{Value, json};

pub const P_MOVE: &[ParamSpec] = &[ParamSpec::req("delta", "vec3", "Translation [dx,dy,dz] mm")];
pub const P_ROTATE: &[ParamSpec] = &[
    ParamSpec::opt("axis", "vec3", "Rotation axis [x,y,z]"),
    ParamSpec::req("angle_deg", "f64", "Angle in degrees"),
];
pub const P_SCALE: &[ParamSpec] = &[ParamSpec::req("factor", "f64", "Uniform scale factor")];
pub const P_BY_ID: &[ParamSpec] = &[ParamSpec::req("id", "u64", "1-based EntityId")];
const S_MODES: &str = "object|edge|face|controls";
pub const P_SELECT_MODE: &[ParamSpec] = &[ParamSpec::req("mode", "string", S_MODES)];
pub const P_LAYER_CREATE: &[ParamSpec] = &[ParamSpec::req("name", "string", "New layer name")];
pub const P_LAYER_VIS: &[ParamSpec] = &[
    ParamSpec::req("layer_id", "u64", "LayerId integer"),
    ParamSpec::req("visible", "bool", "Layer visibility"),
];

fn ok_edit(id: &str, message: String, data: Value) -> Result<CommandOutput> {
    Ok(CommandOutput {
        command_id: id.to_owned(),
        message,
        created: Vec::new(),
        data,
    })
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
    if targets.is_empty() {
        return Err(Error::invalid("nothing selected to move"));
    }
    let count = doc.transform_entities(&targets, &Xform::translation(d[0], d[1], d[2]));
    let msg = format!("Moved {count} object(s) by {d:?} mm");
    ok_edit("transform.move", msg, json!({ "moved": count }))
}

pub fn cmd_transform_rotate(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let axis = opt_vec3(args, "axis", [0.0, 0.0, 1.0])?;
    let axis_len = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    if axis_len <= 1.0e-9 {
        return Err(Error::invalid("rotation `axis` cannot be zero"));
    }
    let deg = args
        .get("angle_deg")
        .and_then(Value::as_f64)
        .ok_or_else(|| Error::invalid("missing `angle_deg`"))?;
    ensure_finite(deg, "angle_deg")?;
    let targets = target_ids(doc, args);
    if targets.is_empty() {
        return Err(Error::invalid("nothing selected to rotate"));
    }
    let unit = Vector::new(axis[0] / axis_len, axis[1] / axis_len, axis[2] / axis_len);
    let rot = Xform::rotation(&unit, deg.to_radians(), false);
    let count =
        doc.transform_entities(&targets, &Gizmo::centred_about(&rot, &selection_pivot(doc)));
    ok_edit(
        "transform.rotate",
        format!("Rotated {count} object(s) by {deg} deg"),
        json!({ "rotated": count }),
    )
}

pub fn cmd_transform_scale(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let s = args
        .get("factor")
        .and_then(Value::as_f64)
        .ok_or_else(|| Error::invalid("missing `factor`"))?;
    ensure_finite(s, "factor")?;
    if !(1.0e-4..=1.0e4).contains(&s) {
        return Err(Error::out_of_bounds(
            "scale `factor` must be in [1e-4, 1e4]",
        ));
    }
    let targets = target_ids(doc, args);
    if targets.is_empty() {
        return Err(Error::invalid("nothing selected to scale"));
    }
    let xf = Gizmo::centred_about(&Xform::scale_xyz(s, s, s), &selection_pivot(doc));
    let count = doc.transform_entities(&targets, &xf);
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

pub fn cmd_select_all(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    doc.selection.selected = doc
        .records
        .iter()
        .filter(|r| r.visible && doc.is_layer_visible(r.layer) && !doc.is_layer_locked(r.layer))
        .map(|r| r.id)
        .collect();
    doc.selection.sub_target = None;
    let n = doc.selection.selected.len();
    doc.bump_revision();
    ok_edit(
        "select.all",
        format!("Selected {n} object(s)"),
        json!({ "count": n }),
    )
}

pub fn cmd_select_hide(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let targets = target_ids(doc, args);
    let mut hidden = 0_usize;
    for rec in &mut doc.records {
        if targets.contains(&rec.id) && rec.visible {
            rec.visible = false;
            hidden += 1;
        }
    }
    doc.selection.selected.retain(|id| !targets.contains(id));
    if hidden > 0 {
        doc.bump_revision();
    }
    ok_edit(
        "select.hide",
        format!("Hid {hidden} object(s)"),
        json!({ "hidden": hidden }),
    )
}

pub fn cmd_select_show(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    let mut shown = 0_usize;
    for rec in &mut doc.records {
        if !rec.visible {
            rec.visible = true;
            shown += 1;
        }
    }
    if shown > 0 {
        doc.bump_revision();
    }
    ok_edit(
        "select.show",
        format!("Shown {shown} hidden object(s)"),
        json!({ "shown": shown }),
    )
}

pub fn cmd_select_by_id(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let raw = args
        .get("id")
        .and_then(Value::as_u64)
        .ok_or_else(|| Error::invalid("missing `id`"))?;
    let id = EntityId(raw);
    doc.record(id)
        .ok_or_else(|| Error::not_found(format!("EntityId({raw}) not found")))?;
    doc.selection.select_single(id, None);
    doc.bump_revision();
    ok_edit(
        "select.by_id",
        format!("Selected #{}", id.0),
        json!({ "id": id.0 }),
    )
}

pub fn cmd_select_clear(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    doc.selection.clear();
    doc.selection.lasso_armed = false;
    doc.bump_revision();
    ok_edit("select.clear", "Selection cleared".into(), json!({}))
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
    doc.bump_revision();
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
        "Select Lasso — drag a loop around objects".into(),
        json!({ "lasso_armed": true }),
    )
}

pub fn cmd_layer_create(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let raw = args.get("name").and_then(Value::as_str).unwrap_or("");
    let name = raw.trim();
    if name.is_empty() {
        return Err(Error::invalid("layer `name` cannot be empty"));
    }
    let pal = [
        Rgba8::rgb(0, 124, 85),
        Rgba8::rgb(184, 123, 66),
        Rgba8::rgb(52, 118, 176),
        Rgba8::rgb(164, 72, 68),
    ];
    let id = doc.create_layer(name, pal[doc.layers.len() % pal.len()], None);
    doc.active_layer = id;
    ok_edit(
        "layer.create",
        format!("Created layer `{name}` (id={})", id.0),
        json!({ "layer_id": id.0 }),
    )
}

pub fn cmd_layer_set_visible(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let raw = args
        .get("layer_id")
        .and_then(Value::as_u64)
        .ok_or_else(|| Error::invalid("missing `layer_id`"))?;
    let vis = args
        .get("visible")
        .and_then(Value::as_bool)
        .ok_or_else(|| Error::invalid("missing `visible` boolean"))?;
    let id = LayerId(u32::try_from(raw).map_err(|_| Error::invalid("layer_id out of range"))?);
    let layer = doc
        .layer_mut(id)
        .ok_or_else(|| Error::not_found(format!("LayerId({}) not found", id.0)))?;
    layer.visible = vis;
    doc.bump_revision();
    ok_edit(
        "layer.set_visible",
        format!("Layer #{} visible={vis}", id.0),
        json!({ "layer_id": id.0, "visible": vis }),
    )
}

pub(crate) fn target_ids(doc: &Document, args: &Value) -> Vec<EntityId> {
    if let Some(arr) = args.get("ids").and_then(Value::as_array) {
        arr.iter().filter_map(Value::as_u64).map(EntityId).collect()
    } else {
        doc.selection.selected.clone()
    }
}

//! Rigid/scale `transform.*`, `select.*`, `layer.*`, and `doc.{undo,redo,clear}` engine commands.

use crate::commands_solids::{opt_vec3, req_vec3};
use crate::spec::{CommandOutput, ParamSpec};
use laika_rs::{Point, Vector, Xform};
use laika_viewer_doc::{Document, SelectionMode};
use laika_viewer_geometry::Gizmo;
use laika_viewer_model::{EntityId, Error, LayerId, Result, Rgba8, ensure_finite};
use serde_json::{Value, json};

pub const P_MOVE: &[ParamSpec] = &[ParamSpec {
    name: "delta",
    kind: "vec3",
    required: true,
    description: "Translation [dx,dy,dz] mm",
}];

pub const P_ROTATE: &[ParamSpec] = &[
    ParamSpec {
        name: "axis",
        kind: "vec3",
        required: false,
        description: "Rotation axis [x,y,z]",
    },
    ParamSpec {
        name: "angle_deg",
        kind: "f64",
        required: true,
        description: "Angle in degrees",
    },
];

pub const P_SCALE: &[ParamSpec] = &[ParamSpec {
    name: "factor",
    kind: "f64",
    required: true,
    description: "Uniform scale factor (> 0)",
}];

pub const P_BY_ID: &[ParamSpec] = &[ParamSpec {
    name: "id",
    kind: "u64",
    required: true,
    description: "1-based EntityId",
}];

pub const P_LAYER_CREATE: &[ParamSpec] = &[ParamSpec {
    name: "name",
    kind: "string",
    required: true,
    description: "New layer name",
}];

pub const P_LAYER_VIS: &[ParamSpec] = &[
    ParamSpec {
        name: "layer_id",
        kind: "u64",
        required: true,
        description: "LayerId integer",
    },
    ParamSpec {
        name: "visible",
        kind: "bool",
        required: true,
        description: "Layer visibility",
    },
];

pub fn cmd_transform_move(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let d = req_vec3(args, "delta")?;
    let targets = target_ids(doc, args);
    if targets.is_empty() {
        return Err(Error::invalid("nothing selected to move"));
    }
    let count = doc.transform_entities(&targets, &Xform::translation(d[0], d[1], d[2]));
    Ok(CommandOutput {
        command_id: "transform.move".to_owned(),
        message: format!(
            "Moved {count} object(s) by [{}, {}, {}] mm",
            d[0], d[1], d[2]
        ),
        created: Vec::new(),
        data: json!({ "moved": count }),
    })
}

pub fn cmd_transform_rotate(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let axis = opt_vec3(args, "axis", [0.0, 0.0, 1.0])?;
    let deg = args
        .get("angle_deg")
        .and_then(Value::as_f64)
        .ok_or_else(|| Error::invalid("missing `angle_deg`"))?;
    ensure_finite(deg, "angle_deg")?;
    let targets = target_ids(doc, args);
    if targets.is_empty() {
        return Err(Error::invalid("nothing selected to rotate"));
    }
    let bounds = doc.selection_or_scene_bounds();
    let pivot = if bounds.is_valid() {
        bounds.center()
    } else {
        Point::new(0.0, 0.0, 0.0)
    };
    let rot = Xform::rotation(
        &Vector::new(axis[0], axis[1], axis[2]),
        deg.to_radians(),
        false,
    );
    let count = doc.transform_entities(&targets, &Gizmo::centred_about(&rot, &pivot));
    Ok(CommandOutput {
        command_id: "transform.rotate".to_owned(),
        message: format!("Rotated {count} object(s) by {deg} deg"),
        created: Vec::new(),
        data: json!({ "rotated": count }),
    })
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
    let bounds = doc.selection_or_scene_bounds();
    let pivot = if bounds.is_valid() {
        bounds.center()
    } else {
        Point::new(0.0, 0.0, 0.0)
    };
    let count = doc.transform_entities(
        &targets,
        &Gizmo::centred_about(&Xform::scale_xyz(s, s, s), &pivot),
    );
    Ok(CommandOutput {
        command_id: "transform.scale".to_owned(),
        message: format!("Scaled {count} object(s) by {s}x"),
        created: Vec::new(),
        data: json!({ "scaled": count }),
    })
}

pub fn cmd_transform_delete(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let count = doc.delete_entities(&target_ids(doc, args));
    Ok(CommandOutput {
        command_id: "transform.delete".to_owned(),
        message: format!("Deleted {count} object(s)"),
        created: Vec::new(),
        data: json!({ "deleted": count }),
    })
}

pub fn cmd_select_all(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    doc.selection.selected = doc
        .records
        .iter()
        .filter(|r| doc.is_layer_visible(r.layer) && !doc.is_layer_locked(r.layer))
        .map(|r| r.id)
        .collect();
    let n = doc.selection.selected.len();
    Ok(CommandOutput {
        command_id: "select.all".to_owned(),
        message: format!("Selected {n} object(s)"),
        created: Vec::new(),
        data: json!({ "count": n }),
    })
}

pub fn cmd_select_by_id(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let raw = args
        .get("id")
        .and_then(Value::as_u64)
        .ok_or_else(|| Error::invalid("missing `id`"))?;
    let id = EntityId(raw);
    if doc.record(id).is_none() {
        return Err(Error::not_found(format!("EntityId({raw}) not found")));
    }
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "select.by_id".to_owned(),
        message: format!("Selected #{}", id.0),
        created: Vec::new(),
        data: json!({ "id": id.0 }),
    })
}

pub fn cmd_select_clear(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    doc.selection.clear();
    Ok(CommandOutput {
        command_id: "select.clear".to_owned(),
        message: "Selection cleared".to_owned(),
        created: Vec::new(),
        data: json!({}),
    })
}

pub fn cmd_select_mode(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let mode_str = args.get("mode").and_then(Value::as_str).unwrap_or("object");
    doc.selection.mode = match mode_str {
        "object" => SelectionMode::Object,
        "edge" => SelectionMode::Edge,
        "face" => SelectionMode::Face,
        other => return Err(Error::invalid(format!("unknown selection mode `{other}`"))),
    };
    Ok(CommandOutput {
        command_id: "select.mode".to_owned(),
        message: format!("Selection mode: {:?}", doc.selection.mode),
        created: Vec::new(),
        data: json!({ "mode": mode_str }),
    })
}

pub fn cmd_layer_create(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let name = args
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::invalid("missing layer `name`"))?;
    if name.trim().is_empty() {
        return Err(Error::invalid("layer `name` cannot be empty"));
    }
    let palette = [
        Rgba8::rgb(0, 124, 85),
        Rgba8::rgb(184, 123, 66),
        Rgba8::rgb(52, 118, 176),
        Rgba8::rgb(164, 72, 68),
    ];
    let col = palette[doc.layers.len() % palette.len()];
    let id = doc.create_layer(name.trim(), col, None);
    doc.active_layer = id;
    Ok(CommandOutput {
        command_id: "layer.create".to_owned(),
        message: format!("Created layer `{}` (id={})", name.trim(), id.0),
        created: Vec::new(),
        data: json!({ "layer_id": id.0 }),
    })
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
    Ok(CommandOutput {
        command_id: "layer.set_visible".to_owned(),
        message: format!("Layer #{} visible={vis}", id.0),
        created: Vec::new(),
        data: json!({ "layer_id": id.0, "visible": vis }),
    })
}

pub fn cmd_doc_undo(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    let did = doc.undo()?;
    Ok(CommandOutput {
        command_id: "doc.undo".to_owned(),
        message: if did {
            "Undid last command"
        } else {
            "Nothing to undo"
        }
        .to_owned(),
        created: Vec::new(),
        data: json!({ "undone": did }),
    })
}

pub fn cmd_doc_redo(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    let did = doc.redo()?;
    Ok(CommandOutput {
        command_id: "doc.redo".to_owned(),
        message: if did {
            "Redid command"
        } else {
            "Nothing to redo"
        }
        .to_owned(),
        created: Vec::new(),
        data: json!({ "redone": did }),
    })
}

pub fn cmd_doc_clear(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    doc.load_session(laika_rs::Session::new("laika_document"), LayerId::DEFAULT);
    Ok(CommandOutput {
        command_id: "doc.clear".to_owned(),
        message: "Cleared scene objects".to_owned(),
        created: Vec::new(),
        data: json!({}),
    })
}

pub(crate) fn target_ids(doc: &Document, args: &Value) -> Vec<EntityId> {
    if let Some(arr) = args.get("ids").and_then(Value::as_array) {
        arr.iter().filter_map(Value::as_u64).map(EntityId).collect()
    } else {
        doc.selection.selected.clone()
    }
}

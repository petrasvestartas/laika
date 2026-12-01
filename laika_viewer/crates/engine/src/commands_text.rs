//! 3D viewport `text.add` annotation (`$TeX$` & prose anchored in millimetres) and
//! `view.names` object nameplate toggle.

use crate::commands_solids::opt_vec3;
use crate::commands_view::P_OPT_BOOL;
use crate::spec::{CommandOutput, ParamSpec};
use laika_rs::Point;
use laika_viewer_doc::Document;
use laika_viewer_model::{Error, Result};
use serde_json::{Value, json};

pub const P_TEXT_ADD: &[ParamSpec] = &[
    ParamSpec::opt(
        "origin",
        "vec3",
        "Anchor [x, y, z] mm (defaults to CPlane origin)",
    ),
    ParamSpec::opt("size", "f64", "Font size in logical points [6.0, 96.0]"),
    ParamSpec::req("text", "rest", "Label text or inline $TeX$ equation"),
];

pub fn cmd_text_add(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let raw = args
        .get("text")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| Error::invalid("Text requires non-empty text or $math$"))?;
    if raw.len() > 2_048 {
        return Err(Error::out_of_bounds("Text exceeds 2048 bytes"));
    }
    let o = opt_vec3(args, "origin", doc.cplane.origin_mm)?;
    let size = args
        .get("size")
        .and_then(Value::as_f64)
        .unwrap_or(15.5)
        .clamp(6.0, 96.0) as f32;
    let id = doc.add_point(Point::new(o[0], o[1], o[2]), "Text");
    if let Some(rec) = doc.record_mut(id) {
        rec.text = Some(raw.to_owned());
        rec.text_size_pt = Some(size);
    }
    doc.selection.select_single(id, None);
    doc.bump_revision();
    Ok(CommandOutput {
        command_id: "text.add".to_owned(),
        message: format!("Placed Text #{}: {raw}", id.0),
        created: vec![id],
        data: json!({ "origin_mm": o, "size_pt": size, "text": raw }),
    })
}

pub fn cmd_view_names(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let next = args
        .get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(!doc.display.view_names);
    doc.display.view_names = next;
    doc.bump_revision();
    let _ = P_OPT_BOOL;
    let msg = if next {
        "View Names On"
    } else {
        "View Names Off"
    };
    Ok(CommandOutput {
        command_id: "view.names".to_owned(),
        message: msg.to_owned(),
        created: Vec::new(),
        data: json!({ "view_names": next }),
    })
}

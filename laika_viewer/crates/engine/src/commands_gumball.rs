//! 3D Gumball frame alignment (`gumball.align`), pivot relocation (`gumball.pivot`),
//! reset (`gumball.reset`), and shorthand router (`Gumball World|Object|CPlane|Pivot|Reset`).

use crate::commands_solids::req_vec3;
use crate::parse::run_command_line;
use crate::registry::run_by_id;
use crate::spec::{CommandOutput, ParamSpec};
use laika_viewer_doc::{Document, GizmoSettings};
use laika_viewer_geometry::GizmoAlign;
use laika_viewer_model::{Error, Result};
use serde_json::{Value, json};

pub const P_GUMBALL_ALIGN: &[ParamSpec] =
    &[ParamSpec::req("mode", "string", "world | object | cplane")];
pub const P_GUMBALL_PIVOT: &[ParamSpec] =
    &[ParamSpec::req("point", "vec3", "Custom pivot [x,y,z] mm")];

pub fn cmd_gumball_align(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let raw = args.get("mode").and_then(Value::as_str).unwrap_or("world");
    let align = match raw.to_ascii_lowercase().as_str() {
        "world" => GizmoAlign::World,
        "object" | "local" => GizmoAlign::Object,
        "cplane" => GizmoAlign::CPlane,
        other => return Err(Error::invalid(format!("unknown gumball mode `{other}`"))),
    };
    doc.gizmo.align = align;
    doc.bump_revision();
    let label = format!("{align:?}");
    Ok(CommandOutput {
        command_id: "gumball.align".to_owned(),
        message: format!("Gumball aligned to {label}"),
        created: Vec::new(),
        data: json!({ "align": label }),
    })
}

pub fn cmd_gumball_pivot(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let pt = req_vec3(args, "point")?;
    doc.gizmo.custom_pivot_mm = Some(pt);
    doc.bump_revision();
    Ok(CommandOutput {
        command_id: "gumball.pivot".to_owned(),
        message: format!(
            "Gumball pivot set to [{:.1}, {:.1}, {:.1}] mm",
            pt[0], pt[1], pt[2]
        ),
        created: Vec::new(),
        data: json!({ "pivot_mm": pt }),
    })
}

pub fn cmd_gumball_reset(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    doc.gizmo = GizmoSettings::default();
    doc.bump_revision();
    Ok(CommandOutput {
        command_id: "gumball.reset".to_owned(),
        message: "Gumball reset to World centroid".to_owned(),
        created: Vec::new(),
        data: json!({ "align": "World", "pivot_mm": Value::Null }),
    })
}

pub(crate) fn run_gumball_shorthand(doc: &mut Document, raw_tail: &str) -> Result<CommandOutput> {
    let (s, r) = raw_tail
        .split_once(char::is_whitespace)
        .unwrap_or((raw_tail, ""));
    let (sub, rest) = (s.trim().to_ascii_lowercase(), r.trim());
    match sub.as_str() {
        "world" | "object" | "local" | "cplane" => {
            run_command_line(doc, &format!("gumball.align {sub}"))
        }
        "reset" => run_by_id(doc, "gumball.reset", &json!({})),
        "pivot" if !rest.is_empty() => run_command_line(doc, &format!("gumball.pivot {rest}")),
        _ => Err(Error::invalid(
            "Usage: gumball <world|object|cplane|pivot x,y,z|reset>",
        )),
    }
}

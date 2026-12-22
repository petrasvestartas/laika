//! Appearance & shading-mode engine commands (`view.{outline,lighting,backfaces,edges,point_size,edl}`,
//! per-object `edit.{color,alpha}` overrides, and hex/RGB/named colour parser).

use crate::commands_clip::out;
use crate::commands_edit::target_ids;
use crate::spec::{CommandOutput, ParamSpec, req_f64, req_str};
use laika_viewer_doc::{Document, RowChange};
use laika_viewer_model::{Error, Result, ensure_finite};
use serde_json::{Value, json};

pub const P_POINT_SIZE: &[ParamSpec] = &[ParamSpec::req(
    "size",
    "f64",
    "Global point & PointCloud radius multiplier in [0.25, 16.0]",
)];
pub const P_EDL: &[ParamSpec] = &[ParamSpec::opt(
    "strength",
    "string",
    "Eye-Dome Lighting strength in [0.0, 4.0], `on`, or `off` (omit to toggle)",
)];
pub const P_COLOR: &[ParamSpec] = &[
    ParamSpec::req("color", "string", "#RRGGBB | r,g,b | named colour | reset"),
    ParamSpec::opt("edge", "bool", "true = override edge stroke colour"),
];
pub const P_ALPHA: &[ParamSpec] = &[ParamSpec::req(
    "alpha",
    "string",
    "Per-object opacity in [0.0, 1.0] or `reset`",
)];

fn enabled_or(args: &Value, fallback: bool) -> bool {
    args.get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(fallback)
}

pub fn cmd_view_outline(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let on = enabled_or(args, !doc.display.to_render_options().outlines);
    doc.display.outlines = on;
    if !on {
        doc.display.outline_px = 0.0;
    } else if doc.display.outline_px <= 0.0 {
        doc.display.outline_px = 0.5;
    }
    let msg = if on { "Outline On" } else { "Outline Off" };
    out("view.outline", msg, Vec::new(), json!({ "outlines": on }))
}

pub fn cmd_view_lighting(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let on = enabled_or(args, !doc.display.lighting);
    doc.display.lighting = on;
    let msg = if on {
        "View Lighting On"
    } else {
        "View Lighting Off"
    };
    out("view.lighting", msg, Vec::new(), json!({ "lighting": on }))
}

pub fn cmd_view_backfaces(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let on = enabled_or(args, !doc.display.backfaces);
    doc.display.backfaces = on;
    let msg = if on {
        "View Backfaces On"
    } else {
        "View Backfaces Off"
    };
    out(
        "view.backfaces",
        msg,
        Vec::new(),
        json!({ "backfaces": on }),
    )
}

pub fn cmd_view_edges(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let on = enabled_or(args, !doc.display.show_edges);
    doc.display.show_edges = on;
    let msg = if on {
        "Surface Edges Shown"
    } else {
        "Surface Edges Hidden"
    };
    out("view.edges", msg, Vec::new(), json!({ "show_edges": on }))
}

pub fn cmd_view_point_size(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let raw = req_f64(args, "size", "missing `size` in [0.25, 16.0]")?;
    ensure_finite(raw, "size")?;
    if !(0.25..=16.0).contains(&raw) {
        return Err(Error::out_of_bounds("`size` must be in [0.25, 16.0]"));
    }
    doc.display.point_size = raw as f32;
    out(
        "view.point_size",
        format!("Point size scale: {:.2}x", doc.display.point_size),
        Vec::new(),
        json!({ "point_size": doc.display.point_size }),
    )
}

pub fn cmd_view_edl(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let next = match args.get("strength") {
        None | Some(Value::Null) => f32::from(doc.display.edl_strength <= 0.0) * 0.25,
        Some(Value::Bool(b)) => f32::from(*b) * 0.25,
        Some(v) => {
            let raw = match v {
                Value::Number(n) => n
                    .as_f64()
                    .ok_or_else(|| Error::invalid("`strength` must be in [0.0, 4.0]"))?,
                Value::String(s) if s.trim().eq_ignore_ascii_case("off") => 0.0,
                Value::String(s) if s.trim().eq_ignore_ascii_case("on") => 0.25,
                Value::String(s) => s
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| Error::invalid("`strength` must be 0..4, `on`, or `off`"))?,
                _ => return Err(Error::invalid("`strength` must be in [0.0, 4.0]")),
            };
            ensure_finite(raw, "strength")?;
            if !(0.0..=4.0).contains(&raw) {
                return Err(Error::out_of_bounds("`strength` must be in [0.0, 4.0]"));
            }
            raw as f32
        }
    };
    doc.display.edl_strength = next;
    out(
        "view.edl",
        format!("PointCloud EDL: {:.2}", doc.display.edl_strength),
        Vec::new(),
        json!({ "edl_strength": doc.display.edl_strength }),
    )
}

pub fn cmd_edit_color(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let raw = req_str(args, "color", "missing `color`")?;
    let edge = args.get("edge").and_then(Value::as_bool).unwrap_or(false);
    let targets = target_ids(doc, args);
    if targets.is_empty() {
        return Err(Error::invalid("nothing selected to color"));
    }
    let rgba = if raw.eq_ignore_ascii_case("reset") || raw.eq_ignore_ascii_case("default") {
        None
    } else {
        Some(parse_rgba8(raw)?)
    };
    let mut changed = Vec::new();
    for id in targets {
        if doc.record(id).is_some_and(|r| doc.is_layer_locked(r.layer)) {
            continue;
        }
        if let Some(rec) = doc.record_mut(id) {
            if edge {
                rec.edge_color = rgba;
            } else {
                rec.face_color = rgba;
            }
            changed.push(id);
        }
    }
    let updated = changed.len();
    if updated > 0 {
        doc.touch_entities(RowChange::Colour, &changed);
    }
    let kind = if edge { "edge" } else { "face" };
    out(
        "edit.color",
        format!("Updated {kind} colour on {updated} object(s)"),
        Vec::new(),
        json!({ "updated": updated, "edge": edge, "rgba": rgba }),
    )
}

pub fn cmd_edit_alpha(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let targets = target_ids(doc, args);
    if targets.is_empty() {
        return Err(Error::invalid("nothing selected for alpha"));
    }
    let val = match args.get("alpha") {
        Some(Value::String(s))
            if s.eq_ignore_ascii_case("reset") || s.eq_ignore_ascii_case("default") =>
        {
            None
        }
        Some(Value::String(s)) => Some(
            s.parse::<f64>()
                .map_err(|_| Error::invalid("alpha must be 0..1 or Reset"))?,
        ),
        Some(Value::Number(n)) => n.as_f64(),
        _ => return Err(Error::invalid("missing `alpha` in [0.0, 1.0] or `reset`")),
    };
    let alpha_f32 = match val {
        Some(v) if v.is_finite() && (0.0..=1.0).contains(&v) => Some(v as f32),
        Some(_) => return Err(Error::out_of_bounds("`alpha` must be in [0.0, 1.0]")),
        None => None,
    };
    let mut updated = 0_usize;
    for id in targets {
        if doc.record(id).is_some_and(|r| doc.is_layer_locked(r.layer)) {
            continue;
        }
        if let Some(rec) = doc.record_mut(id) {
            rec.alpha = alpha_f32;
            updated += 1;
        }
    }
    if updated > 0 {
        doc.bump_revision();
    }
    out(
        "edit.alpha",
        format!("Updated alpha on {updated} object(s)"),
        Vec::new(),
        json!({ "updated": updated, "alpha": alpha_f32 }),
    )
}

pub(crate) fn parse_rgba8(s: &str) -> Result<[u8; 4]> {
    let t = s.trim();
    if let Some(hex) = t.strip_prefix('#') {
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::invalid(format!("bad hex color `{t}`")));
        }
        let b = |i| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| Error::invalid("bad hex"));
        return match hex.len() {
            6 => Ok([b(0)?, b(2)?, b(4)?, 255]),
            8 => Ok([b(0)?, b(2)?, b(4)?, b(6)?]),
            _ => Err(Error::invalid("hex color must be #RRGGBB or #RRGGBBAA")),
        };
    }
    if t.contains(',') {
        let mut channels = Vec::new();
        for part in t.split(',') {
            let Ok(channel) = part.trim().parse::<u8>() else {
                return Err(Error::invalid("RGB bytes must be 0..255"));
            };
            channels.push(channel);
        }
        return match channels.as_slice() {
            [r, g, b] => Ok([*r, *g, *b, 255]),
            [r, g, b, a] => Ok([*r, *g, *b, *a]),
            _ => Err(Error::invalid("RGB tuple must be r,g,b or r,g,b,a")),
        };
    }
    match t.to_ascii_lowercase().as_str() {
        "red" => Ok([214, 54, 48, 255]),
        "green" => Ok([42, 148, 86, 255]),
        "blue" => Ok([48, 114, 196, 255]),
        "gold" | "yellow" => Ok([224, 168, 42, 255]),
        "orange" | "terracotta" => Ok([204, 98, 56, 255]),
        "cyan" | "teal" | "glass" => Ok([84, 172, 198, 255]),
        "white" => Ok([245, 245, 243, 255]),
        "black" => Ok([26, 28, 32, 255]),
        "grey" | "gray" | "steel" => Ok([142, 154, 166, 255]),
        "clay" | "timber" => Ok([212, 178, 136, 255]),
        other => Err(Error::invalid(format!("unknown colour `{other}`"))),
    }
}

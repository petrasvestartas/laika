//! Hierarchical `layer.*` engine commands (`layer.panel`, `layer.create`,
//! `layer.create_sublayer`, `layer.rename`, `layer.delete`, `layer.duplicate`,
//! `layer.set_visible`, `layer.set_locked`, `layer.set_color`, `layer.set_current`).

use crate::spec::{CommandOutput, ParamSpec};
use laika_viewer_doc::Document;
use laika_viewer_model::{Error, LayerId, Result, Rgba8};
use serde_json::{Value, json};

pub const P_LAYER_PANEL: &[ParamSpec] = &[
    ParamSpec::opt("mode", "string", "toggle|on|off|all"),
    ParamSpec::opt("enabled", "bool", "Open/close flag"),
];
pub const P_LAYER_CREATE: &[ParamSpec] = &[
    ParamSpec::opt("name", "string", "Layer name"),
    ParamSpec::opt("parent_id", "u64", "Parent LayerId"),
];
pub const P_LAYER_SUBLAYER: &[ParamSpec] = &[
    ParamSpec::opt("parent_id", "u64", "Parent LayerId"),
    ParamSpec::opt("name", "string", "Sublayer name"),
];
pub const P_LAYER_RENAME: &[ParamSpec] = &[
    ParamSpec::opt("layer_id", "u64", "Target LayerId"),
    ParamSpec::req("name", "string", "New name"),
];
pub const P_LAYER_ID_OPT: &[ParamSpec] = &[ParamSpec::opt("layer_id", "u64", "LayerId")];
pub const P_LAYER_ID_REQ: &[ParamSpec] = &[ParamSpec::req("layer_id", "u64", "LayerId")];
pub const P_LAYER_VIS: &[ParamSpec] = &[
    ParamSpec::req("layer_id", "u64", "LayerId"),
    ParamSpec::opt("visible", "bool", "Lamp state"),
];
pub const P_LAYER_LOCK: &[ParamSpec] = &[
    ParamSpec::req("layer_id", "u64", "LayerId"),
    ParamSpec::opt("locked", "bool", "Lock state"),
];
pub const P_LAYER_COLOR: &[ParamSpec] = &[
    ParamSpec::opt("layer_id", "u64", "LayerId"),
    ParamSpec::req("color", "string", "#RRGGBB or original"),
];

const PALETTE: [Rgba8; 6] = [
    Rgba8::rgb(0, 124, 85),
    Rgba8::rgb(184, 123, 66),
    Rgba8::rgb(52, 118, 176),
    Rgba8::rgb(164, 72, 68),
    Rgba8::rgb(138, 96, 178),
    Rgba8::rgb(218, 162, 54),
];

fn out(id: &str, msg: impl Into<String>, data: Value) -> Result<CommandOutput> {
    Ok(CommandOutput::ok(id, msg, data))
}

fn to_lid(n: u64) -> Result<LayerId> {
    u32::try_from(n)
        .map(LayerId)
        .map_err(|_| Error::invalid("bad layer_id"))
}

fn lid_opt(doc: &Document, args: &Value, key: &str) -> Result<LayerId> {
    match args.get(key).and_then(Value::as_u64) {
        Some(n) => to_lid(n),
        None => Ok(doc.active_layer),
    }
}

fn lid_req(args: &Value) -> Result<LayerId> {
    let raw = args.get("layer_id").and_then(Value::as_u64);
    to_lid(raw.ok_or_else(|| Error::invalid("missing `layer_id`"))?)
}

fn missing(id: LayerId) -> Error {
    Error::not_found(format!("LayerId({}) not found", id.0))
}

pub fn cmd_layer_panel(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let mut all = false;
    let b_opt = args
        .get("enabled")
        .or_else(|| args.get("mode"))
        .and_then(Value::as_bool);
    let next = match (b_opt, args.get("mode").and_then(Value::as_str)) {
        (Some(b), _) => b,
        (None, Some(s)) => match s.to_ascii_lowercase().as_str() {
            "on" | "open" | "show" => true,
            "off" | "close" | "hide" => false,
            "all" => {
                all = true;
                true
            }
            "toggle" | "" => !doc.display.layers_panel,
            other => return Err(Error::invalid(format!("unknown mode `{other}`"))),
        },
        (None, None) => !doc.display.layers_panel,
    };
    doc.display.layers_panel = next;
    if all {
        doc.display.layers_expand_all = doc.display.layers_expand_all.saturating_add(1);
    }
    let msg = if all {
        "Layers All"
    } else if next {
        "Layers On"
    } else {
        "Layers Off"
    };
    out("layer.panel", msg, json!({ "open": next }))
}

pub fn cmd_layer_create(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let fb = format!("Layer {}", doc.layers.len());
    let name = args
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or(&fb)
        .trim();
    if name.is_empty() {
        return Err(Error::invalid("layer `name` cannot be empty"));
    }
    let parent = match args.get("parent_id").and_then(Value::as_u64) {
        Some(raw) => {
            let pid = to_lid(raw)?;
            doc.layer(pid).ok_or_else(|| missing(pid))?;
            Some(pid)
        }
        None => None,
    };
    let id = doc.create_layer(name, PALETTE[doc.layers.len() % PALETTE.len()], parent);
    doc.active_layer = id;
    out(
        "layer.create",
        format!("Created `{name}`"),
        json!({ "layer_id": id.0 }),
    )
}

pub fn cmd_layer_create_sublayer(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let pid = lid_opt(doc, args, "parent_id")?;
    doc.layer(pid).ok_or_else(|| missing(pid))?;
    let fb = format!("Sublayer {}", doc.layers.len());
    let name = args
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or(&fb)
        .trim();
    if name.is_empty() {
        return Err(Error::invalid("sublayer `name` cannot be empty"));
    }
    let id = doc.create_layer(name, PALETTE[doc.layers.len() % PALETTE.len()], Some(pid));
    doc.active_layer = id;
    let d = json!({ "layer_id": id.0, "parent_id": pid.0 });
    out("layer.create_sublayer", format!("Created `{name}`"), d)
}

pub fn cmd_layer_rename(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let id = lid_opt(doc, args, "layer_id")?;
    let name = args
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::invalid("missing `name`"))?
        .trim();
    if name.is_empty() {
        return Err(Error::invalid("layer `name` cannot be empty"));
    }
    doc.layer_mut(id).ok_or_else(|| missing(id))?.name = name.to_owned();
    doc.bump_instance_revision();
    out(
        "layer.rename",
        format!("Renamed to `{name}`"),
        json!({ "layer_id": id.0 }),
    )
}

pub fn cmd_layer_delete(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let n = doc.delete_layer_tree(lid_opt(doc, args, "layer_id")?)?;
    out(
        "layer.delete",
        format!("Deleted {n} layer(s)"),
        json!({ "removed": n }),
    )
}

pub fn cmd_layer_duplicate(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let dup = doc.duplicate_layer(lid_opt(doc, args, "layer_id")?)?;
    out(
        "layer.duplicate",
        format!("Duplicated -> #{}", dup.0),
        json!({ "layer_id": dup.0 }),
    )
}

pub fn cmd_layer_set_visible(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let id = lid_req(args)?;
    let cur = doc.layer(id).ok_or_else(|| missing(id))?.visible;
    let next = args.get("visible").and_then(Value::as_bool).unwrap_or(!cur);
    let l = doc.layer_mut(id).ok_or_else(|| missing(id))?;
    l.visible = next;
    let msg = format!("{} {}", l.name, if next { "shown" } else { "hidden" });
    doc.sync_clipping_planes();
    doc.bump_instance_revision();
    out(
        "layer.set_visible",
        msg,
        json!({ "layer_id": id.0, "visible": next }),
    )
}

pub fn cmd_layer_set_locked(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let id = lid_req(args)?;
    let cur = doc.layer(id).ok_or_else(|| missing(id))?.locked;
    let next = args.get("locked").and_then(Value::as_bool).unwrap_or(!cur);
    let msg = {
        let l = doc.layer_mut(id).ok_or_else(|| missing(id))?;
        l.locked = next;
        format!("{} {}", l.name, if next { "locked" } else { "unlocked" })
    };
    if next {
        let sub = doc.descendant_layers(id);
        let ids: std::collections::HashSet<_> = doc
            .records
            .iter()
            .filter(|r| sub.contains(&r.layer))
            .map(|r| r.id)
            .collect();
        doc.selection.selected.retain(|s| !ids.contains(s));
    }
    doc.bump_instance_revision();
    out("layer.set_locked", msg, json!({ "layer_id": id.0 }))
}

pub fn cmd_layer_set_color(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let id = lid_opt(doc, args, "layer_id")?;
    let raw = args
        .get("color")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::invalid("missing `color`"))?;
    let c = if raw.eq_ignore_ascii_case("original") || raw.eq_ignore_ascii_case("default") {
        doc.theme.surface_clay
    } else {
        parse_hex_rgb(raw)?
    };
    doc.set_layer_color_and_sync(id, c)?;
    let msg = format!("Layer colour #{:02x}{:02x}{:02x}", c.r, c.g, c.b);
    out("layer.set_color", msg, json!({ "layer_id": id.0 }))
}

pub fn cmd_layer_set_current(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let id = lid_req(args)?;
    let l = doc.layer_mut(id).ok_or_else(|| missing(id))?;
    l.visible = true;
    let msg = format!("Current layer: {}", l.name);
    doc.active_layer = id;
    doc.sync_clipping_planes();
    doc.bump_instance_revision();
    out("layer.set_current", msg, json!({ "layer_id": id.0 }))
}

fn parse_hex_rgb(raw: &str) -> Result<Rgba8> {
    let hex = raw.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::invalid(format!("expected #RRGGBB, got `{raw}`")));
    }
    let p = u32::from_str_radix(hex, 16).map_err(|_| Error::invalid("bad hex"))?;
    let (r, g, b) = (
        ((p >> 16) & 0xFF) as u8,
        ((p >> 8) & 0xFF) as u8,
        (p & 0xFF) as u8,
    );
    Ok(Rgba8::rgb(r, g, b))
}

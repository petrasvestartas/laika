//! Selection filters (`select.by_name`, `select.small`), object locking (`select.lock`,
//! `select.unlock`), `Element` toggles (`element.attributes`, `element.interactions`),
//! `OSnap`/`GridSnap` (`snap.mode`, `snap.grid`), and silhouette `view.outline`.

use crate::commands_edit::target_ids;
use crate::spec::{CommandOutput, ParamSpec};
use laika_viewer_doc::{
    Document, SNAP_CENTER, SNAP_END, SNAP_MID, SNAP_NEAR, SNAP_PERP, SNAP_VERTEX,
};
use laika_viewer_model::{EntityId, Error, Result, ensure_finite};
use serde_json::{Value, json};

pub const P_BY_NAME: &[ParamSpec] = &[ParamSpec::req("query", "rest", "Name substring")];
pub const P_SMALL: &[ParamSpec] = &[ParamSpec::req(
    "max_diag_mm",
    "f64",
    "Max AABB diagonal (mm)",
)];
pub const P_LOCK: &[ParamSpec] = &[ParamSpec::opt("locked", "bool", "Lock or unlock")];
pub const P_SNAP_MODE: &[ParamSpec] = &[ParamSpec::opt(
    "mode",
    "string",
    "on|off|end|mid|center|vertex|near|perp",
)];
pub const P_SNAP_GRID: &[ParamSpec] = &[
    ParamSpec::opt("enabled", "bool", "Enable/disable grid snap"),
    ParamSpec::opt("step_mm", "f64", "Grid spacing (mm)"),
];

fn state_out(id: &str, msg: impl Into<String>, data: Value) -> Result<CommandOutput> {
    Ok(CommandOutput {
        command_id: id.to_owned(),
        message: msg.into(),
        created: Vec::new(),
        data,
    })
}

pub fn cmd_select_by_name(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let raw = args
        .get("query")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let stripped = ['"', '\'']
        .iter()
        .find_map(|&q| raw.strip_prefix(q)?.strip_suffix(q))
        .unwrap_or(raw)
        .trim();
    if stripped.is_empty() {
        return Err(Error::invalid(
            "type a name after Select By Name; try `Select By Name column`",
        ));
    }
    let needle = stripped.to_lowercase();
    let found: Vec<EntityId> = doc
        .records
        .iter()
        .filter(|r| {
            r.visible
                && doc.is_layer_visible(r.layer)
                && !doc.is_entity_locked(r.id)
                && r.name.to_lowercase().contains(&needle)
        })
        .map(|r| r.id)
        .collect();
    if found.is_empty() {
        return Err(Error::not_found(format!(
            "no visible unlocked object matches `{stripped}`"
        )));
    }
    let n = found.len();
    doc.selection.selected = found;
    doc.selection.active_sub_id = None;
    state_out(
        "select.by_name",
        format!("{n} selected: names containing `{stripped}`"),
        json!({ "count": n, "query": stripped }),
    )
}

pub fn cmd_select_small(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let max_d = args
        .get("max_diag_mm")
        .and_then(Value::as_f64)
        .ok_or_else(|| Error::invalid("missing `max_diag_mm`"))?;
    ensure_finite(max_d, "max_diag_mm")?;
    if max_d <= 0.0 || max_d > 1.0e9 {
        return Err(Error::out_of_bounds("`max_diag_mm` must be in (0, 1e9] mm"));
    }
    let found: Vec<EntityId> = doc
        .records
        .iter()
        .filter(|r| r.visible && doc.is_layer_visible(r.layer) && !doc.is_entity_locked(r.id))
        .filter(|r| {
            doc.entity_world_bounds(r.id)
                .is_some_and(|b| b.is_valid() && b.diagonal() < max_d)
        })
        .map(|r| r.id)
        .collect();
    if found.is_empty() {
        return Err(Error::not_found(format!(
            "no visible object has diagonal < {max_d} mm"
        )));
    }
    let n = found.len();
    doc.selection.selected = found;
    doc.selection.active_sub_id = None;
    state_out(
        "select.small",
        format!("{n} selected: diagonal < {max_d} mm"),
        json!({ "count": n, "max_diag_mm": max_d }),
    )
}

pub fn cmd_select_lock(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let lock_on = args.get("locked").and_then(Value::as_bool).unwrap_or(true);
    if !lock_on {
        return cmd_select_unlock(doc, args);
    }
    let targets = target_ids(doc, args);
    if targets.is_empty() {
        return Err(Error::invalid("select object(s) to lock"));
    }
    let mut count = 0_usize;
    for rec in &mut doc.records {
        if targets.contains(&rec.id) && !rec.locked {
            rec.locked = true;
            count += 1;
        }
    }
    doc.selection.selected.retain(|id| !targets.contains(id));
    if count > 0 {
        doc.bump_revision();
    }
    state_out(
        "select.lock",
        format!("Locked {count} object(s)"),
        json!({ "locked": count }),
    )
}

pub fn cmd_select_unlock(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    let mut unlocked = 0_usize;
    for rec in &mut doc.records {
        if rec.locked {
            rec.locked = false;
            unlocked += 1;
        }
    }
    if unlocked > 0 {
        doc.bump_revision();
    }
    state_out(
        "select.unlock",
        format!("Unlocked {unlocked} object(s)"),
        json!({ "unlocked": unlocked }),
    )
}

pub fn cmd_snap_mode(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    if let Some(b) = args.get("mode").and_then(Value::as_bool) {
        doc.snap.enabled = b;
        return state_out(
            "snap.mode",
            if b { "Snap On" } else { "Snap Off" },
            json!({ "enabled": b }),
        );
    }
    let raw = args
        .get("mode")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if raw.is_empty()
        || raw.eq_ignore_ascii_case("on")
        || raw.eq_ignore_ascii_case("off")
        || raw.eq_ignore_ascii_case("true")
        || raw.eq_ignore_ascii_case("false")
    {
        doc.snap.enabled = match raw.to_ascii_lowercase().as_str() {
            "on" | "true" => true,
            "off" | "false" => false,
            _ => !doc.snap.enabled,
        };
        return state_out(
            "snap.mode",
            if doc.snap.enabled {
                "Snap On"
            } else {
                "Snap Off"
            },
            json!({ "enabled": doc.snap.enabled }),
        );
    }
    let (label, bit) = match raw.to_ascii_lowercase().as_str() {
        "end" | "endpoint" => ("End", SNAP_END),
        "mid" | "midpoint" => ("Mid", SNAP_MID),
        "center" | "cen" => ("Center", SNAP_CENTER),
        "vertex" | "vert" => ("Vertex", SNAP_VERTEX),
        "near" | "nearest" => ("Near", SNAP_NEAR),
        "perp" | "perpendicular" => ("Perp", SNAP_PERP),
        other => return Err(Error::invalid(format!("unknown Snap mode `{other}`"))),
    };
    doc.display.snap_mask ^= bit;
    let on = (doc.display.snap_mask & bit) != 0;
    state_out(
        "snap.mode",
        format!("Snap {label} {}", if on { "On" } else { "Off" }),
        json!({ "kind": label, "enabled": on }),
    )
}

pub fn cmd_snap_grid(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    if let Some(step) = args.get("step_mm").and_then(Value::as_f64) {
        ensure_finite(step, "step_mm")?;
        if step <= 0.0 || step > 1.0e7 {
            return Err(Error::out_of_bounds(
                "grid `step_mm` must be in (0, 1e7] mm",
            ));
        }
        doc.cplane.grid_step_mm = step;
        doc.snap.grid_snap = args.get("enabled").and_then(Value::as_bool).unwrap_or(true);
    } else {
        doc.snap.grid_snap = args
            .get("enabled")
            .and_then(Value::as_bool)
            .unwrap_or(!doc.snap.grid_snap);
    }
    let msg = if doc.snap.grid_snap {
        format!("Grid Snap On · {} mm", doc.cplane.grid_step_mm)
    } else {
        "Grid Snap Off".to_owned()
    };
    state_out(
        "snap.grid",
        msg,
        json!({ "grid_snap": doc.snap.grid_snap, "step_mm": doc.cplane.grid_step_mm }),
    )
}

pub fn cmd_view_outline(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let on = args
        .get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(doc.display.outline_px <= 0.0);
    doc.display.outline_px = if on { 0.5 } else { 0.0 };
    let s = if on { "On" } else { "Off" };
    state_out(
        "view.outline",
        format!("Outline {s}"),
        json!({ "outline": on }),
    )
}

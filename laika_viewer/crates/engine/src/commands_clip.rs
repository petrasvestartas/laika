//! Multi-plane `clip.*` (`<= 6` arbitrary oriented `Clipping Plane`s: `XY`, `YZ`, `ZX`,
//! `Normal`, `3Point`, `Flip`, `On`/`Off`/`Fill`, `Clear`) and Session Viewer phrase normalizer.

use crate::spec::{CommandOutput, ParamSpec};
use laika_rs::{Geometry, Vector, Xform};
use laika_viewer_doc::{
    CLIPPING_PLANE_NAME, ClipMode, Document, MAX_CLIP_PLANES, clip_plane_from_mode,
    is_clipping_plane_name,
};
use laika_viewer_geometry::Gizmo;
use laika_viewer_model::{EntityId, Error, Result};
use serde_json::{Value, json};

pub const P_CLIP_ADD: &[ParamSpec] = &[
    ParamSpec::opt("mode", "string", "xy | yz | zx | normal | 3point"),
    ParamSpec::req("points", "points", "1..3 world/CPlane points in mm"),
];
pub const P_CLIP_TOGGLE: &[ParamSpec] = &[
    ParamSpec::opt("enabled", "bool", "Enable or disable clipping planes"),
    ParamSpec::opt("fill", "bool", "Enable or disable solid section-cut caps"),
];

pub(crate) fn out(
    id: &str,
    msg: impl Into<String>,
    created: Vec<EntityId>,
    data: Value,
) -> Result<CommandOutput> {
    Ok(CommandOutput {
        command_id: id.to_owned(),
        message: msg.into(),
        created,
        data,
    })
}

pub fn cmd_clip_add(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    if doc.display.clip_count >= MAX_CLIP_PLANES {
        return Err(Error::out_of_bounds(
            "at most 6 clipping planes can be active",
        ));
    }
    let arr = args
        .get("points")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::invalid("missing clipping plane `points`"))?;
    let mut pts = Vec::with_capacity(arr.len().min(4));
    for item in arr.iter().take(4) {
        let v = item
            .as_array()
            .ok_or_else(|| Error::invalid("point must be [x,y,z]"))?;
        if v.len() != 3 {
            return Err(Error::invalid("point must have 3 coordinates"));
        }
        pts.push([
            v[0].as_f64().ok_or_else(|| Error::invalid("bad x"))?,
            v[1].as_f64().ok_or_else(|| Error::invalid("bad y"))?,
            v[2].as_f64().ok_or_else(|| Error::invalid("bad z"))?,
        ]);
    }
    let mode = match args.get("mode").and_then(Value::as_str) {
        Some(w) => ClipMode::parse(w).ok_or_else(|| Error::invalid(format!("bad mode `{w}`")))?,
        None => match pts.len() {
            1 => ClipMode::Xy,
            2 => ClipMode::Normal,
            3 => ClipMode::ThreePoint,
            _ => return Err(Error::invalid("supply 1..3 points for Clipping Plane")),
        },
    };
    let bounds = doc.selection_or_scene_bounds();
    let half = if bounds.is_valid() {
        (bounds.diagonal() * 0.325).max(300.0)
    } else {
        300.0
    };
    let (plane, eq) = clip_plane_from_mode(mode, &pts, half)?;
    let id = doc.add_plane(plane, CLIPPING_PLANE_NAME);
    doc.display.clip_enabled = true;
    doc.selection.select_single(id, None);
    let n = doc.display.clip_count;
    out(
        "clip.add",
        format!("Added Clipping Plane #{} ({n}/6)", id.0),
        vec![id],
        json!({ "id": id.0, "clip_count": n, "plane": eq }),
    )
}

pub fn cmd_clip_flip(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    let sel_clips: Vec<EntityId> = doc
        .selection
        .selected
        .iter()
        .copied()
        .filter(|&id| {
            doc.record(id)
                .is_some_and(|r| is_clipping_plane_name(&r.name))
        })
        .collect();
    let targets: Vec<EntityId> = if sel_clips.is_empty() {
        doc.records
            .iter()
            .filter(|r| is_clipping_plane_name(&r.name))
            .map(|r| r.id)
            .collect()
    } else {
        sel_clips
    };
    if !targets.is_empty() {
        let world_xforms = doc.session.world_xforms();
        let mut flipped = 0_usize;
        for id in targets {
            let Some(rec) = doc.record(id).cloned() else {
                continue;
            };
            let Some(Geometry::Plane(pln)) = doc.session.get_object(&rec.guid).cloned() else {
                continue;
            };
            let xf = world_xforms
                .get(&rec.guid)
                .cloned()
                .unwrap_or_else(Xform::identity);
            let (wo, wx) = (
                xf.transform_point(&pln.origin()),
                xf.transform_vector(&pln.x_axis()),
            );
            let len = (wx[0] * wx[0] + wx[1] * wx[1] + wx[2] * wx[2]).sqrt();
            if len > 1.0e-9 {
                let axis = Vector::new(wx[0] / len, wx[1] / len, wx[2] / len);
                let rot = Xform::rotation(&axis, core::f64::consts::PI, false);
                flipped += doc.transform_entities(&[id], &Gizmo::centred_about(&rot, &wo));
            }
        }
        return out(
            "clip.flip",
            format!("Flipped {flipped} clipping plane(s)"),
            Vec::new(),
            json!({ "flipped": flipped }),
        );
    }
    if doc.display.clip_count == 0 {
        return Err(Error::invalid("no active clipping planes to flip"));
    }
    for pl in doc
        .display
        .clip_planes
        .iter_mut()
        .take(doc.display.clip_count)
    {
        *pl = [-pl[0], -pl[1], -pl[2], -pl[3]];
    }
    doc.bump_revision();
    out(
        "clip.flip",
        "Flipped clipping planes",
        Vec::new(),
        json!({ "flipped": doc.display.clip_count }),
    )
}

pub fn cmd_clip_toggle(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    if let Some(fill) = args.get("fill").and_then(Value::as_bool) {
        doc.display.clip_fill = fill;
    }
    if let Some(en) = args.get("enabled").and_then(Value::as_bool) {
        doc.display.clip_enabled = en;
    } else if args.get("fill").is_none() {
        doc.display.clip_enabled = !doc.display.clip_enabled;
    }
    let s = if doc.display.clip_enabled {
        "On"
    } else {
        "Off"
    };
    out(
        "clip.toggle",
        format!("Clipping Plane {s}"),
        Vec::new(),
        json!({ "enabled": doc.display.clip_enabled, "fill": doc.display.clip_fill }),
    )
}

pub fn cmd_clip_clear(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    let ids: Vec<EntityId> = doc
        .records
        .iter()
        .filter(|r| is_clipping_plane_name(&r.name))
        .map(|r| r.id)
        .collect();
    let removed = doc.delete_entities(&ids);
    doc.display.clip_planes = [[0.0; 4]; MAX_CLIP_PLANES];
    doc.display.clip_count = 0;
    doc.bump_revision();
    out(
        "clip.clear",
        format!("Cleared clipping planes ({removed} removed)"),
        Vec::new(),
        json!({ "removed": removed }),
    )
}

/// Normalize multi-word Session Viewer phrases into canonical `<area>.<thing>` command lines.
pub(crate) fn rewrite_phrase(trimmed: &str) -> Option<String> {
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    let w0 = words.first()?.to_ascii_lowercase();
    let w1 = words.get(1).map(|w| w.to_ascii_lowercase());
    let w2 = words.get(2).map(|w| w.to_ascii_lowercase());
    match (w0.as_str(), w1.as_deref(), w2.as_deref()) {
        ("clipping", Some("plane"), sub) => Some(match sub {
            Some("flip") => "clip.flip".to_owned(),
            Some("clear") => "clip.clear".to_owned(),
            Some("on") => "clip.toggle enabled=true".to_owned(),
            Some("off") => "clip.toggle enabled=false".to_owned(),
            Some("hatch") => "clip.toggle fill=false".to_owned(),
            Some("solid") => "clip.toggle fill=true".to_owned(),
            Some("fill") => match words.get(3).map(|s| s.to_ascii_lowercase()).as_deref() {
                Some("hatch" | "off") => "clip.toggle fill=false".to_owned(),
                _ => "clip.toggle fill=true".to_owned(),
            },
            _ => format!("clip.add {}", words[2..].join(" ")),
        }),
        ("view", Some("outline"), _) => Some(format!("view.outline {}", words[2..].join(" "))),
        ("view", Some("lighting"), _) => Some(format!("view.lighting {}", words[2..].join(" "))),
        ("view", Some("backfaces"), _) => Some(format!("view.backfaces {}", words[2..].join(" "))),
        ("view", Some("show"), Some("edges")) => Some("view.edges true".to_owned()),
        ("view", Some("hide"), Some("edges")) => Some("view.edges false".to_owned()),
        ("view", Some("point"), Some("size")) => {
            Some(format!("view.point_size {}", words[3..].join(" ")))
        }
        ("view", Some("wireframe" | "shaded" | "xray" | "arctic"), _) => {
            Some(format!("view.display_mode {}", words[1]))
        }
        ("view", Some("orthographic" | "ortho"), _) => Some("view.projection true".to_owned()),
        ("view", Some("perspective" | "persp"), _) => Some("view.projection false".to_owned()),
        ("view", Some("isometric" | "iso" | "top" | "front" | "right" | "back" | "left"), _) => {
            Some(format!("view.standard {}", words[1]))
        }
        ("select", Some("all"), _) => Some("select.all".to_owned()),
        ("edge", Some("color"), _) if words.len() == 5 && words[2].parse::<u8>().is_ok() => {
            Some(format!(
                "edit.color edge=true {},{},{}",
                words[2], words[3], words[4]
            ))
        }
        ("edge", Some("color"), _) => {
            Some(format!("edit.color edge=true {}", words[2..].join(" ")))
        }
        ("color", _, _) if words.len() == 4 && words[1].parse::<u8>().is_ok() => {
            Some(format!("edit.color {},{},{}", words[1], words[2], words[3]))
        }
        ("object", Some("alpha"), _) => Some(format!("edit.alpha {}", words[2..].join(" "))),
        _ => None,
    }
}

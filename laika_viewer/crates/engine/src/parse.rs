//! Interactive Command Dock & CLI line parser translating JSON payloads
//! (`solid.box {"dx":120,"dy":240,"dz":600}`), dotted `<area>.<thing>` commands, and
//! Rhino3D single-word CAD shorthand (`arctic`, `box 120 240 600`, `opacity 0.5`, `bbox`).

use crate::registry::{find_command, run_by_id};
use crate::spec::CommandOutput;
use laika_viewer_doc::Document;
use laika_viewer_geometry::{parse_coord, resolve_coord};
use laika_viewer_model::{Error, Result};
use serde_json::{Map, Value, json};

/// Parse and execute a single command line against `doc`.
pub fn run_command_line(doc: &mut Document, raw_line: &str) -> Result<CommandOutput> {
    let trimmed = raw_line.trim();
    if trimmed.is_empty() {
        return Err(Error::invalid("empty command line"));
    }
    let (raw_head, raw_tail) = match trimmed.split_once(char::is_whitespace) {
        Some((head, tail)) => (head.trim(), tail.trim()),
        None => (trimmed, ""),
    };
    let lower_head = raw_head.to_ascii_lowercase();
    if lower_head == "gumball" {
        return run_gumball_shorthand(doc, raw_tail);
    }
    let (id, prefix_arg) = resolve_alias(&lower_head);
    let combined_rest = match (prefix_arg.is_empty(), raw_tail.is_empty()) {
        (true, _) => raw_tail.to_owned(),
        (false, true) => prefix_arg.to_owned(),
        (false, false) => format!("{prefix_arg} {raw_tail}"),
    };
    let rest = combined_rest.trim();

    if rest.starts_with('{') {
        let params: Value = serde_json::from_str(rest)
            .map_err(|e| Error::invalid(format!("invalid JSON arguments: {e}")))?;
        return run_by_id(doc, id, &params);
    }

    let spec = find_command(id)
        .ok_or_else(|| Error::not_found(format!("unknown command `{raw_head}`")))?;
    let tokens: Vec<&str> = rest.split_whitespace().collect();
    let mut map = Map::new();

    // Convenience: `section 420` implies `enabled=true z_mm=420`.
    if id == "view.section_plane" && tokens.len() == 1 && tokens[0].parse::<f64>().is_ok() {
        map.insert("enabled".to_owned(), Value::Bool(true));
        map.insert("z_mm".to_owned(), coerce_token(tokens[0], "f64", doc)?);
        return run_by_id(doc, id, &Value::Object(map));
    }

    let (mut positional_idx, mut tok_idx) = (0_usize, 0_usize);
    while tok_idx < tokens.len() {
        let tok = tokens[tok_idx];
        if let Some((k, v)) = tok.split_once('=') {
            map.insert(k.to_owned(), coerce_token(v, "", doc)?);
            tok_idx += 1;
            continue;
        }
        let is_coord = tok.contains(',') || tok.contains('<');
        while let Some(param) = spec.params.get(positional_idx) {
            let skip_vec3 = !param.required && !is_coord && param.kind == "vec3";
            let skip_f64 = !param.required && is_coord && param.kind == "f64";
            if skip_vec3 || skip_f64 {
                positional_idx += 1;
            } else {
                break;
            }
        }
        if let Some(param) = spec.params.get(positional_idx) {
            if param.kind == "points" {
                let mut pts = Vec::new();
                while tok_idx < tokens.len() && !tokens[tok_idx].contains('=') {
                    pts.push(coerce_token(tokens[tok_idx], "vec3", doc)?);
                    tok_idx += 1;
                }
                map.insert(param.name.to_owned(), Value::Array(pts));
                positional_idx += 1;
                continue;
            }
            map.insert(param.name.to_owned(), coerce_token(tok, param.kind, doc)?);
            positional_idx += 1;
        }
        tok_idx += 1;
    }

    run_by_id(doc, id, &Value::Object(map))
}

fn run_gumball_shorthand(doc: &mut Document, raw_tail: &str) -> Result<CommandOutput> {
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

fn resolve_alias(verb: &str) -> (&str, &'static str) {
    match verb {
        "arctic" => ("view.arctic", ""),
        "shadows" | "shadow" => ("view.shadows", ""),
        "opacity" => ("view.opacity", ""),
        "grid" => ("view.grid", ""),
        "shaded" => ("view.display_mode", "shaded"),
        "shaded_edges" | "shadededges" | "edges" => ("view.display_mode", "shaded_edges"),
        "wireframe" | "wire" => ("view.display_mode", "wireframe"),
        "xray" | "x-ray" => ("view.display_mode", "xray"),
        "fit" | "ze" | "zoomextents" => ("view.fit", ""),
        "iso" | "isometric" => ("view.standard", "iso"),
        "top" => ("view.standard", "top"),
        "front" => ("view.standard", "front"),
        "right" => ("view.standard", "right"),
        "back" | "bottom" => ("view.standard", "back"),
        "left" => ("view.standard", "left"),
        "ortho" | "orthographic" => ("view.projection", "true"),
        "persp" | "perspective" => ("view.projection", "false"),
        "cplane" => ("view.cplane", ""),
        "section" => ("view.section_plane", ""),
        "box" => ("solid.box", ""),
        "cylinder" => ("solid.cylinder", ""),
        "sphere" => ("solid.sphere", ""),
        "cone" => ("solid.cone", ""),
        "torus" => ("solid.torus", ""),
        "block_with_hole" => ("solid.block_with_hole", ""),
        "cut_plane" => ("solid.cut_plane", ""),
        "point" => ("curve.point", ""),
        "line" => ("curve.line", ""),
        "arc" => ("curve.arc", ""),
        "polyline" => ("curve.polyline", ""),
        "circle" => ("curve.circle", ""),
        "extrude" => ("surface.extrude", ""),
        "wave" => ("surface.wave", ""),
        "revolve" => ("surface.revolve", ""),
        "move" => ("transform.move", ""),
        "rotate" => ("transform.rotate", ""),
        "scale" => ("transform.scale", ""),
        "delete" | "del" => ("transform.delete", ""),
        "hide" => ("select.hide", ""),
        "show" => ("select.show", ""),
        "selall" => ("select.all", ""),
        "selnone" => ("select.clear", ""),
        "distance" | "dist" => ("measure.distance", ""),
        "volume" | "vol" => ("measure.volume", ""),
        "boundingbox" | "bbox" => ("measure.bounding_box", ""),
        "undo" => ("doc.undo", ""),
        "redo" => ("doc.redo", ""),
        "clear" => ("doc.clear", ""),
        "demo" => ("doc.demo_scene", ""),
        other => (other, ""),
    }
}

fn coerce_token(tok: &str, kind: &str, doc: &Document) -> Result<Value> {
    if kind == "vec3" || (kind.is_empty() && (tok.contains(',') || tok.contains('<'))) {
        let xyz = resolve_coord(parse_coord(tok)?, &doc.cplane, None)?;
        return Ok(json!([xyz[0], xyz[1], xyz[2]]));
    }
    let low = tok.to_ascii_lowercase();
    if kind == "bool" || matches!(low.as_str(), "true" | "false" | "on" | "off") {
        return match low.as_str() {
            "true" | "on" | "1" => Ok(Value::Bool(true)),
            "false" | "off" | "0" => Ok(Value::Bool(false)),
            _ => Err(Error::invalid(format!("expected boolean, got `{tok}`"))),
        };
    }
    if kind == "u64"
        && let Ok(n) = tok.parse::<u64>()
    {
        return Ok(json!(n));
    }
    if let Ok(f) = tok.parse::<f64>()
        && f.is_finite()
    {
        return Ok(json!(f));
    }
    Ok(Value::String(tok.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_viewer_render::DisplayStyle;

    #[test]
    fn shorthand_arctic_toggle_aliases_and_undo_work_cleanly() {
        let mut doc = Document::new();
        let out = run_command_line(&mut doc, "box 120 240 600").unwrap();
        assert_eq!(out.created.len(), 1);

        // Typing `arctic` toggles Arctic shadows ON/OFF without moving camera or losing selection.
        let cam_before = doc.camera.clone();
        let sel_before = doc.selection.selected.clone();
        let on = run_command_line(&mut doc, "arctic").unwrap();
        assert_eq!(doc.display.style, DisplayStyle::Arctic);
        assert!(on.message.starts_with("Arctic On"));
        assert_eq!(doc.camera, cam_before);
        assert_eq!(doc.selection.selected, sel_before);

        let off = run_command_line(&mut doc, "arctic").unwrap();
        assert_eq!(doc.display.style, DisplayStyle::ShadedEdges);
        assert_eq!(off.message, "Arctic Off");

        run_command_line(&mut doc, "opacity 0.45").unwrap();
        assert!((doc.display.opacity - 0.45).abs() < 1.0e-5);
        let bb = run_command_line(&mut doc, "bbox").unwrap();
        assert!((bb.data["size_mm"][0].as_f64().unwrap() - 120.0).abs() < 1.0e-5);

        run_command_line(&mut doc, "transform.scale 2.0").unwrap();
        let vol = run_command_line(&mut doc, "volume").unwrap();
        assert!((vol.data["volume_m3"].as_f64().unwrap() - 0.01728 * 8.0).abs() < 1.0e-5);
        run_command_line(&mut doc, "hide").unwrap();
        assert!(!doc.records[0].visible);
        run_command_line(&mut doc, "show").unwrap();
        assert!(doc.records[0].visible);

        assert!(run_command_line(&mut doc, "transform.rotate 0,0,0 45").is_err());
        run_command_line(&mut doc, "surface.extrude 0,0,320").unwrap();
        run_command_line(&mut doc, "curve.polyline 0,0,0 200,0,0 200,200,120").unwrap();
        use laika_viewer_geometry::GizmoAlign::{CPlane as GCp, Object as GObj, World as GWld};
        for (cmd, expected) in [("gumball object", GObj), ("gumball cplane", GCp)] {
            run_command_line(&mut doc, cmd).unwrap();
            assert_eq!(doc.gizmo.align, expected);
        }
        run_command_line(&mut doc, "gumball pivot 10,20,30").unwrap();
        assert_eq!(doc.gizmo.custom_pivot_mm, Some([10.0, 20.0, 30.0]));
        run_command_line(&mut doc, "gumball reset").unwrap();
        assert_eq!((doc.gizmo.align, doc.gizmo.custom_pivot_mm), (GWld, None));
        run_command_line(&mut doc, "doc.demo_scene").unwrap();
        assert_eq!(doc.records.len(), 10);
        run_command_line(&mut doc, "undo").unwrap();
        assert_eq!(doc.records.len(), 3);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn demo_scene_and_cut_plane_commands_render_headless_png() {
        use laika_viewer_render::{RenderDevice, encode_rgba_png, render_scene_rgba8};
        use std::path::{Path, PathBuf};

        let mut doc = Document::new();
        run_command_line(&mut doc, "doc.demo_scene").unwrap();
        run_command_line(&mut doc, "layer.create CutSolids").unwrap();
        run_command_line(&mut doc, "solid.box 520,-260,0 180 180 300").unwrap();
        run_command_line(&mut doc, "solid.cut_plane 520,-260,200 0.28,-0.22,-0.93").unwrap();
        run_command_line(&mut doc, "select.clear").unwrap();
        run_command_line(&mut doc, "view.fit").unwrap();
        doc.camera.distance_m *= 1.10;

        let Ok(rd) = RenderDevice::open_headless() else {
            return;
        };
        let (pkt, _, _) = doc.build_scene_packet().unwrap();
        let (bg, st, op) = (
            doc.theme.viewport_bg,
            doc.display.style,
            doc.display.opacity,
        );
        let (cam, cp) = (&doc.camera, &doc.cplane);
        let rgba =
            render_scene_rgba8(&rd, &pkt, cam, cp, 640, 360, bg, st, op, None, None, true).unwrap();
        let out_dir = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"));
        std::fs::create_dir_all(&out_dir).unwrap();
        let png = encode_rgba_png(640, 360, &rgba).unwrap();
        std::fs::write(out_dir.join("tutorial-08-commands.png"), png).unwrap();
    }
}

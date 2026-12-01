//! Interactive Command Dock & CLI line parser translating JSON payloads, dotted
//! `<area>.<thing>` commands, Rhino3D shorthand, and Session Viewer multi-word phrases.

use crate::commands_clip::rewrite_phrase;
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
    let rewritten = rewrite_phrase(trimmed);
    let line = rewritten.as_deref().unwrap_or(trimmed);
    let (raw_head, raw_tail) = match line.split_once(char::is_whitespace) {
        Some((head, tail)) => (head.trim(), tail.trim()),
        None => (line, ""),
    };
    let lower_head = raw_head.to_ascii_lowercase();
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
            let skip_str = !param.required && is_coord && param.kind == "string";
            if skip_vec3 || skip_f64 || skip_str {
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

fn resolve_alias(verb: &str) -> (&str, &'static str) {
    match verb {
        "arctic" => ("view.arctic", ""),
        "outline" | "outlines" => ("view.outline", ""),
        "lighting" => ("view.lighting", ""),
        "backfaces" | "backface" => ("view.backfaces", ""),
        "point_size" | "pointsize" => ("view.point_size", ""),
        "color" | "colour" => ("edit.color", ""),
        "alpha" => ("edit.alpha", ""),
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
        "selnone" | "escape" => ("select.clear", ""),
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
    if kind == "string" {
        return Ok(Value::String(tok.to_owned()));
    }
    if kind == "bool" || ["true", "false", "on", "off"].iter().any(|w| tok.eq_ignore_ascii_case(w)) {
        return match tok.to_ascii_lowercase().as_str() {
            "true" | "on" | "1" => Ok(Value::Bool(true)),
            "false" | "off" | "0" => Ok(Value::Bool(false)),
            _ => Err(Error::invalid(format!("expected boolean, got `{tok}`"))),
        };
    }
    if kind == "u64" && let Ok(n) = tok.parse::<u64>() {
        return Ok(json!(n));
    }
    if let Ok(f) = tok.parse::<f64>() && f.is_finite() {
        return Ok(json!(f));
    }
    Ok(Value::String(tok.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_viewer_render::DisplayStyle;

    #[test]
    fn shorthand_arctic_outline_clipping_and_appearance_commands_work() {
        let mut doc = Document::new();
        assert_eq!(run_command_line(&mut doc, "box 120 240 600").unwrap().created.len(), 1);
        let cam_before = doc.camera.clone();
        assert!(run_command_line(&mut doc, "arctic").unwrap().message.starts_with("Arctic On"));
        assert_eq!((doc.display.style, doc.display.outlines), (DisplayStyle::Arctic, true));
        assert_eq!(doc.camera, cam_before);
        run_command_line(&mut doc, "Outline Off").unwrap();
        assert!(!doc.display.outlines && doc.display.style == DisplayStyle::Arctic);
        run_command_line(&mut doc, "Outline On").unwrap();
        run_command_line(&mut doc, "arctic").unwrap();
        assert_eq!((doc.display.style, doc.display.outlines), (DisplayStyle::ShadedEdges, true));

        run_command_line(&mut doc, "Color #d94f3d").unwrap();
        run_command_line(&mut doc, "Edge Color 20,80,160").unwrap();
        run_command_line(&mut doc, "Alpha 0.4").unwrap();
        assert_eq!(doc.records[0].face_color, Some([217, 79, 61, 255]));
        assert_eq!(doc.records[0].edge_color, Some([20, 80, 160, 255]));
        assert!(doc.build_scene_packet().unwrap().0.has_translucent);

        run_command_line(&mut doc, "Clipping Plane XY 0,0,300").unwrap();
        assert_eq!(doc.display.clip_count, 1);
        run_command_line(&mut doc, "Clipping Plane Flip").unwrap();
        assert!((doc.display.clip_planes[0][2] - 1.0).abs() < 1.0e-6);
        run_command_line(&mut doc, "Clipping Plane Clear").unwrap();
        assert_eq!(doc.display.clip_count, 0);

        for c in ["View Backfaces On", "View Lighting Off", "View Hide Edges", "View Point Size 3.5"] {
            run_command_line(&mut doc, c).unwrap();
        }
        assert!(doc.display.backfaces && !doc.display.lighting && !doc.display.show_edges);
        assert!((doc.display.point_size - 3.5).abs() < 1.0e-5);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn demo_scene_and_cut_plane_commands_render_headless_png() {
        use laika_viewer_render::{RenderDevice, encode_rgba_png, render_scene_rgba8};
        use std::path::{Path, PathBuf};

        let mut doc = Document::new();
        for cmd in [
            "doc.demo_scene",
            "layer.create CutSolids",
            "solid.box 520,-260,0 180 180 300",
            "solid.cut_plane 520,-260,200 0.28,-0.22,-0.93",
            "select.clear",
            "view.fit",
        ] {
            run_command_line(&mut doc, cmd).unwrap();
        }
        doc.camera.distance_m *= 1.10;
        let Ok(rd) = RenderDevice::open_headless() else { return };
        let (pkt, _, _) = doc.build_scene_packet().unwrap();
        let rgba = render_scene_rgba8(
            &rd, &pkt, &doc.camera, &doc.cplane, 640, 360,
            doc.theme.viewport_bg, doc.display.style, doc.display.opacity, None, None, true,
        ).unwrap();
        let out_dir = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"));
        std::fs::create_dir_all(&out_dir).unwrap();
        std::fs::write(out_dir.join("tutorial-08-commands.png"), encode_rgba_png(640, 360, &rgba).unwrap()).unwrap();
    }
}

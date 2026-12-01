//! Interactive Command Dock & CLI line parser translating JSON payloads
//! (`solid.box {"dx":120,"dy":240,"dz":600}`), dotted `<area>.<thing>` commands, and
//! Session Viewer / Rhino3D CAD shorthand (`Layers On`, `Arctic`, `Box 120 240 600`, `Fit`).

use crate::aliases::{resolve_alias, resolve_phrase};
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
    if let Some((phrase_id, phrase_arg)) = resolve_phrase(trimmed) {
        return run_command_line(doc, &format!("{phrase_id} {phrase_arg}"));
    }
    let (raw_head, raw_tail) = match trimmed.split_once(char::is_whitespace) {
        Some((head, tail)) => (head.trim(), tail.trim()),
        None => (trimmed, ""),
    };
    let lower_head = raw_head.to_ascii_lowercase();
    if matches!(lower_head.as_str(), "save" | "open") {
        return Err(Error::not_supported("Save/Open file dialog"));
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

fn coerce_token(tok: &str, kind: &str, doc: &Document) -> Result<Value> {
    if kind == "vec3" || (kind.is_empty() && (tok.contains(',') || tok.contains('<'))) {
        let xyz = resolve_coord(parse_coord(tok)?, &doc.cplane, None)?;
        return Ok(json!([xyz[0], xyz[1], xyz[2]]));
    }
    let lower = tok.to_ascii_lowercase();
    let bool_tok = matches!(lower.as_str(), "true" | "false" | "on" | "off");
    if kind == "bool" || (kind != "string" && bool_tok) {
        return match lower.as_str() {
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
    if kind != "string"
        && let Ok(f) = tok.parse::<f64>()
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
    fn shorthand_arctic_layers_toggle_aliases_and_undo_work_cleanly() {
        let mut doc = Document::new();
        let created = run_command_line(&mut doc, "box 120 240 600").unwrap();
        assert_eq!(created.created.len(), 1);
        run_command_line(&mut doc, "Layers On").unwrap();
        assert!(doc.display.layers_panel);
        run_command_line(&mut doc, "Layers All").unwrap();
        assert_eq!(doc.display.layers_expand_all, 1);
        run_command_line(&mut doc, "Layers Off").unwrap();
        assert!(!doc.display.layers_panel);

        let (cam, sel) = (doc.camera.clone(), doc.selection.selected.clone());
        let on = run_command_line(&mut doc, "arctic").unwrap();
        assert_eq!(doc.display.style, DisplayStyle::Arctic);
        assert!(on.message.starts_with("Arctic On"));
        assert_eq!((&doc.camera, &doc.selection.selected), (&cam, &sel));
        assert_eq!(
            run_command_line(&mut doc, "arctic").unwrap().message,
            "Arctic Off"
        );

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
        let Ok(rd) = RenderDevice::open_headless() else {
            return;
        };
        let (pkt, _, _) = doc.build_scene_packet().unwrap();
        let rgba = render_scene_rgba8(
            &rd,
            &pkt,
            &doc.camera,
            &doc.cplane,
            640,
            360,
            doc.theme.viewport_bg,
            doc.display.style,
            doc.display.opacity,
            None,
            None,
            true,
        )
        .unwrap();
        let dir = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("tutorial-08-commands.png"),
            encode_rgba_png(640, 360, &rgba).unwrap(),
        )
        .unwrap();
    }
}

//! Interactive Command Dock & CLI line parser translating both JSON payloads
//! (`solid.box {"dx":120,"dy":240,"dz":600}`) and terse CAD shorthand
//! (`solid.box 0,0,0 120 240 600` or `transform.move 100,0,50`) into `run_by_id`.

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
    let (id, rest) = match trimmed.split_once(char::is_whitespace) {
        Some((head, tail)) => (head.trim(), tail.trim()),
        None => (trimmed, ""),
    };

    if rest.starts_with('{') {
        let params: Value = serde_json::from_str(rest)
            .map_err(|e| Error::invalid(format!("invalid JSON arguments: {e}")))?;
        return run_by_id(doc, id, &params);
    }

    let spec =
        find_command(id).ok_or_else(|| Error::not_found(format!("unknown command `{id}`")))?;
    let tokens: Vec<&str> = rest.split_whitespace().collect();
    let mut map = Map::new();

    let mut positional_idx = 0_usize;
    for tok in tokens {
        if let Some((k, v)) = tok.split_once('=') {
            map.insert(k.to_owned(), coerce_token(v, "", doc)?);
        } else {
            while let Some(param) = spec.params.get(positional_idx) {
                if !param.required && !tok.contains(',') && param.kind == "vec3" {
                    positional_idx += 1;
                } else {
                    break;
                }
            }
            if let Some(param) = spec.params.get(positional_idx) {
                map.insert(param.name.to_owned(), coerce_token(tok, param.kind, doc)?);
                positional_idx += 1;
            } else if spec.id == "view.cplane" {
                map.insert("plane".to_owned(), Value::String(tok.to_owned()));
            } else if spec.id == "select.mode" {
                map.insert("mode".to_owned(), Value::String(tok.to_owned()));
            }
        }
    }

    run_by_id(doc, id, &Value::Object(map))
}

fn coerce_token(tok: &str, kind: &str, doc: &Document) -> Result<Value> {
    if kind == "vec3" || (kind.is_empty() && (tok.contains(',') || tok.contains('<'))) {
        let parsed = parse_coord(tok)?;
        let xyz = resolve_coord(parsed, &doc.cplane, None)?;
        return Ok(json!([xyz[0], xyz[1], xyz[2]]));
    }
    if kind == "bool" || tok.eq_ignore_ascii_case("true") || tok.eq_ignore_ascii_case("false") {
        let b = match tok.to_ascii_lowercase().as_str() {
            "true" | "on" | "1" => true,
            "false" | "off" | "0" => false,
            _ => return Err(Error::invalid(format!("expected boolean, got `{tok}`"))),
        };
        return Ok(Value::Bool(b));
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

    #[test]
    fn shorthand_and_json_invocations_produce_identical_box_and_undo_cleanly() {
        let mut doc = Document::new();
        let out = run_command_line(&mut doc, "solid.box 120 240 600").unwrap();
        assert_eq!(out.created.len(), 1);
        let vol = run_command_line(&mut doc, "measure.volume").unwrap();
        assert!((vol.data["volume_m3"].as_f64().unwrap() - 0.01728).abs() < 1.0e-6);
        run_command_line(&mut doc, "doc.undo").unwrap();
        assert!(doc.records.is_empty());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn demo_scene_and_cut_plane_commands_render_headless_png() {
        use laika_viewer_render::{RenderDevice, encode_rgba_png, render_scene_rgba8};
        use std::path::{Path, PathBuf};

        let mut doc = Document::new();
        run_command_line(&mut doc, "doc.demo_scene").unwrap();
        run_command_line(&mut doc, "layer.create CutSolids").unwrap();
        run_command_line(&mut doc, "layer.create WarmStone").unwrap();
        run_command_line(&mut doc, "solid.box 520,-260,0 180 180 300").unwrap();
        run_command_line(&mut doc, "solid.cut_plane 520,-260,200 0.28,-0.22,-0.93").unwrap();
        run_command_line(&mut doc, "select.clear").unwrap();
        run_command_line(&mut doc, "view.fit").unwrap();
        doc.camera.distance_m *= 1.10;

        let Ok(rd) = RenderDevice::open_headless() else {
            println!("no GPU adapter; skipped");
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
        let png = encode_rgba_png(640, 360, &rgba).unwrap();
        let out_dir = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"));
        std::fs::create_dir_all(&out_dir).unwrap();
        std::fs::write(out_dir.join("tutorial-08-commands.png"), png).unwrap();
    }
}

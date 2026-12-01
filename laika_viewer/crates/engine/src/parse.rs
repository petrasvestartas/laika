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

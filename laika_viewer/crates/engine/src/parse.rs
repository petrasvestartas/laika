//! Interactive Command Dock & CLI line parser translating JSON payloads
//! (`solid.box {"dx":120,"dy":240,"dz":600}`), dotted `<area>.<thing>` commands, and
//! multi-word Session Viewer / Rhino3D grammar (`Nurbs Surface Loft`, `Clipping Plane`, ...).

use crate::aliases::resolve_command_head;
use crate::commands_clip::rewrite_phrase;
use crate::commands_gumball::run_gumball_shorthand;
use crate::registry::{find_command, run_by_id};
use crate::spec::CommandOutput;
use laika_viewer_doc::{ClipMode, Document};
use laika_viewer_geometry::{parse_coord, resolve_coord};
use laika_viewer_model::{Error, Result};
use serde_json::{Map, Value, json};

/// Parse and execute a single command line against `doc`.
pub fn run_command_line(doc: &mut Document, raw_line: &str) -> Result<CommandOutput> {
    if raw_line.len() > 65_536 {
        return Err(Error::out_of_bounds("command line exceeds 64 KiB"));
    }
    let trimmed = raw_line.trim();
    if trimmed.is_empty() {
        return Err(Error::invalid("empty command line"));
    }
    if let Some(rewritten) = rewrite_phrase(trimmed) {
        return run_command_line(doc, &rewritten);
    }
    let (raw_head, raw_tail) = trimmed
        .split_once(char::is_whitespace)
        .map_or((trimmed, ""), |(h, t)| (h.trim(), t.trim()));
    if raw_head.eq_ignore_ascii_case("gumball") {
        return run_gumball_shorthand(doc, raw_tail);
    }

    let (id, combined_rest) = resolve_command_head(trimmed);
    let rest = combined_rest.trim();

    if rest.starts_with('{') {
        let params: Value = serde_json::from_str(rest)
            .map_err(|e| Error::invalid(format!("invalid JSON arguments: {e}")))?;
        return run_by_id(doc, id, &params);
    }

    let spec =
        find_command(id).ok_or_else(|| Error::not_found(format!("unknown command `{id}`")))?;
    let tokens: Vec<&str> = rest.split_whitespace().collect();
    let mut map = Map::new();

    if id == "view.section_plane" && apply_section_shorthand(&tokens, doc, &mut map)? {
        return run_by_id(doc, id, &Value::Object(map));
    }
    if id == "edit.extend"
        && tokens.len() == 2
        && let (Ok(a), Ok(b)) = (tokens[0].parse::<f64>(), tokens[1].parse::<f64>())
    {
        map.insert("t0".to_owned(), coerce_f64(a, "t0")?);
        map.insert("t1".to_owned(), coerce_f64(b, "t1")?);
        return run_by_id(doc, id, &Value::Object(map));
    }

    let has_mesh_opt = spec.params.iter().any(|p| p.name == "mesh");
    let (mut positional_idx, mut tok_idx) = (0_usize, 0_usize);
    while tok_idx < tokens.len() {
        let tok = tokens[tok_idx];
        if let Some((k, v)) = tok.split_once('=')
            && spec.params.iter().any(|p| p.name == k)
        {
            map.insert(k.to_owned(), coerce_token(v, "", doc)?);
            tok_idx += 1;
            continue;
        }
        let is_coord = tok.contains(',') || tok.contains('<');
        while let Some(param) = spec.params.get(positional_idx) {
            let skip_vec3 = !param.required && !is_coord && param.kind == "vec3";
            let skip_f64 = !param.required && param.kind == "f64" && tok.parse::<f64>().is_err();
            let skip_bool = !param.required && param.kind == "bool" && !is_bool_word(tok);
            let skip_mode =
                id == "clip.add" && param.name == "mode" && ClipMode::parse(tok).is_none();
            if skip_vec3 || skip_f64 || skip_bool || skip_mode {
                positional_idx += 1;
            } else {
                break;
            }
        }
        if spec
            .params
            .get(positional_idx)
            .is_some_and(|p| p.kind == "rest")
        {
            map.insert(
                spec.params[positional_idx].name.to_owned(),
                Value::String(tokens[tok_idx..].join(" ")),
            );
            break;
        }
        if let Some((k, v)) = tok.split_once('=') {
            map.insert(k.to_owned(), coerce_token(v, "", doc)?);
            tok_idx += 1;
            continue;
        }
        if has_mesh_opt && (tok.eq_ignore_ascii_case("mesh") || tok.eq_ignore_ascii_case("brep")) {
            map.insert(
                "mesh".to_owned(),
                Value::Bool(tok.eq_ignore_ascii_case("mesh")),
            );
            tok_idx += 1;
            continue;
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
            if param.kind == "vec3"
                && !is_coord
                && tok_idx + 3 <= tokens.len()
                && let (Ok(dx), Ok(dy), Ok(dz)) = (
                    tokens[tok_idx].parse::<f64>(),
                    tokens[tok_idx + 1].parse::<f64>(),
                    tokens[tok_idx + 2].parse::<f64>(),
                )
            {
                map.insert(
                    param.name.to_owned(),
                    json!([
                        coerce_f64(dx, "x")?,
                        coerce_f64(dy, "y")?,
                        coerce_f64(dz, "z")?
                    ]),
                );
                positional_idx += 1;
                tok_idx += 3;
                continue;
            }
            map.insert(param.name.to_owned(), coerce_token(tok, param.kind, doc)?);
            positional_idx += 1;
        }
        tok_idx += 1;
    }

    run_by_id(doc, id, &Value::Object(map))
}

fn apply_section_shorthand(
    tokens: &[&str],
    doc: &Document,
    map: &mut Map<String, Value>,
) -> Result<bool> {
    if tokens.len() == 1 && tokens[0].parse::<f64>().is_ok() {
        map.insert("enabled".to_owned(), Value::Bool(true));
        map.insert("z_mm".to_owned(), coerce_token(tokens[0], "f64", doc)?);
        return Ok(true);
    }
    if tokens.len() == 2 && tokens[0].eq_ignore_ascii_case("xy") {
        let xyz = resolve_coord(parse_coord(tokens[1])?, &doc.cplane, None)?;
        map.insert("enabled".to_owned(), Value::Bool(true));
        map.insert("z_mm".to_owned(), json!(xyz[2]));
        return Ok(true);
    }
    Ok(false)
}

fn is_bool_word(tok: &str) -> bool {
    matches!(
        tok.to_ascii_lowercase().as_str(),
        "true" | "false" | "on" | "off"
    )
}

fn coerce_f64(v: f64, label: &str) -> Result<Value> {
    if !v.is_finite() {
        return Err(Error::invalid(format!("non-finite number for `{label}`")));
    }
    Ok(json!(v))
}

fn coerce_token(tok: &str, kind: &str, doc: &Document) -> Result<Value> {
    if kind == "vec3" || (kind.is_empty() && (tok.contains(',') || tok.contains('<'))) {
        let xyz = resolve_coord(parse_coord(tok)?, &doc.cplane, None)?;
        return Ok(json!([xyz[0], xyz[1], xyz[2]]));
    }
    if kind == "bool" || (kind != "string" && is_bool_word(tok)) {
        let b = matches!(tok.to_ascii_lowercase().as_str(), "true" | "on" | "1");
        return Ok(Value::Bool(b));
    }
    if kind == "u64"
        && let Ok(n) = tok.parse::<u64>()
    {
        return Ok(json!(n));
    }
    if kind != "string"
        && let Ok(f) = tok.parse::<f64>()
    {
        return coerce_f64(f, tok);
    }
    Ok(Value::String(tok.to_owned()))
}

//! YAML scalar/sequence helpers, `Pos` & `CameraSpec` readers, and chapter `image:` discovery.

use crate::deck_types::{CameraSpec, Pos, Scalar};
use serde_yaml_ng::{Mapping, Value};

pub(crate) fn err<T>(at: &str, msg: impl core::fmt::Display) -> Result<T, String> {
    Err(format!("{at}: {msg}"))
}

pub(crate) fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(num_text(n.as_f64().unwrap_or(0.0))),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// Format a numeric matrix entry: integers bare, otherwise up to three decimals trimmed of trailing zeros.
pub fn num_text(x: f64) -> String {
    if (x - x.round()).abs() < 1e-9 {
        return format!("{}", x.round() as i64);
    }
    let mut s = format!("{x:.3}");
    while s.ends_with('0') {
        s.pop();
    }
    s
}

pub(crate) fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

pub(crate) fn get<'a>(m: &'a Mapping, key: &str) -> Option<&'a Value> {
    m.get(Value::String(key.into()))
}

pub(crate) fn get_text(m: &Mapping, key: &str) -> Option<String> {
    let value = get(m, key)?;
    text(value)
}

pub(crate) fn get_num(m: &Mapping, key: &str) -> Option<f64> {
    let value = get(m, key)?;
    num(value)
}

pub(crate) fn get_bool(m: &Mapping, key: &str) -> Option<bool> {
    let value = get(m, key)?;
    value.as_bool()
}

pub(crate) fn get_pair(m: &Mapping, key: &str) -> Option<[f64; 2]> {
    let value = get(m, key)?;
    pair(value)
}

/// The items under `key`; a missing key is an empty list.
pub(crate) fn get_list(m: &Mapping, key: &str) -> Vec<Value> {
    match get(m, key) {
        Some(value) => list(value),
        None => Vec::new(),
    }
}

/// The texts under `key`; a missing key is an empty list.
pub(crate) fn get_strings(m: &Mapping, key: &str) -> Vec<String> {
    match get(m, key) {
        Some(value) => strings(value),
        None => Vec::new(),
    }
}

/// The text under `key`, or an error that names the missing key.
pub(crate) fn need_text(m: &Mapping, key: &str, at: &str) -> Result<String, String> {
    match get_text(m, key) {
        Some(found) => Ok(found),
        None => err(at, format!("needs `{key}`")),
    }
}

/// The first of `keys` that the map holds, with its value.
pub(crate) fn first_key<'a>(
    m: &'a Mapping,
    keys: &[&'static str],
) -> Option<(&'static str, &'a Value)> {
    for &key in keys {
        if let Some(value) = get(m, key) {
            return Some((key, value));
        }
    }
    None
}

pub(crate) fn list(v: &Value) -> Vec<Value> {
    match v {
        Value::Sequence(s) => s.clone(),
        Value::Null => Vec::new(),
        other => vec![other.clone()],
    }
}

pub(crate) fn strings(v: &Value) -> Vec<String> {
    list(v).iter().filter_map(text).collect()
}

/// Parse a 3D position: named point, `[x, y, z]`, or expression string.
pub fn pos(v: &Value, at: &str) -> Result<Pos, String> {
    match v {
        Value::String(s) => {
            let s = s.trim();
            if s.chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
                && !s.is_empty()
            {
                Ok(Pos::Name(s.to_owned()))
            } else {
                Ok(Pos::Expr(s.to_owned()))
            }
        }
        Value::Sequence(s) if s.len() == 3 => {
            let mut out = [Scalar::N(0.0), Scalar::N(0.0), Scalar::N(0.0)];
            for (i, c) in s.iter().enumerate() {
                out[i] = match c {
                    Value::Number(n) => Scalar::N(n.as_f64().unwrap_or(0.0)),
                    Value::String(e) => Scalar::E(e.clone()),
                    _ => return err(at, "a coordinate must be a number or an expression"),
                };
            }
            Ok(Pos::Abs(out))
        }
        _ => err(at, "a position is a point name, [x, y, z] or an expression"),
    }
}

pub(crate) fn pair(v: &Value) -> Option<[f64; 2]> {
    match v {
        Value::Sequence(s) if s.len() == 2 => Some([num(&s[0])?, num(&s[1])?]),
        _ => None,
    }
}

pub(crate) fn triple(v: &Value) -> Option<[f64; 3]> {
    match v {
        Value::Sequence(s) if s.len() == 3 => Some([num(&s[0])?, num(&s[1])?, num(&s[2])?]),
        _ => None,
    }
}

pub(crate) fn camera(v: &Value, at: &str) -> Result<CameraSpec, String> {
    let mut c = CameraSpec::default();
    let Value::Mapping(m) = v else {
        if let Some(view) = text(v) {
            c.view = Some(view);
            return Ok(c);
        }
        return err(at, "camera is a map or a view name");
    };
    c.yaw = get_num(m, "yaw");
    c.pitch = get_num(m, "pitch");
    c.zoom = get_num(m, "zoom");
    c.view = get_text(m, "view");
    if let Some(p) = get(m, "center") {
        c.center = Some(pos(p, at)?);
    }
    if let Some(f) = get(m, "fit") {
        for p in list(f) {
            c.fit.push(pos(&p, at)?);
        }
    }
    Ok(c)
}

pub(crate) fn mapping(v: Option<&Value>) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    if let Some(Value::Mapping(m)) = v {
        for (key, value) in m {
            if let (Some(key), Some(value)) = (text(key), text(value)) {
                pairs.push((key, value));
            }
        }
    }
    pairs
}

pub(crate) fn written(p: &Pos) -> String {
    let scalar = |c: &Scalar| match c {
        Scalar::N(n) => n.to_string(),
        Scalar::E(e) => e.clone(),
    };
    match p {
        Pos::Name(name) => name.clone(),
        Pos::Expr(e) => format!("({e})"),
        Pos::Abs(c) => format!("[{}, {}, {}]", scalar(&c[0]), scalar(&c[1]), scalar(&c[2])),
    }
}

pub(crate) fn looks(key: &Value, value: &Value) -> bool {
    match key.as_str() {
        Some("id" | "align" | "size" | "gap") => true,
        Some("color") => !value.is_mapping(),
        _ => false,
    }
}

/// Collect relative picture paths referenced by `image:` in a chapter YAML string.
pub fn pictures(src: &str) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Mapping(m) => {
                for (k, v) in m {
                    let file = match v {
                        Value::Mapping(im) => get_text(im, "src"),
                        other => text(other),
                    };
                    match (k.as_str(), file) {
                        (Some("image"), Some(file)) if !out.contains(&file) => out.push(file),
                        _ => walk(v, out),
                    }
                }
            }
            Value::Sequence(items) => {
                for item in items {
                    walk(item, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    if let Ok(v) = serde_yaml_ng::from_str::<Value>(src) {
        walk(&v, &mut out);
    }
    out
}

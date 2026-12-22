//! YAML `ObjSpec`, `Content`, `row`, and `eq`/`then` content parsers.

use crate::deck_matrix_flat::{flat, matrix};
use crate::deck_net::Cx;
use crate::deck_types::{Content, ObjSpec, PINNED, RowItem, plain};
use crate::deck_values::{
    err, first_key, get, get_bool, get_num, get_pair, get_text, list, looks, pos, text, written,
};
use serde_yaml_ng::{Mapping, Value};

pub(crate) const TYPES: [&str; 14] = [
    "point", "line", "arrow", "polyline", "polygon", "cuboid", "drawing", "label", "tex", "text",
    "code", "image", "matrix", "row",
];

pub(crate) fn content(m: &Mapping, at: &str, cx: &Cx) -> Result<Content, String> {
    for key in TYPES {
        let Some(v) = get(m, key) else { continue };
        let at = &format!("{at} {key}");
        return match key {
            "point" => Ok(Content::Point(pos(v, at)?)),
            "line" | "arrow" => {
                let pts = list(v);
                if pts.len() != 2 {
                    return err(at, "a line needs two positions");
                }
                Ok(Content::Line {
                    a: pos(&pts[0], at)?,
                    b: pos(&pts[1], at)?,
                    arrow: key == "arrow",
                })
            }
            "polyline" | "polygon" => {
                let mut pts = Vec::new();
                for point in list(v) {
                    pts.push(pos(&point, at)?);
                }
                Ok(Content::Polyline {
                    pts,
                    closed: key == "polygon",
                })
            }
            "drawing" => flat(v, at),
            "cuboid" => {
                let pts = list(v);
                if pts.len() != 2 {
                    return err(at, "a cuboid needs two opposite corners");
                }
                Ok(Content::Cuboid {
                    a: pos(&pts[0], at)?,
                    b: pos(&pts[1], at)?,
                })
            }
            "label" => {
                let Some(tex) = get_text(m, "tex") else {
                    return err(at, "a label needs `tex`");
                };
                Ok(Content::Label {
                    at: pos(v, at)?,
                    tex,
                })
            }
            "tex" => Ok(Content::Tex(text(v).unwrap_or_default())),
            "text" => Ok(Content::Text(text(v).unwrap_or_default())),
            "code" => Ok(Content::Code(text(v).unwrap_or_default())),
            "image" => {
                let (src, height) = match v {
                    Value::Mapping(im) => (get_text(im, "src"), get_num(im, "height")),
                    other => (text(other), None),
                };
                Ok(Content::Image {
                    src: src.unwrap_or_default(),
                    height: height.unwrap_or(7.0) as f32,
                })
            }
            "matrix" => Ok(Content::Matrix(matrix(v, at, cx)?)),
            _ => {
                let mut items = Vec::new();
                for (i, item) in list(v).iter().enumerate() {
                    let at = &format!("{at}[{i}]");
                    items.push(match item {
                        Value::Mapping(im) => RowItem {
                            id: get_text(im, "id"),
                            content: content(im, at, cx)?,
                            color: get_text(im, "color"),
                            width: get_num(im, "width"),
                        },
                        other => RowItem {
                            id: None,
                            content: Content::Tex(text(other).unwrap_or_default()),
                            color: None,
                            width: None,
                        },
                    });
                }
                Ok(Content::Row(items))
            }
        };
    }
    err(at, format!("an object needs one of {}", TYPES.join(", ")))
}

/// The matrix as numbers, or `None` when any entry is not a plain number.
fn numeric_rows(rows: &[Vec<String>]) -> Option<Vec<Vec<f64>>> {
    let mut table = Vec::new();
    for row in rows {
        let mut numbers = Vec::new();
        for entry in row {
            let ascii = entry.replace('−', "-");
            let number: f64 = ascii.trim().parse().ok()?;
            numbers.push(number);
        }
        table.push(numbers);
    }
    Some(table)
}

pub(crate) fn object(v: &Value, at: &str, cx: &mut Cx) -> Result<ObjSpec, String> {
    let Value::Mapping(m) = v else {
        if let Some(t) = text(v) {
            return Ok(plain(cx.auto(), Content::Tex(t)));
        }
        return err(at, "an object is a map");
    };
    let label_val = get(m, "label");
    let pinned = label_val.is_some() && get(m, "image").is_some();
    let has_geometry = first_key(m, &TYPES[..6]).is_some();
    let has_tex = get(m, "tex").is_some();
    let is_label = pinned || (label_val.is_some() && has_tex && !has_geometry);
    let content = if let Some(lv) = label_val
        && pinned
    {
        let height = get_num(m, "height").unwrap_or(7.0);
        let file = get_text(m, "image").unwrap_or_default();
        Content::Label {
            at: pos(lv, at)?,
            tex: format!("{PINNED}{file}:{height}"),
        }
    } else if let Some(lv) = label_val
        && is_label
    {
        Content::Label {
            at: pos(lv, at)?,
            tex: get_text(m, "tex").unwrap_or_default(),
        }
    } else {
        content(m, at, cx)?
    };
    // Without an `id`, a matrix lends its own name; anything else gets a generated one.
    let mut id = get_text(m, "id");
    if id.is_none() {
        id = match get(m, "matrix") {
            Some(Value::String(name)) => Some(name.clone()),
            Some(Value::Mapping(mm)) => {
                let name = get(mm, "id").or(get(mm, "of"));
                name.and_then(text)
            }
            _ => None,
        };
    }
    let id = match id {
        Some(id) => id,
        None => cx.auto(),
    };
    if let Content::Line { a, b, .. } = &content {
        cx.ends.insert(id.clone(), (written(a), written(b)));
    }
    if let Content::Matrix(spec) = &content
        && let Some(rows) = numeric_rows(&spec.rows)
    {
        cx.tables.insert(id.clone(), rows);
    }
    let label = if is_label { None } else { get_text(m, "label") };
    Ok(ObjSpec {
        id,
        content,
        color: get_text(m, "color"),
        size: get_num(m, "size"),
        width: get_num(m, "width"),
        dash: get_bool(m, "dash").unwrap_or(false),
        align: get_text(m, "align"),
        at: get_pair(m, "at"),
        anim: get_text(m, "anim"),
        label,
        label_color: get_text(m, "labelcolor"),
        dir: get_pair(m, "dir"),
        lag: get_num(m, "lag"),
        gap: get_num(m, "gap"),
        panel: get_text(m, "panel"),
        opacity: get_num(m, "opacity"),
    })
}

pub(crate) fn object_with_options(
    v: &Value,
    options: &Mapping,
    at: &str,
    cx: &mut Cx,
) -> Result<ObjSpec, String> {
    let Value::Mapping(nested) = v else {
        return object(v, at, cx);
    };
    let mut merged = nested.clone();
    for (key, value) in options {
        if looks(key, value) {
            merged.insert(key.clone(), value.clone());
        }
    }
    object(&Value::Mapping(merged), at, cx)
}

pub(crate) fn equation(v: &Value, at: &str, cx: &mut Cx) -> Result<ObjSpec, String> {
    let mut o = match v {
        Value::Mapping(m) => {
            if let Some(eq) = get(m, "eq").or_else(|| get(m, "then")) {
                if eq.is_mapping() {
                    object_with_options(eq, m, at, cx)?
                } else {
                    let mut normalized = m.clone();
                    normalized.insert(Value::String("tex".into()), eq.clone());
                    object(&Value::Mapping(normalized), at, cx)?
                }
            } else {
                object(v, at, cx)?
            }
        }
        _ => plain(cx.auto(), Content::Tex(text(v).unwrap_or_default())),
    };
    if o.id.starts_with("_auto") {
        o.id = o.id.replace("_auto", "eq");
    }
    if o.align.is_none() {
        o.align = Some("=".into());
    }
    Ok(o)
}

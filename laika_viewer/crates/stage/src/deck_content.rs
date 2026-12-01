//! YAML `ObjSpec`, `Content`, `row`, and `eq`/`then` content parsers.

use crate::deck_matrix_flat::{flat, matrix};
use crate::deck_net::Cx;
use crate::deck_types::{Content, ObjSpec, PINNED, RowItem, plain};
use crate::deck_values::{err, get, list, looks, num, pair, pos, text, written};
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
            "polyline" | "polygon" => Ok(Content::Polyline {
                pts: list(v)
                    .iter()
                    .map(|p| pos(p, at))
                    .collect::<Result<_, _>>()?,
                closed: key == "polygon",
            }),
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
                let tex = get(m, "tex")
                    .and_then(text)
                    .ok_or_else(|| format!("{at}: a label needs `tex`"))?;
                Ok(Content::Label {
                    at: pos(v, at)?,
                    tex,
                })
            }
            "tex" => Ok(Content::Tex(text(v).unwrap_or_default())),
            "text" => Ok(Content::Text(text(v).unwrap_or_default())),
            "code" => Ok(Content::Code(text(v).unwrap_or_default())),
            "image" => Ok(match v {
                Value::Mapping(im) => Content::Image {
                    src: get(im, "src").and_then(text).unwrap_or_default(),
                    height: get(im, "height").and_then(num).unwrap_or(7.0) as f32,
                },
                other => Content::Image {
                    src: text(other).unwrap_or_default(),
                    height: 7.0,
                },
            }),
            "matrix" => Ok(Content::Matrix(matrix(v, at, cx)?)),
            _ => {
                let mut items = Vec::new();
                for (i, item) in list(v).iter().enumerate() {
                    let at = &format!("{at}[{i}]");
                    items.push(match item {
                        Value::Mapping(im) => RowItem {
                            id: get(im, "id").and_then(text),
                            content: content(im, at, cx)?,
                            color: get(im, "color").and_then(text),
                            width: get(im, "width").and_then(num),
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

pub(crate) fn object(v: &Value, at: &str, cx: &mut Cx) -> Result<ObjSpec, String> {
    let Value::Mapping(m) = v else {
        if let Some(t) = text(v) {
            return Ok(plain(cx.auto(), Content::Tex(t)));
        }
        return err(at, "an object is a map");
    };
    let label_val = get(m, "label");
    let pinned = label_val.is_some() && get(m, "image").is_some();
    let is_label = pinned
        || label_val.is_some()
            && get(m, "tex").is_some()
            && TYPES[..6].iter().all(|k| get(m, k).is_none());
    let content = if let (true, Some(lv)) = (pinned, label_val) {
        let height = get(m, "height").and_then(num).unwrap_or(7.0);
        let file = get(m, "image").and_then(text).unwrap_or_default();
        Content::Label {
            at: pos(lv, at)?,
            tex: format!("{PINNED}{file}:{height}"),
        }
    } else if let (true, Some(lv)) = (is_label, label_val) {
        Content::Label {
            at: pos(lv, at)?,
            tex: get(m, "tex").and_then(text).unwrap_or_default(),
        }
    } else {
        content(m, at, cx)?
    };
    let id = match (get(m, "id").and_then(text), get(m, "matrix")) {
        (Some(id), _) => id,
        (None, Some(Value::String(name))) => name.clone(),
        (None, Some(Value::Mapping(mm))) => get(mm, "id")
            .or(get(mm, "of"))
            .and_then(text)
            .unwrap_or_else(|| cx.auto()),
        _ => cx.auto(),
    };
    if let Content::Line { a, b, .. } = &content {
        cx.ends.insert(id.clone(), (written(a), written(b)));
    }
    if let Content::Matrix(spec) = &content {
        let number = |entry: &String| entry.replace('−', "-").trim().parse::<f64>().ok();
        if let Some(rows) = spec
            .rows
            .iter()
            .map(|row| row.iter().map(number).collect())
            .collect::<Option<Vec<Vec<f64>>>>()
        {
            cx.tables.insert(id.clone(), rows);
        }
    }
    Ok(ObjSpec {
        id,
        content,
        color: get(m, "color").and_then(text),
        size: get(m, "size").and_then(num),
        width: get(m, "width").and_then(num),
        dash: get(m, "dash").and_then(Value::as_bool).unwrap_or(false),
        align: get(m, "align").and_then(text),
        at: get(m, "at").and_then(pair),
        anim: get(m, "anim").and_then(text),
        label: if is_label {
            None
        } else {
            get(m, "label").and_then(text)
        },
        label_color: get(m, "labelcolor").and_then(text),
        dir: get(m, "dir").and_then(pair),
        lag: get(m, "lag").and_then(num),
        gap: get(m, "gap").and_then(num),
        panel: get(m, "panel").and_then(text),
        opacity: get(m, "opacity").and_then(num),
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
    o.align = o.align.or(Some("=".into()));
    Ok(o)
}

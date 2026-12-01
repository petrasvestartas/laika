//! YAML `matrix` and orthographic `drawing` (`FlatSpec`) parsers.

use crate::deck_net::Cx;
use crate::deck_types::{Content, FlatKind, FlatSpec, MatrixSpec};
use crate::deck_values::{err, get, list, num, pair, strings, text};
use serde_yaml_ng::Value;

pub(crate) fn matrix(v: &Value, at: &str, cx: &Cx) -> Result<MatrixSpec, String> {
    let named = |name: &str| {
        cx.net
            .as_ref()
            .and_then(|net| net.matrix(name))
            .ok_or_else(|| format!("{at}: the net has no matrix {name}"))
    };
    if let Value::String(name) = v {
        return named(name);
    }
    let mut spec = MatrixSpec {
        signs: true,
        ..MatrixSpec::default()
    };
    let rows_value = match v {
        Value::Mapping(m) => {
            if let Some(name) = get(m, "of").and_then(text) {
                spec = named(&name)?;
                spec.pattern = get(m, "pattern")
                    .and_then(Value::as_bool)
                    .unwrap_or(spec.pattern);
                spec.name = get(m, "name").and_then(text).or(spec.name);
                spec.empty = get(m, "empty").and_then(Value::as_bool).unwrap_or(false);
                spec.cell = get(m, "cell").and_then(num);
                return Ok(spec);
            }
            spec.pattern = get(m, "pattern").and_then(Value::as_bool).unwrap_or(false);
            spec.name = get(m, "name").and_then(text);
            spec.rowlabels = get(m, "rowlabels").map(strings).unwrap_or_default();
            spec.collabels = get(m, "collabels").map(strings).unwrap_or_default();
            spec.empty = get(m, "empty").and_then(Value::as_bool).unwrap_or(false);
            spec.signs = get(m, "signs").and_then(Value::as_bool).unwrap_or(true);
            spec.cell = get(m, "cell").and_then(num);
            if let Some(c) = get(m, "colors") {
                spec.colors = list(c)
                    .iter()
                    .map(|row| {
                        list(row)
                            .iter()
                            .map(|c| text(c).filter(|s| s != "~" && !s.is_empty()))
                            .collect()
                    })
                    .collect();
            }
            get(m, "rows").cloned().unwrap_or(Value::Null)
        }
        other => other.clone(),
    };
    for row in list(&rows_value) {
        let cells: Vec<String> = match &row {
            Value::Sequence(s) => s.iter().map(|c| text(c).unwrap_or_default()).collect(),
            other => vec![text(other).unwrap_or_default()],
        };
        spec.rows.push(cells);
    }
    if spec.rows.is_empty() {
        return err(at, "a matrix needs rows");
    }
    let cols = spec.rows[0].len();
    if spec.rows.iter().any(|r| r.len() != cols) || cols == 0 {
        return err(at, "every matrix row needs the same number of entries");
    }
    Ok(spec)
}

pub(crate) fn flat(v: &Value, at: &str) -> Result<Content, String> {
    let mut shapes = Vec::new();
    for item in list(v) {
        let Value::Mapping(m) = &item else {
            return err(at, "each drawing shape is a map");
        };
        let Some((key, raw)) = ["point", "line", "arrow", "polyline", "polygon"]
            .into_iter()
            .find_map(|k| get(m, k).map(|val| (k, val)))
        else {
            return err(
                at,
                "a drawing shape needs point, line, arrow, polyline or polygon",
            );
        };
        let kind = match key {
            "point" => FlatKind::Point,
            "line" => FlatKind::Line,
            "arrow" => FlatKind::Arrow,
            "polyline" => FlatKind::Polyline,
            _ => FlatKind::Polygon,
        };
        let pairs = if key == "point" {
            vec![raw.clone()]
        } else {
            list(raw)
        };
        let mut points = Vec::new();
        for p in pairs {
            points.push(pair(&p).ok_or_else(|| format!("{at}: drawing positions are [x, y]"))?);
        }
        let valid = match kind {
            FlatKind::Point => points.len() == 1,
            FlatKind::Line | FlatKind::Arrow => points.len() == 2,
            FlatKind::Polyline => points.len() >= 2,
            FlatKind::Polygon => points.len() >= 3,
        };
        if !valid {
            return err(
                at,
                "a drawing needs one point, two endpoints, or a polyline",
            );
        }
        shapes.push(FlatSpec {
            kind,
            points,
            color: get(m, "color").and_then(text),
            fill: get(m, "fill").and_then(text),
            width: get(m, "width").and_then(num),
            size: get(m, "size").and_then(num),
            opacity: get(m, "opacity").and_then(num),
            dash: get(m, "dash").and_then(Value::as_bool).unwrap_or(false),
        });
    }
    Ok(Content::Drawing(shapes))
}

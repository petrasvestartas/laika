//! YAML `matrix` and orthographic `drawing` (`FlatSpec`) parsers.

use crate::deck_net::Cx;
use crate::deck_types::{Content, FlatKind, FlatSpec, MatrixSpec};
use crate::deck_values::{
    err, first_key, get, get_bool, get_list, get_num, get_strings, get_text, list, pair, text,
};
use serde_yaml_ng::Value;

pub(crate) fn matrix(v: &Value, at: &str, cx: &Cx) -> Result<MatrixSpec, String> {
    let named = |name: &str| -> Result<MatrixSpec, String> {
        if let Some(net) = &cx.net
            && let Some(spec) = net.matrix(name)
        {
            return Ok(spec);
        }
        err(at, format!("the net has no matrix {name}"))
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
            if let Some(of) = get_text(m, "of") {
                spec = named(&of)?;
                if let Some(pattern) = get_bool(m, "pattern") {
                    spec.pattern = pattern;
                }
                if let Some(name) = get_text(m, "name") {
                    spec.name = Some(name);
                }
                spec.empty = get_bool(m, "empty").unwrap_or(false);
                spec.cell = get_num(m, "cell");
                return Ok(spec);
            }
            spec.pattern = get_bool(m, "pattern").unwrap_or(false);
            spec.name = get_text(m, "name");
            spec.rowlabels = get_strings(m, "rowlabels");
            spec.collabels = get_strings(m, "collabels");
            spec.empty = get_bool(m, "empty").unwrap_or(false);
            spec.signs = get_bool(m, "signs").unwrap_or(true);
            spec.cell = get_num(m, "cell");
            for row in get_list(m, "colors") {
                let mut row_colors = Vec::new();
                for cell in list(&row) {
                    // `~` or an empty text keeps the cell's own colour.
                    let color = match text(&cell) {
                        Some(name) if name != "~" && !name.is_empty() => Some(name),
                        _ => None,
                    };
                    row_colors.push(color);
                }
                spec.colors.push(row_colors);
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
        let shape_keys = ["point", "line", "arrow", "polyline", "polygon"];
        let Some((key, raw)) = first_key(m, &shape_keys) else {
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
            let Some(point) = pair(&p) else {
                return err(at, "drawing positions are [x, y]");
            };
            points.push(point);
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
            color: get_text(m, "color"),
            fill: get_text(m, "fill"),
            width: get_num(m, "width"),
            size: get_num(m, "size"),
            opacity: get_num(m, "opacity"),
            dash: get_bool(m, "dash").unwrap_or(false),
        });
    }
    Ok(Content::Drawing(shapes))
}

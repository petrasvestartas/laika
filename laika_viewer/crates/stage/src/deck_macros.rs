//! High-level pedagogical step macros (`project`, `walk`, `node`, `eliminate`, `multiply`).

use crate::deck_net::Cx;
use crate::deck_types::{Action, Content, Kind, Pos, Scalar, act, plain};
use crate::deck_values::{err, get, num, num_text, pair, strings, text};
use serde_yaml_ng::Value;

pub(crate) fn project(v: &Value, at: &str, cx: &mut Cx) -> Result<Vec<Action>, String> {
    let Value::Mapping(m) = v else {
        return err(at, "project: {of: arrow}");
    };
    let of = get(m, "of").and_then(text).unwrap_or_default();
    let (tail, tip) = cx
        .ends
        .get(&of)
        .cloned()
        .ok_or_else(|| format!("{at}: no line or arrow {of} before it"))?;
    let axes = get(m, "axes")
        .map(strings)
        .unwrap_or_else(|| vec!["x".into(), "y".into(), "z".into()]);
    let parts = get(m, "parts").and_then(text);
    let mut corner = [tail.clone(), tail.clone(), tail];
    let mut out = Vec::new();
    let mut cuboid = plain(
        format!("{of}.box"),
        Content::Cuboid {
            a: Pos::Expr(corner[0].clone()),
            b: Pos::Expr(tip.clone()),
        },
    );
    cuboid.color = Some("dim".into());
    out.push(act(Kind::Add(vec![cuboid])));
    let mut labels = Vec::new();
    for axis in &axes {
        let k = ["x", "y", "z"]
            .iter()
            .position(|a| a == axis)
            .ok_or_else(|| format!("{at}: no axis {axis}"))?;
        let from = format!("[x({}), y({}), z({})]", corner[0], corner[1], corner[2]);
        corner[k].clone_from(&tip);
        let to = format!("[x({}), y({}), z({})]", corner[0], corner[1], corner[2]);
        let edge = Content::Line {
            a: Pos::Expr(from.clone()),
            b: Pos::Expr(to.clone()),
            arrow: true,
        };
        let mut arrow = plain(format!("{of}.{axis}"), edge);
        arrow.color = Some(axis.clone());
        arrow.width = Some(3.2);
        out.push(act(if out.len() == 1 {
            Kind::Derive {
                from: of.clone(),
                obj: Box::new(arrow),
                map: Vec::new(),
            }
        } else {
            Kind::Add(vec![arrow])
        }));
        if let Some(parts) = &parts {
            let label = Content::Label {
                at: Pos::Expr(format!("mid({from}, {to})")),
                tex: parts.replace('%', axis),
            };
            let mut text_obj = plain(format!("{of}.{axis}.label"), label);
            text_obj.color = Some(axis.clone());
            text_obj.size = Some(22.0);
            labels.push(text_obj);
        }
    }
    if !labels.is_empty() {
        out.push(act(Kind::Add(labels)));
    }
    Ok(out)
}

pub(crate) fn walk(v: &Value, at: &str, cx: &mut Cx) -> Result<Vec<Action>, String> {
    let to = |point: &str, p: [f64; 3], with: bool| {
        let mut a = act(Kind::Move {
            point: point.into(),
            to: Pos::Abs(p.map(Scalar::N)),
        });
        a.with = with;
        a
    };
    let mut out = Vec::new();
    if text(v).as_deref() == Some("back") {
        for name in core::mem::take(&mut cx.walked) {
            if let Some(p) = cx.home.get(&name) {
                out.push(to(&name, *p, !out.is_empty()));
            }
        }
        return Ok(out);
    }
    let mut reached: Option<[f64; 3]> = None;
    for arrow in strings(v) {
        let (tail, tip) = cx
            .ends
            .get(&arrow)
            .cloned()
            .ok_or_else(|| format!("{at}: no arrow {arrow}"))?;
        let (Some(a), Some(b)) = (cx.home.get(&tail), cx.home.get(&tip)) else {
            return err(at, format!("{arrow} must run between named points"));
        };
        let start = reached.unwrap_or(*a);
        let end: [f64; 3] = core::array::from_fn(|i| start[i] + b[i] - a[i]);
        if reached.is_some() {
            out.push(to(&tail, start, false));
            out.push(to(&tip, end, true));
            cx.walked.extend([tail, tip]);
        }
        reached = Some(end);
    }
    Ok(out)
}

pub(crate) fn node(v: &Value, at: &str, cx: &mut Cx) -> Result<Vec<Action>, String> {
    let (name, row, clear) = match v {
        Value::Mapping(m) => (
            get(m, "of").and_then(text).unwrap_or_default(),
            get(m, "row").and_then(text),
            get(m, "clear").and_then(Value::as_bool).unwrap_or(false),
        ),
        other => (text(other).unwrap_or_default(), None, false),
    };
    let net = cx
        .net
        .as_ref()
        .ok_or_else(|| format!("{at}: the chapter has no net"))?;
    let i = net
        .find(&name)
        .ok_or_else(|| format!("{at}: the net has no node {name}"))?;
    let color = if clear { "reset" } else { "accent" };
    let paint = |target: String| {
        let mut a = act(Kind::Color {
            target,
            color: color.into(),
        });
        a.with = true;
        a
    };
    let mut out = Vec::new();
    let mark = format!("{name}.mark");
    if clear {
        out.push(act(Kind::Remove(vec![mark])));
    } else {
        let mut dot = plain(mark, Content::Point(Pos::Name(name)));
        dot.color = Some("accent".into());
        out.push(act(Kind::Add(vec![dot])));
    }
    for (cable, a, b) in &net.cables {
        if *a == i || *b == i {
            out.push(paint(cable.clone()));
        }
    }
    if let Some(matrix) = row
        && let Some(k) = net.free().iter().position(|&f| f == i)
    {
        out.push(paint(format!("{matrix}[{k},:]")));
    }
    Ok(out)
}

pub(crate) fn eliminate(v: &Value, at: &str, cx: &mut Cx) -> Result<Vec<Action>, String> {
    let Value::Mapping(m) = v else {
        return err(at, "eliminate: {matrix: M, row: 2, with: 1}");
    };
    let name = get(m, "matrix").and_then(text).unwrap_or_default();
    let index = |key: &str| {
        get(m, key)
            .and_then(num)
            .map(|n| n as usize)
            .filter(|n| *n > 0)
    };
    let (Some(row), Some(pivot)) = (index("row"), index("with")) else {
        return err(at, "needs `row` and `with`, counted from 1");
    };
    let (row, pivot) = (row - 1, pivot - 1);
    let table = cx
        .tables
        .get_mut(&name)
        .ok_or_else(|| format!("{at}: no numeric matrix {name}"))?;
    if row >= table.len() || pivot >= table.len() || table[pivot][pivot] == 0.0 {
        return err(at, "has no such rows, or a zero pivot");
    }
    let factor = table[row][pivot] / table[pivot][pivot];
    let mut out = vec![act(Kind::Color {
        target: format!("{name}[{pivot},:]"),
        color: "accent".into(),
    })];
    let mut first = true;
    for col in 0..table[row].len() {
        let value = table[row][col] - factor * table[pivot][col];
        if (value - table[row][col]).abs() < 1e-12 {
            continue;
        }
        table[row][col] = value;
        let mut set = act(Kind::Set {
            target: format!("{name}[{row},{col}]"),
            tex: num_text(value),
        });
        set.with = !first;
        first = false;
        out.push(set);
    }
    out.push(act(Kind::Color {
        target: format!("{name}[{pivot},:]"),
        color: "reset".into(),
    }));
    Ok(out)
}

pub(crate) fn multiply(v: &Value, at: &str) -> Result<Vec<Action>, String> {
    let Value::Mapping(m) = v else {
        return err(at, "multiply: {left: A, right: B, into: C, entry: [0, 0]}");
    };
    let name = |key: &str| {
        get(m, key)
            .and_then(text)
            .ok_or_else(|| format!("{at}: needs `{key}`"))
    };
    let (left, right, into) = (name("left")?, name("right")?, name("into")?);
    let [r, c] = get(m, "entry")
        .and_then(pair)
        .ok_or_else(|| format!("{at}: needs `entry: [row, column]`"))?;
    let (row, column) = (format!("{left}[{r},:]"), format!("{right}[:,{c}]"));
    let paint = |target: &String, color: &str, with: bool| {
        let mut a = act(Kind::Color {
            target: target.clone(),
            color: color.into(),
        });
        a.with = with;
        a
    };
    Ok(vec![
        paint(&row, "accent", false),
        paint(&column, "accent", true),
        act(Kind::Show(vec![format!("{into}[{r},{c}]")])),
        paint(&row, "reset", false),
        paint(&column, "reset", true),
    ])
}

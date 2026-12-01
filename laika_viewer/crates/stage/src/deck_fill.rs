//! Net matrix pedagogical macros (`fill`, `reveal`, `empty_matrix`) and `$hole` block templates.

use crate::deck_net::Cx;
use crate::deck_types::{Action, Content, Kind, Pos, act, plain};
use crate::deck_values::{err, get, num_text, text};
use crate::net_matrices::tex_name;
use serde_yaml_ng::{Mapping, Value};

pub(crate) fn filled(template: &Value, given: &Value) -> Value {
    let lookup = |name: &str| match given {
        Value::Mapping(m) => get(m, name).cloned(),
        _ => None,
    };
    match template {
        Value::String(s) => {
            if let Some(whole) = s.strip_prefix('$').and_then(lookup) {
                return whole;
            }
            let mut out = s.clone();
            if let Value::Mapping(m) = given {
                for (k, v) in m {
                    if let (Some(k), Some(v)) = (text(k), text(v)) {
                        out = out.replace(&format!("${k}"), &v);
                    }
                }
            }
            Value::String(out)
        }
        Value::Sequence(items) => {
            Value::Sequence(items.iter().map(|item| filled(item, given)).collect())
        }
        Value::Mapping(m) => {
            let mut out = Mapping::new();
            for (k, v) in m {
                out.insert(k.clone(), filled(v, given));
            }
            Value::Mapping(out)
        }
        other => other.clone(),
    }
}

fn empty_matrix(name: &str, at: &str, cx: &Cx) -> Result<Action, String> {
    let net = cx
        .net
        .as_ref()
        .ok_or_else(|| format!("{at}: the chapter has no net"))?;
    let mut spec = net
        .matrix(name)
        .ok_or_else(|| format!("{at}: the net has no matrix {name}"))?;
    spec.empty = true;
    Ok(act(Kind::Add(vec![plain(
        name.into(),
        Content::Matrix(spec),
    )])))
}

pub(crate) fn fill(v: &Value, at: &str, cx: &Cx) -> Result<Vec<Action>, String> {
    let name = text(v).unwrap_or_default();
    let net = cx
        .net
        .clone()
        .ok_or_else(|| format!("{at}: the chapter has no net"))?;
    let nodes = match name.as_str() {
        "xF" => net.anchors(),
        _ => return err(at, "fills `xF`, the fixed coordinates"),
    };
    let label = |i: usize, tex: String, with: bool| {
        let mut a = act(Kind::Morph {
            target: format!("{}.label", net.names[i]),
            to: Content::Label {
                at: Pos::Name(net.names[i].clone()),
                tex,
            },
            map: Vec::new(),
        });
        a.with = with;
        a.dur = Some(0.6);
        a
    };
    let mut out = vec![empty_matrix(&name, at, cx)?];
    for (row, &i) in nodes.iter().enumerate() {
        let p = net.at[i].map(num_text);
        let grown = format!(
            "{}\\,({},\\,{},\\,{})",
            tex_name(&net.names[i]),
            p[0],
            p[1],
            p[2]
        );
        out.push(label(i, grown, row > 0));
    }
    for (row, &i) in nodes.iter().enumerate() {
        let mut fly = act(Kind::Fly {
            from: format!("{}.label", net.names[i]),
            to: format!("{name}[{row},:]"),
            keep: true,
        });
        fly.with = row > 0;
        fly.delay = if row > 0 { 0.2 } else { 0.0 };
        out.push(fly);
    }
    for (row, &i) in nodes.iter().enumerate() {
        out.push(label(i, tex_name(&net.names[i]), row > 0));
    }
    Ok(out)
}

pub(crate) fn reveal(v: &Value, at: &str, cx: &Cx) -> Result<Vec<Action>, String> {
    let name = text(v).unwrap_or_default();
    let net = cx
        .net
        .clone()
        .ok_or_else(|| format!("{at}: the chapter has no net"))?;
    if !["C", "CN", "CF"].contains(&name.as_str()) {
        return err(at, "reveals `C`, `CN` or `CF`");
    }
    let paint = |cable: &str, color: &str, with: bool| {
        let mut a = act(Kind::Color {
            target: cable.into(),
            color: color.into(),
        });
        a.with = with;
        a
    };
    let mut out = vec![empty_matrix(&name, at, cx)?];
    for (row, (cable, ..)) in net.cables.iter().enumerate() {
        out.push(paint(cable, "accent", false));
        let mut show = act(Kind::Show(vec![format!("{name}[{row},:]")]));
        show.with = true;
        out.push(show);
        out.push(paint(cable, "reset", false));
    }
    Ok(out)
}

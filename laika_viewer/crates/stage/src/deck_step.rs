//! Step shorthand and macro dispatcher (`do`, `eq`, `then`, `becomes`, `show`, `solve`, `$block`).

use crate::deck_actions::{KINDS, action};
use crate::deck_content::{equation, object, object_with_options};
use crate::deck_fill::{fill, filled, reveal};
use crate::deck_macros::{eliminate, multiply, node, project, walk};
use crate::deck_net::{Cx, net_objects, solve};
use crate::deck_types::{Action, Content, Kind, act};
use crate::deck_values::{err, get_bool, get_num, list, looks, strings, text};
use serde_yaml_ng::{Mapping, Value};

fn is_short(k: &str) -> bool {
    matches!(
        k,
        "fill"
            | "reveal"
            | "eliminate"
            | "multiply"
            | "project"
            | "walk"
            | "node"
            | "eq"
            | "then"
            | "becomes"
            | "text"
            | "code"
            | "image"
            | "matrix"
            | "row"
            | "tex"
            | "highlight"
            | "show"
            | "solve"
    )
}

/// True when an item of `do` uses the step shorthand instead of a primitive action.
fn has_short_key(m: &Mapping) -> bool {
    for key in m.keys() {
        if let Some(name) = text(key)
            && is_short(&name)
        {
            return true;
        }
    }
    false
}

pub(crate) fn step(m: &Mapping, at: &str, cx: &mut Cx) -> Result<Vec<Action>, String> {
    let mut out = Vec::new();
    for (k, v) in m {
        let key = text(k).unwrap_or_default();
        let at = &format!("{at} {key}");
        let mut one = Mapping::new();
        one.insert(k.clone(), v.clone());
        for (name, value) in m {
            if looks(name, value) {
                one.insert(name.clone(), value.clone());
            }
        }
        let one = Value::Mapping(one);
        match key.as_str() {
            "say" | "with" | "dur" | "delay" => {}
            _ if looks(k, v) => {}
            "do" => {
                for (i, a) in list(v).iter().enumerate() {
                    let at = &format!("{at} {}", i + 1);
                    match a {
                        Value::Mapping(am) if has_short_key(am) => out.extend(step(am, at, cx)?),
                        _ => out.push(action(a, at, cx)?),
                    }
                }
            }
            "eq" => {
                let o = equation(&one, at, cx)?;
                cx.eq = Some(o.id.clone());
                out.push(act(Kind::Add(vec![o])));
            }
            "then" => {
                let obj = equation(&one, at, cx)?;
                // `replace` stores the new equation's id and returns the previous one.
                let Some(from) = cx.eq.replace(obj.id.clone()) else {
                    return err(at, "no equation before it");
                };
                out.push(act(Kind::Derive {
                    from,
                    obj: Box::new(obj),
                    map: Vec::new(),
                }));
            }
            "becomes" => {
                let Some(target) = cx.eq.clone() else {
                    return err(at, "no equation before it");
                };
                let to = Content::Tex(text(v).unwrap_or_default());
                out.push(act(Kind::Morph {
                    target,
                    to,
                    map: Vec::new(),
                }));
            }
            "tex" => {
                let o = if v.is_mapping() {
                    object_with_options(v, m, at, cx)?
                } else {
                    object(&one, at, cx)?
                };
                out.push(act(Kind::Add(vec![o])));
            }
            "text" | "code" | "image" | "matrix" | "row" => {
                out.push(act(Kind::Add(vec![object(&one, at, cx)?])))
            }
            "highlight" => out.push(act(Kind::Indicate(strings(v), None))),
            "show" => {
                let (mut objs, mut refs) = (Vec::new(), Vec::new());
                for name in strings(v) {
                    match cx.net.as_ref().and_then(|net| net_objects(net, &name)) {
                        Some(o) => objs.extend(o),
                        None => refs.push(name),
                    }
                }
                if !objs.is_empty() {
                    out.push(act(Kind::Add(objs)));
                }
                if !refs.is_empty() {
                    out.push(act(Kind::Show(refs)));
                }
            }
            "solve" => out.push(act(solve(v, at, cx)?)),
            "project" => out.extend(project(v, at, cx)?),
            "walk" => out.extend(walk(v, at, cx)?),
            "eliminate" => out.extend(eliminate(v, at, cx)?),
            "multiply" => out.extend(multiply(v, at)?),
            "node" => out.extend(node(v, at, cx)?),
            "fill" => out.extend(fill(v, at, cx)?),
            "reveal" => out.extend(reveal(v, at, cx)?),
            _ if KINDS.contains(&key.as_str()) => out.push(action(&one, at, cx)?),
            _ if cx.blocks.contains_key(&key) => {
                let template = filled(&cx.blocks[&key], v);
                for (i, item) in list(&template).iter().enumerate() {
                    let at = &format!("{at} {}", i + 1);
                    match item {
                        Value::Mapping(im) => out.extend(step(im, at, cx)?),
                        _ => return err(at, "a block is a list of step keys"),
                    }
                }
            }
            _ => return err(at, "is not a step key"),
        }
    }
    if let Some(first) = out.first_mut() {
        if let Some(with) = get_bool(m, "with") {
            first.with = with;
        }
        if let Some(delay) = get_num(m, "delay") {
            first.delay = delay;
        }
    }
    if let Some(dur) = get_num(m, "dur") {
        for a in &mut out {
            a.dur = Some(dur);
        }
    }
    Ok(out)
}

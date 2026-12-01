//! YAML primitive action parser (`add`, `remove`, `morph`, `derive`, `fly`, `indicate`,
//! `box`, `color`, `move`, `camera`, `wait`, `set`, `dim`, `undim`, `clear`, `show`, `hide`, `play`).

use crate::deck_content::{content, object};
use crate::deck_net::Cx;
use crate::deck_types::{Action, Kind, act};
use crate::deck_values::{camera, err, get, list, mapping, num, pos, strings, text};
use serde_yaml_ng::Value;

pub(crate) const KINDS: [&str; 19] = [
    "add", "remove", "morph", "derive", "fly", "indicate", "box", "color", "move", "camera",
    "wait", "set", "dim", "undim", "clear", "show", "hide", "play", "write",
];

pub(crate) fn action(v: &Value, at: &str, cx: &mut Cx) -> Result<Action, String> {
    let Value::Mapping(m) = v else {
        return match text(v).as_deref() {
            Some("clear") => Ok(act(Kind::Clear)),
            Some("wait") => Ok(Action {
                dur: Some(1.0),
                ..act(Kind::Wait)
            }),
            _ => err(at, "an action is a map such as `add: {...}`"),
        };
    };
    let Some((key, v)) = KINDS
        .into_iter()
        .find_map(|k| get(m, k).map(|val| (k, val)))
    else {
        return err(at, format!("an action needs one of {}", KINDS.join(", ")));
    };
    let at = &format!("{at} {key}");
    let kind = match key {
        "add" | "write" => {
            let mut objs = Vec::new();
            for o in list(v) {
                objs.push(object(&o, at, cx)?);
            }
            Kind::Add(objs)
        }
        "remove" => Kind::Remove(strings(v)),
        "morph" => {
            let Value::Mapping(mm) = v else {
                return err(at, "morph: {target: id, tex: ...}");
            };
            let target = get(mm, "target")
                .and_then(text)
                .ok_or_else(|| format!("{at}: needs `target`"))?;
            Kind::Morph {
                target,
                to: content(mm, at, cx)?,
                map: mapping(get(mm, "map")),
            }
        }
        "derive" => {
            let Value::Mapping(mm) = v else {
                return err(at, "derive: {from: id, id: new, tex: ...}");
            };
            let from = get(mm, "from")
                .and_then(text)
                .ok_or_else(|| format!("{at}: needs `from`"))?;
            Kind::Derive {
                from,
                obj: Box::new(object(v, at, cx)?),
                map: mapping(get(mm, "map")),
            }
        }
        "fly" => {
            let Value::Mapping(mm) = v else {
                return err(at, "fly: {from: ref, to: ref}");
            };
            Kind::Fly {
                from: get(mm, "from")
                    .and_then(text)
                    .ok_or_else(|| format!("{at}: needs `from`"))?,
                to: get(mm, "to")
                    .and_then(text)
                    .ok_or_else(|| format!("{at}: needs `to`"))?,
                keep: get(mm, "keep").and_then(Value::as_bool).unwrap_or(true),
            }
        }
        "indicate" => Kind::Indicate(strings(v), get(m, "color").and_then(text)),
        "box" => match v {
            Value::Mapping(mm) => {
                let target = get(mm, "target")
                    .and_then(text)
                    .ok_or_else(|| format!("{at}: needs `target`"))?;
                Kind::Box {
                    id: get(mm, "id")
                        .and_then(text)
                        .unwrap_or_else(|| format!("box:{target}")),
                    target,
                    color: get(mm, "color").and_then(text),
                }
            }
            other => {
                let target = text(other).unwrap_or_default();
                Kind::Box {
                    id: format!("box:{target}"),
                    target,
                    color: get(m, "color").and_then(text),
                }
            }
        },
        "color" => {
            let Value::Mapping(mm) = v else {
                return err(at, "color: {target: ref, color: name}");
            };
            Kind::Color {
                target: get(mm, "target").and_then(text).unwrap_or_default(),
                color: get(mm, "color").and_then(text).unwrap_or_default(),
            }
        }
        "move" => {
            let Value::Mapping(mm) = v else {
                return err(at, "move: {point: P0, to: [x, y, z]}");
            };
            Kind::Move {
                point: get(mm, "point")
                    .and_then(text)
                    .ok_or_else(|| format!("{at}: needs `point`"))?,
                to: pos(
                    get(mm, "to").ok_or_else(|| format!("{at}: needs `to`"))?,
                    at,
                )?,
            }
        }
        "camera" => Kind::Camera(camera(v, at)?),
        "wait" => Kind::Wait,
        "set" => {
            let Value::Mapping(mm) = v else {
                return err(at, "set: {target: M[0,0], tex: ...}");
            };
            Kind::Set {
                target: get(mm, "target").and_then(text).unwrap_or_default(),
                tex: get(mm, "tex").and_then(text).unwrap_or_default(),
            }
        }
        "dim" => Kind::Dim(strings(v)),
        "undim" => Kind::Undim(strings(v)),
        "clear" => Kind::Clear,
        "show" => Kind::Show(strings(v)),
        _ if key == "hide" => Kind::Hide(strings(v)),
        _ => {
            let mut acts = Vec::new();
            for (i, a) in list(v).iter().enumerate() {
                let mut a = action(a, &format!("{at}[{i}]"), cx)?;
                a.with = i > 0;
                acts.push(a);
            }
            Kind::Play(acts)
        }
    };
    let inner = |k: &str| {
        get(m, k).or(match v {
            Value::Mapping(vm) => get(vm, k),
            _ => None,
        })
    };
    let wait = (key == "wait").then(|| num(v).unwrap_or(1.0));
    let dur = inner("dur").and_then(num).or(wait);
    Ok(Action {
        kind,
        dur,
        with: inner("with").and_then(Value::as_bool).unwrap_or(false),
        delay: inner("delay").and_then(num).unwrap_or(0.0),
    })
}

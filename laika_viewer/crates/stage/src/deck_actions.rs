//! YAML primitive action parser (`add`, `remove`, `morph`, `derive`, `fly`, `indicate`,
//! `box`, `color`, `move`, `camera`, `wait`, `set`, `dim`, `undim`, `clear`, `show`, `hide`, `play`).

use crate::deck_content::{content, object};
use crate::deck_net::Cx;
use crate::deck_types::{Action, Kind, act};
use crate::deck_values::{
    camera, err, first_key, get, get_bool, get_text, list, mapping, need_text, num, pos, strings,
    text,
};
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
    let Some((key, v)) = first_key(m, &KINDS) else {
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
            let target = need_text(mm, "target", at)?;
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
            let from = need_text(mm, "from", at)?;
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
                from: need_text(mm, "from", at)?,
                to: need_text(mm, "to", at)?,
                keep: get_bool(mm, "keep").unwrap_or(true),
            }
        }
        "indicate" => Kind::Indicate(strings(v), get_text(m, "color")),
        "box" => match v {
            Value::Mapping(mm) => {
                let target = need_text(mm, "target", at)?;
                let id = match get_text(mm, "id") {
                    Some(id) => id,
                    None => format!("box:{target}"),
                };
                Kind::Box {
                    id,
                    target,
                    color: get_text(mm, "color"),
                }
            }
            other => {
                let target = text(other).unwrap_or_default();
                Kind::Box {
                    id: format!("box:{target}"),
                    target,
                    color: get_text(m, "color"),
                }
            }
        },
        "color" => {
            let Value::Mapping(mm) = v else {
                return err(at, "color: {target: ref, color: name}");
            };
            Kind::Color {
                target: get_text(mm, "target").unwrap_or_default(),
                color: get_text(mm, "color").unwrap_or_default(),
            }
        }
        "move" => {
            let Value::Mapping(mm) = v else {
                return err(at, "move: {point: P0, to: [x, y, z]}");
            };
            let point = need_text(mm, "point", at)?;
            let Some(to) = get(mm, "to") else {
                return err(at, "needs `to`");
            };
            Kind::Move {
                point,
                to: pos(to, at)?,
            }
        }
        "camera" => Kind::Camera(camera(v, at)?),
        "wait" => Kind::Wait,
        "set" => {
            let Value::Mapping(mm) = v else {
                return err(at, "set: {target: M[0,0], tex: ...}");
            };
            Kind::Set {
                target: get_text(mm, "target").unwrap_or_default(),
                tex: get_text(mm, "tex").unwrap_or_default(),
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
    // `dur`, `with` and `delay` may stand beside the action's key or inside its own map.
    let option = |name: &str| {
        if let Some(beside) = get(m, name) {
            return Some(beside);
        }
        match v {
            Value::Mapping(inside) => get(inside, name),
            _ => None,
        }
    };
    let mut dur = match option("dur") {
        Some(value) => num(value),
        None => None,
    };
    if dur.is_none() && key == "wait" {
        dur = Some(num(v).unwrap_or(1.0));
    }
    let with = match option("with") {
        Some(value) => value.as_bool().unwrap_or(false),
        None => false,
    };
    let delay = match option("delay") {
        Some(value) => num(value).unwrap_or(0.0),
        None => 0.0,
    };
    Ok(Action {
        kind,
        dur,
        with,
        delay,
    })
}

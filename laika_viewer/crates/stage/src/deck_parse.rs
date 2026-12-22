//! Top-level YAML deck parsers (`index` and `chapter`).

use crate::deck_net::{Cx, net};
use crate::deck_palette::{chapter_palette, parse_overrides};
use crate::deck_step::step;
use crate::deck_types::{CameraSpec, Chapter, Grid, Index, Slide, Step, Theme};
use crate::deck_values::{
    camera, err, get, get_bool, get_list, get_num, get_pair, get_strings, get_text, list, num, text,
};
use serde_yaml_ng::{Mapping, Value};

/// The `title` of a deck or chapter; `name` is accepted in its place.
fn title(m: &Mapping) -> String {
    let value = get(m, "title").or(get(m, "name"));
    value.and_then(text).unwrap_or_default()
}

/// Parse `index.yaml` into a Stage `Index`.
pub fn index(src: &str) -> Result<Index, String> {
    let v: Value = serde_yaml_ng::from_str(src).map_err(|e| format!("index: {e}"))?;
    let Value::Mapping(m) = &v else {
        return err("index", "expected a map");
    };
    let chapters = get_strings(m, "chapters");
    if chapters.is_empty() {
        return err("index", "lists no chapters");
    }
    let mut theme = None;
    if let Some(name) = get_text(m, "theme") {
        theme = Theme::parse(&name);
        if theme.is_none() {
            return err("index", format!("theme {name}: light or dark"));
        }
    }
    Ok(Index {
        title: title(m),
        chapters,
        theme,
    })
}

/// Parse one chapter YAML file into a `Chapter`.
pub fn chapter(src: &str, name: &str) -> Result<Chapter, String> {
    let v: Value = serde_yaml_ng::from_str(src).map_err(|e| format!("{name}: {e}"))?;
    let Value::Mapping(m) = &v else {
        return err(name, "expected a map");
    };
    let overrides = parse_overrides(m, name)?;
    let palette = chapter_palette(Theme::Light, &overrides);
    let mut points = Vec::new();
    if let Some(Value::Mapping(p)) = get(m, "points") {
        for (k, v) in p {
            let (k, c) = (text(k).unwrap_or_default(), list(v));
            if c.len() != 3 {
                return err(name, format!("point {k} needs [x, y, z]"));
            }
            points.push((k, core::array::from_fn(|i| num(&c[i]).unwrap_or(0.0))));
        }
    }
    let grid = match get(m, "grid") {
        Some(Value::Mapping(g)) => Some(Grid {
            center: get_pair(g, "center").unwrap_or([0.0, 0.0]),
            size: get_num(g, "size").unwrap_or(10.0),
            step: get_num(g, "step").unwrap_or(1.0),
            z: get_num(g, "z").unwrap_or(0.0),
        }),
        Some(Value::Bool(true)) => Some(Grid {
            center: [0.0, 0.0],
            size: 10.0,
            step: 1.0,
            z: 0.0,
        }),
        _ => None,
    };
    let mut cx = Cx {
        home: points.iter().cloned().collect(),
        ..Cx::default()
    };
    if let Some(Value::Mapping(blocks)) = get(m, "blocks") {
        for (k, v) in blocks {
            cx.blocks.insert(text(k).unwrap_or_default(), v.clone());
        }
    }
    if let Some(v) = get(m, "net") {
        let built = net(v, name)?;
        for (k, at) in built.names.iter().zip(&built.at) {
            points.push((k.clone(), *at));
        }
        for (k, at) in built.names.iter().zip(built.solve()) {
            points.push((format!("{k}_rest"), at));
        }
        cx.net = Some(built);
        cx.home = points.iter().cloned().collect();
    }
    let mut slides = Vec::new();
    for (si, s) in get_list(m, "slides").iter().enumerate() {
        let Value::Mapping(sm) = s else {
            return err(name, format!("slide {} is not a map", si + 1));
        };
        let mut steps = Vec::new();
        for (ti, t) in get_list(sm, "steps").iter().enumerate() {
            let at = format!("{name} slide {} step {}", si + 1, ti + 1);
            let Value::Mapping(tm) = t else {
                return err(&at, "a step is a map with `say` and `do`");
            };
            steps.push(Step {
                say: get_text(tm, "say"),
                actions: step(tm, &at, &mut cx)?,
            });
        }
        if steps.is_empty() {
            steps.push(Step {
                say: None,
                actions: Vec::new(),
            });
        }
        slides.push(Slide {
            title: get_text(sm, "title").unwrap_or_default(),
            keep: get_bool(sm, "keep").unwrap_or(false),
            steps,
        });
    }
    if slides.is_empty() {
        return err(name, "has no slides");
    }
    Ok(Chapter {
        title: title(m),
        palette,
        overrides,
        points,
        camera: match get(m, "camera").or(get(m, "view")) {
            Some(c) => camera(c, name)?,
            None => CameraSpec::default(),
        },
        split: get_num(m, "split").unwrap_or(0.46) as f32,
        grid,
        slides,
    })
}

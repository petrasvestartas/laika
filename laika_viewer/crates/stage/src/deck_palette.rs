//! Light and dark ground palettes and per-chapter `palette:` override resolution.

use crate::deck_types::{Override, Theme};
use crate::deck_values::{err, get, text};
use crate::tex::{Rgba, hex};
use serde_yaml_ng::{Mapping, Value};
use std::collections::HashMap;

/// Canonical Stage colour palette for `Theme::Light` (white paper) and `Theme::Dark` (black ground).
pub fn theme_palette(theme: Theme) -> HashMap<String, Rgba> {
    let colors: &[(&str, &str)] = match theme {
        Theme::Light => &[
            ("ink", "#111111"),
            ("dim", "#666666"),
            ("faint", "#e4e7e8"),
            ("free", "#111111"),
            ("fixed", "#111111"),
            ("load", "#007bc4"),
            ("x", "#ff2d7a"),
            ("y", "#ff2d7a"),
            ("z", "#ff2d7a"),
            ("accent", "#007bc4"),
            ("bar", "#111111"),
            ("pos", "#ff5c9a"),
            ("neg", "#4c9bff"),
            ("cell", "#e4e7e8"),
            ("bg", "#ffffff"),
            ("blue", "#007bc4"),
            ("navy", "#182c5b"),
            ("lightblue", "#a9c9ff"),
            ("pink", "#ff2d7a"),
            ("yellow", "#ffc400"),
            ("yellow_light", "#ffe38a"),
            ("orange", "#ff7a1a"),
            ("green", "#00c46a"),
            ("ghost", "#c8d8df"),
            ("grey", "#888888"),
            ("zero", "#b9b9bd"),
            ("pink_band", "#ff8fbd"),
            ("blue_band", "#a9c9ff"),
            ("black", "#111111"),
            ("white", "#ffffff"),
        ],
        Theme::Dark => &[
            ("ink", "#f4f4f6"),
            ("dim", "#c9ccd6"),
            ("faint", "#3f4548"),
            ("free", "#f4f4f6"),
            ("fixed", "#f4f4f6"),
            ("load", "#2f8bff"),
            ("x", "#ff4fa3"),
            ("y", "#ff4fa3"),
            ("z", "#ff4fa3"),
            ("accent", "#2f8bff"),
            ("bar", "#f4f4f6"),
            ("pos", "#ff5c9a"),
            ("neg", "#4c9bff"),
            ("cell", "#3f4548"),
            ("bg", "#000000"),
            ("blue", "#2f8bff"),
            ("navy", "#bdbfe8"),
            ("lightblue", "#46616e"),
            ("pink", "#ff4fa3"),
            ("yellow", "#ffd60a"),
            ("yellow_light", "#766b38"),
            ("orange", "#ff8a1f"),
            ("green", "#00f5b0"),
            ("ghost", "#46616e"),
            ("grey", "#b9b9bd"),
            ("zero", "#b9b9bd"),
            ("pink_band", "#765260"),
            ("blue_band", "#46616e"),
            ("black", "#000000"),
            ("white", "#f4f4f6"),
        ],
    };
    colors
        .iter()
        .map(|(k, v)| ((*k).to_owned(), hex(v).unwrap_or([0.0, 0.0, 0.0, 1.0])))
        .collect()
}

/// Default light-ground palette.
pub fn default_palette() -> HashMap<String, Rgba> {
    theme_palette(Theme::Light)
}

/// Resolve a chapter's palette in `theme` by applying its `overrides` over `theme_palette(theme)`.
pub fn chapter_palette(theme: Theme, overrides: &[Override]) -> HashMap<String, Rgba> {
    let mut p = theme_palette(theme);
    for o in overrides {
        let v = match theme {
            Theme::Light => &o.light,
            Theme::Dark => &o.dark,
        };
        if let Some(c) = p.get(v).copied().or_else(|| hex(v)) {
            p.insert(o.name.clone(), c);
        }
    }
    p
}

/// Parse optional `palette:` overrides inside a chapter YAML mapping.
pub(crate) fn parse_overrides(m: &Mapping, name: &str) -> Result<Vec<Override>, String> {
    let mut overrides = Vec::new();
    let Some(Value::Mapping(p)) = get(m, "palette") else {
        return Ok(overrides);
    };
    let known = default_palette();
    for (k, v) in p {
        let Some(k) = text(k) else { continue };
        let (light, dark) = match v {
            Value::Mapping(both) => {
                let one = |t: &str| get(both, t).and_then(text);
                match (one("light"), one("dark")) {
                    (Some(l), Some(d)) => (l, d),
                    (Some(c), None) | (None, Some(c)) => (c.clone(), c),
                    (None, None) => return err(name, format!("palette {k}: give light or dark")),
                }
            }
            _ => match text(v) {
                Some(c) => (c.clone(), c),
                None => continue,
            },
        };
        for c in [&light, &dark] {
            let named =
                known.contains_key(c.as_str()) || overrides.iter().any(|o: &Override| o.name == *c);
            if !named && hex(c).is_none() {
                return err(name, format!("bad color {c}"));
            }
        }
        overrides.push(Override {
            name: k,
            light,
            dark,
        });
    }
    Ok(overrides)
}

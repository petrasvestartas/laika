//! Command Dock completion vocabulary matching both classic Session Viewer / Rhino3D
//! command names (`Arctic`, `Layers`, `Box`, `Fit`, `Top`, ...) and dotted `<area>.<thing>`
//! engine IDs, plus clickable inline option chips (`On` / `Off` / `All`).

use laika_viewer_engine::{COMMANDS, find_command};

/// One item in the floating completion popup above the `Command:` prompt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletionItem {
    pub display: String,
    pub insert: String,
    pub run_immediately: bool,
}

struct ClassicVerb {
    name: &'static str,
    dotted: &'static str,
    needs_args: bool,
    options: &'static [(&'static str, &'static str)],
}

const fn v(
    name: &'static str,
    dotted: &'static str,
    needs_args: bool,
    options: &'static [(&'static str, &'static str)],
) -> ClassicVerb {
    ClassicVerb {
        name,
        dotted,
        needs_args,
        options,
    }
}

const NO_OPT: &[(&str, &str)] = &[];
const OPT_ARCTIC: &[(&str, &str)] = &[("On", "Arctic On"), ("Off", "Arctic Off")];
const OPT_LAYERS: &[(&str, &str)] = &[
    ("On", "Layers On"),
    ("Off", "Layers Off"),
    ("All", "Layers All"),
];
const OPT_SHADOWS: &[(&str, &str)] = &[("On", "Shadows On"), ("Off", "Shadows Off")];
const OPT_GRID: &[(&str, &str)] = &[("On", "Grid On"), ("Off", "Grid Off")];
const OPT_SECTION: &[(&str, &str)] = &[("On", "Section 320"), ("Off", "Section false")];
const OPT_CPLANE: &[(&str, &str)] = &[
    ("XY", "CPlane xy"),
    ("XZ", "CPlane xz"),
    ("YZ", "CPlane yz"),
];
const OPT_OPACITY: &[(&str, &str)] = &[
    ("0.25", "Opacity 0.25"),
    ("0.5", "Opacity 0.5"),
    ("0.75", "Opacity 0.75"),
    ("1.0", "Opacity 1.0"),
];
const OPT_STAGE: &[(&str, &str)] = &[
    ("01", "Stage 01"),
    ("fd", "Stage force-density"),
    ("matrices", "Stage force-density-matrices"),
    ("Off", "Stage Off"),
];
const OPT_CLIP: &[(&str, &str)] = &[
    ("XY", "Clipping Plane XY"),
    ("YZ", "Clipping Plane YZ"),
    ("ZX", "Clipping Plane ZX"),
    ("Flip", "Clipping Plane Flip"),
    ("Off", "Clipping Plane Off"),
];

const CLASSIC_VERBS: &[ClassicVerb] = &[
    v("Arc", "curve.arc", true, NO_OPT),
    v("Arctic", "view.arctic", false, OPT_ARCTIC),
    v("Back", "view.standard", false, NO_OPT),
    v("BlockWithHole", "solid.block_with_hole", true, NO_OPT),
    v("BoundingBox", "measure.bounding_box", false, NO_OPT),
    v("Box", "solid.box", true, NO_OPT),
    v("Circle", "curve.circle", true, NO_OPT),
    v("Clear", "doc.clear", false, NO_OPT),
    v("ClippingPlane", "clip.add", false, OPT_CLIP),
    v("Cone", "solid.cone", true, NO_OPT),
    v("Copy", "transform.copy", true, NO_OPT),
    v("CPlane", "view.cplane", false, OPT_CPLANE),
    v("CutPlane", "solid.cut_plane", true, NO_OPT),
    v("Cylinder", "solid.cylinder", true, NO_OPT),
    v("Delete", "transform.delete", false, NO_OPT),
    v("Demo", "doc.demo_scene", false, NO_OPT),
    v("Distance", "measure.distance", true, NO_OPT),
    v("Element", "element.box", true, NO_OPT),
    v("Escape", "select.clear", false, NO_OPT),
    v("Explode", "edit.explode", false, NO_OPT),
    v("Extrude", "surface.extrude", true, NO_OPT),
    v("Fit", "view.fit", false, NO_OPT),
    v("Front", "view.standard", false, NO_OPT),
    v("Grid", "view.grid", false, OPT_GRID),
    v("Hide", "select.hide", false, NO_OPT),
    v("Isometric", "view.standard", false, NO_OPT),
    v("Lasso", "select.lasso", false, NO_OPT),
    v("Layers", "layer.panel", false, OPT_LAYERS),
    v("Left", "view.standard", false, NO_OPT),
    v("Line", "curve.line", true, NO_OPT),
    v("Lock", "select.lock", false, NO_OPT),
    v("Loft", "surface.loft", false, NO_OPT),
    v("Move", "transform.move", true, NO_OPT),
    v("Opacity", "view.opacity", true, OPT_OPACITY),
    v("Open", "file.open", false, NO_OPT),
    v("Orthographic", "view.projection", false, NO_OPT),
    v("Outline", "view.outline", false, OPT_SHADOWS),
    v("Perspective", "view.projection", false, NO_OPT),
    v("Point", "curve.point", true, NO_OPT),
    v("Polyline", "curve.polyline", true, NO_OPT),
    v("Redo", "doc.redo", false, NO_OPT),
    v("Revolve", "surface.revolve", true, NO_OPT),
    v("Right", "view.standard", false, NO_OPT),
    v("Rotate", "transform.rotate", true, NO_OPT),
    v("Save", "file.save", false, NO_OPT),
    v("Screenshot", "view.screenshot", false, NO_OPT),
    v("Scale", "transform.scale", true, NO_OPT),
    v("Section", "view.section_plane", false, OPT_SECTION),
    v("Select All", "select.all", false, NO_OPT),
    v("Shaded", "view.display_mode", false, NO_OPT),
    v("ShadedEdges", "view.display_mode", false, NO_OPT),
    v("Shadows", "view.shadows", false, OPT_SHADOWS),
    v("Show", "select.show", false, NO_OPT),
    v("Sphere", "solid.sphere", true, NO_OPT),
    v("Stage", "", false, OPT_STAGE),
    v("Sweep1", "surface.sweep1", false, NO_OPT),
    v("Sweep2", "surface.sweep2", false, NO_OPT),
    v("Text", "text.add", true, NO_OPT),
    v("Top", "view.standard", false, NO_OPT),
    v("Torus", "solid.torus", true, NO_OPT),
    v("Undo", "doc.undo", false, NO_OPT),
    v("Unlock", "select.unlock", false, NO_OPT),
    v("View Names", "view.names", false, NO_OPT),
    v("Volume", "measure.volume", false, NO_OPT),
    v("Wave", "surface.wave", true, NO_OPT),
    v("Wireframe", "view.display_mode", false, NO_OPT),
    v("Xray", "view.display_mode", false, NO_OPT),
];

fn find_verb(head: &str) -> Option<&'static ClassicVerb> {
    let h = head.trim().to_ascii_lowercase();
    CLASSIC_VERBS
        .iter()
        .find(|c| c.name.to_ascii_lowercase() == h || (!c.dotted.is_empty() && c.dotted == h))
}

/// Clickable `(label, full_command_line)` option chips for the verb currently in `input`.
pub fn active_option_chips(input: &str) -> &'static [(&'static str, &'static str)] {
    let head = input.split_whitespace().next().unwrap_or("");
    if let Some(c) = find_verb(head) {
        return c.options;
    }
    if let Some(first) = completion_choices(input).first()
        && !input.trim().is_empty()
        && let Some(c) = find_verb(&first.display)
    {
        return c.options;
    }
    &[]
}

/// Ordered completion candidates matching classic Rhino/Session names and dotted IDs.
pub fn completion_choices(input: &str) -> Vec<CompletionItem> {
    let ts = input.trim_start();
    if let Some((head, tail)) = ts.split_once(char::is_whitespace)
        && let Some(c) = find_verb(head)
        && !c.options.is_empty()
    {
        let pat = tail.trim().to_ascii_lowercase();
        let opts: Vec<CompletionItem> = c
            .options
            .iter()
            .filter(|(lbl, _)| lbl.to_ascii_lowercase().starts_with(&pat))
            .map(|(_, line)| CompletionItem {
                display: (*line).to_owned(),
                insert: (*line).to_owned(),
                run_immediately: true,
            })
            .collect();
        if !opts.is_empty() {
            return opts;
        }
    }

    let q = ts.trim().to_ascii_lowercase();
    let compact_q: String = q.chars().filter(|c| !c.is_whitespace()).collect();
    let dotted_mode = q.contains('.');
    let mut out = Vec::new();

    if !dotted_mode {
        for c in CLASSIC_VERBS {
            let cn: String = c
                .name
                .chars()
                .filter(|ch| !ch.is_whitespace())
                .map(|ch| ch.to_ascii_lowercase())
                .collect();
            if compact_q.is_empty() || cn.starts_with(&compact_q) {
                let ins = if c.needs_args {
                    format!("{} ", c.name)
                } else {
                    c.name.to_owned()
                };
                out.push(CompletionItem {
                    display: c.name.to_owned(),
                    insert: ins,
                    run_immediately: !c.needs_args,
                });
            }
        }
    }

    for spec in COMMANDS {
        let short = spec.id.split('.').nth(1).unwrap_or(spec.id);
        let hit = if dotted_mode {
            spec.id.starts_with(&q) || spec.id.contains(&q)
        } else {
            !q.is_empty() && (short.starts_with(&q) || spec.id.starts_with(&q))
        };
        if hit && !out.iter().any(|item| item.display == spec.id) {
            let req = spec.params.iter().any(|p| p.required);
            let ins = if req {
                format!("{} ", spec.id)
            } else {
                spec.id.to_owned()
            };
            out.push(CompletionItem {
                display: spec.id.to_owned(),
                insert: ins,
                run_immediately: !req,
            });
        }
    }
    out.truncate(16);
    out
}

/// Resolve a submitted prompt line, completing unambiguous bare prefixes (`"Lay"` -> `"Layers"`).
pub fn resolve_submitted_line(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() || t.contains(char::is_whitespace) {
        return t.to_owned();
    }
    if find_verb(t).is_some() || find_command(&t.to_ascii_lowercase()).is_some() {
        return t.to_owned();
    }
    completion_choices(t)
        .into_iter()
        .find(|c| c.run_immediately)
        .map_or_else(|| t.to_owned(), |c| c.display)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_classic_session_names_dotted_ids_and_option_chips() {
        assert_eq!(completion_choices("Lay")[0].display, "Layers");
        assert_eq!(active_option_chips("Layers").len(), 3);
        assert_eq!(completion_choices("Layers ")[0].display, "Layers On");
        assert!(
            completion_choices("solid.b")
                .iter()
                .any(|c| c.display == "solid.box")
        );
        assert_eq!(resolve_submitted_line("Lay"), "Layers");
    }
}

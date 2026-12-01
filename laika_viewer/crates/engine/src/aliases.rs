//! Session Viewer & Rhino3D single-word and multi-word command alias tables.

const PHRASES: &[(&str, &str, &str)] = &[
    ("layers on", "layer.panel", "mode=on"),
    ("layers off", "layer.panel", "mode=off"),
    ("layers all", "layer.panel", "mode=all"),
    ("select all", "select.all", ""),
    ("view isometric", "view.standard", "iso"),
    ("view iso", "view.standard", "iso"),
    ("view top", "view.standard", "top"),
    ("view front", "view.standard", "front"),
    ("view right", "view.standard", "right"),
    ("view back", "view.standard", "back"),
    ("view bottom", "view.standard", "back"),
    ("view left", "view.standard", "left"),
    ("view orthographic", "view.projection", "true"),
    ("view ortho", "view.projection", "true"),
    ("view perspective", "view.projection", "false"),
    ("view persp", "view.projection", "false"),
];

pub fn resolve_phrase(trimmed: &str) -> Option<(&'static str, &'static str)> {
    let lower = trimmed.to_ascii_lowercase();
    PHRASES
        .iter()
        .find_map(|&(k, id, arg)| (k == lower).then_some((id, arg)))
}

pub fn resolve_alias(verb: &str) -> (&str, &'static str) {
    match verb {
        "layers" | "layer" => ("layer.panel", ""),
        "arctic" => ("view.arctic", ""),
        "shadows" | "shadow" | "ssao" => ("view.shadows", ""),
        "opacity" => ("view.opacity", ""),
        "grid" => ("view.grid", ""),
        "cplane" => ("view.cplane", ""),
        "section" => ("view.section_plane", ""),
        "shaded" => ("view.display_mode", "shaded"),
        "shaded_edges" | "shadededges" | "edges" => ("view.display_mode", "shaded_edges"),
        "wireframe" | "wire" => ("view.display_mode", "wireframe"),
        "xray" | "x-ray" => ("view.display_mode", "xray"),
        "fit" | "ze" | "zoomextents" => ("view.fit", ""),
        "iso" | "isometric" => ("view.standard", "iso"),
        "top" => ("view.standard", "top"),
        "front" => ("view.standard", "front"),
        "right" => ("view.standard", "right"),
        "back" | "bottom" => ("view.standard", "back"),
        "left" => ("view.standard", "left"),
        "ortho" | "orthographic" => ("view.projection", "true"),
        "persp" | "perspective" => ("view.projection", "false"),
        "box" => ("solid.box", ""),
        "cylinder" => ("solid.cylinder", ""),
        "sphere" => ("solid.sphere", ""),
        "cone" => ("solid.cone", ""),
        "torus" => ("solid.torus", ""),
        "element" => ("element.box", ""),
        "block_with_hole" | "blockwithhole" => ("solid.block_with_hole", ""),
        "cut_plane" | "cutplane" => ("solid.cut_plane", ""),
        "point" => ("curve.point", ""),
        "line" => ("curve.line", ""),
        "arc" => ("curve.arc", ""),
        "polyline" => ("curve.polyline", ""),
        "circle" => ("curve.circle", ""),
        "extrude" => ("surface.extrude", ""),
        "wave" => ("surface.wave", ""),
        "revolve" => ("surface.revolve", ""),
        "move" => ("transform.move", ""),
        "rotate" => ("transform.rotate", ""),
        "scale" => ("transform.scale", ""),
        "delete" | "del" => ("transform.delete", ""),
        "hide" => ("select.hide", ""),
        "show" => ("select.show", ""),
        "selall" => ("select.all", ""),
        "selnone" | "escape" | "esc" => ("select.clear", ""),
        "distance" | "dist" => ("measure.distance", ""),
        "volume" | "vol" => ("measure.volume", ""),
        "boundingbox" | "bbox" => ("measure.bounding_box", ""),
        "undo" => ("doc.undo", ""),
        "redo" => ("doc.redo", ""),
        "clear" => ("doc.clear", ""),
        "demo" => ("doc.demo_scene", ""),
        other => (other, ""),
    }
}

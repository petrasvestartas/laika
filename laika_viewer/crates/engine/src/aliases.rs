//! Case-insensitive multi-word Session Viewer & Rhino3D phrase resolver (`Nurbs Surface Loft`,
//! `Orient 3 Points`, `Select By Name`, `Layers On`, `Select Lasso`, `Quad Sphere`, `Box`, ...).

/// `(phrase, dotted_command_id, injected_arg_prefix)` resolved by longest compact prefix.
pub static PHRASE_ALIASES: &[(&str, &str, &str)] = &[
    // Layers & View
    ("Layers On", "layer.panel", "mode=on"),
    ("Layers Off", "layer.panel", "mode=off"),
    ("Layers All", "layer.panel", "mode=all"),
    ("Layers", "layer.panel", ""),
    ("Layer", "layer.panel", ""),
    ("View Isometric Back", "view.standard", "back"),
    ("View Isometric", "view.standard", "iso"),
    ("View Iso", "view.standard", "iso"),
    ("View Top", "view.standard", "top"),
    ("View Front", "view.standard", "front"),
    ("View Right", "view.standard", "right"),
    ("View Side", "view.standard", "right"),
    ("View Back", "view.standard", "back"),
    ("View Bottom", "view.standard", "back"),
    ("View Left", "view.standard", "left"),
    ("View Reset", "view.fit", ""),
    ("View Fit", "view.fit", ""),
    ("View Perspective", "view.projection", "false"),
    ("View Orthographic", "view.projection", "true"),
    ("View Ortho", "view.projection", "true"),
    ("View Shaded Edges", "view.display_mode", "shaded_edges"),
    ("View Show Edges", "view.display_mode", "shaded_edges"),
    ("View Hide Edges", "view.display_mode", "shaded"),
    ("View Shaded", "view.display_mode", "shaded"),
    ("View Wireframe Off", "view.display_mode", "shaded_edges"),
    ("View Wireframe On", "view.display_mode", "wireframe"),
    ("View Wireframe", "view.display_mode", "wireframe"),
    ("View Arctic", "view.arctic", ""),
    ("View Xray", "view.display_mode", "xray"),
    ("View Outline On", "view.outline", "true"),
    ("View Outline Off", "view.outline", "false"),
    ("View Outline", "view.outline", ""),
    ("View Hide Selected", "select.hide", ""),
    ("View Show All", "select.show", ""),
    ("Outline", "view.outline", ""),
    ("Arctic", "view.arctic", ""),
    ("Shadows", "view.shadows", ""),
    ("Shadow", "view.shadows", ""),
    ("SSAO", "view.shadows", ""),
    ("Opacity", "view.opacity", ""),
    ("Alpha", "view.opacity", ""),
    ("Grid Snap", "snap.grid", ""),
    ("Snap", "snap.mode", ""),
    ("Grid", "view.grid", ""),
    ("Shaded Edges", "view.display_mode", "shaded_edges"),
    ("Edges", "view.display_mode", "shaded_edges"),
    ("Shaded", "view.display_mode", "shaded"),
    ("Wireframe", "view.display_mode", "wireframe"),
    ("Wire", "view.display_mode", "wireframe"),
    ("Xray", "view.display_mode", "xray"),
    ("Zoom Extents", "view.fit", ""),
    ("Fit", "view.fit", ""),
    ("Ze", "view.fit", ""),
    ("Isometric", "view.standard", "iso"),
    ("Iso", "view.standard", "iso"),
    ("Top", "view.standard", "top"),
    ("Front", "view.standard", "front"),
    ("Right", "view.standard", "right"),
    ("Back", "view.standard", "back"),
    ("Bottom", "view.standard", "back"),
    ("Left", "view.standard", "left"),
    ("Orthographic", "view.projection", "true"),
    ("Ortho", "view.projection", "true"),
    ("Perspective", "view.projection", "false"),
    ("Persp", "view.projection", "false"),
    ("Construction Plane", "view.cplane", ""),
    ("CPlane", "view.cplane", ""),
    ("Clipping Plane Off", "view.section_plane", "enabled=false"),
    ("Clipping Plane On", "view.section_plane", "enabled=true"),
    ("Clipping Plane", "view.section_plane", ""),
    ("Section", "view.section_plane", ""),
    // Solids
    ("Block With Hole", "solid.block_with_hole", ""),
    ("Cut Plane", "solid.cut_plane", ""),
    ("Pyramid Mesh", "solid.pyramid", "mesh=true"),
    ("Pyramid Brep", "solid.pyramid", "mesh=false"),
    ("Pyramid", "solid.pyramid", ""),
    ("Tetrahedron Mesh", "solid.tetrahedron", "mesh=true"),
    ("Tetrahedron Brep", "solid.tetrahedron", "mesh=false"),
    ("Tetrahedron", "solid.tetrahedron", ""),
    ("Octahedron Mesh", "solid.octahedron", "mesh=true"),
    ("Octahedron Brep", "solid.octahedron", "mesh=false"),
    ("Octahedron", "solid.octahedron", ""),
    ("Dodecahedron Mesh", "solid.dodecahedron", "mesh=true"),
    ("Dodecahedron Brep", "solid.dodecahedron", "mesh=false"),
    ("Dodecahedron", "solid.dodecahedron", ""),
    ("Icosahedron Mesh", "solid.icosahedron", "mesh=true"),
    ("Icosahedron Brep", "solid.icosahedron", "mesh=false"),
    ("Icosahedron", "solid.icosahedron", ""),
    ("Quad Sphere Mesh", "solid.quad_sphere", ""),
    ("Quad Sphere", "solid.quad_sphere", ""),
    ("Capsule Mesh", "solid.capsule", ""),
    ("Capsule", "solid.capsule", ""),
    ("Box", "solid.box", ""),
    ("Bo", "solid.box", ""),
    ("Cylinder", "solid.cylinder", ""),
    ("Sphere", "solid.sphere", ""),
    ("Cone", "solid.cone", ""),
    ("Torus", "solid.torus", ""),
    // Curves
    ("Nurbs Curve Circle", "curve.circle", ""),
    ("Nurbs Curve Ellipse", "curve.ellipse", ""),
    ("Nurbs Curve Arc", "curve.arc", ""),
    ("Nurbs Curve Parabola", "curve.parabola", ""),
    ("Circle", "curve.circle", ""),
    ("Ellipse", "curve.ellipse", ""),
    ("Arc", "curve.arc", ""),
    ("Parabola", "curve.parabola", ""),
    ("Polyline", "curve.polyline", ""),
    ("Curve", "curve.nurbs", ""),
    ("Close", "curve.close", ""),
    ("Arrowhead", "edit.arrowhead", ""),
    ("Arrow", "curve.arrow", ""),
    ("Line", "curve.line", ""),
    ("Point", "curve.point", ""),
    // Surfaces
    ("Nurbs Surface Loft Smooth", "surface.loft", "style=smooth"),
    ("Nurbs Surface Loft Straight", "surface.loft", "style=straight"),
    ("Nurbs Surface Loft", "surface.loft", ""),
    ("Loft Closed", "surface.loft", "closed=true"),
    ("Loft Open", "surface.loft", "closed=false"),
    ("Loft", "surface.loft", ""),
    ("Nurbs Surface Sweep1", "surface.sweep1", ""),
    ("Sweep1", "surface.sweep1", ""),
    ("Nurbs Surface Sweep2", "surface.sweep2", ""),
    ("Sweep2", "surface.sweep2", ""),
    ("Nurbs Surface Network", "surface.network", ""),
    ("Nurbs Nurbs Network", "surface.network", ""),
    ("Network Srf", "surface.network", ""),
    ("Nurbs Surface 4 Points", "surface.four_points", ""),
    ("Srf Pt", "surface.four_points", ""),
    ("Nurbs Surface Revolve", "surface.revolve", ""),
    ("Revolve", "surface.revolve", ""),
    ("Extrude", "surface.extrude", ""),
    ("Wave", "surface.wave", ""),
    // Transform, Edit, Group & Graph
    ("Orient 3 Points", "transform.orient3", ""),
    ("Orient 3 Pt", "transform.orient3", ""),
    ("Copy", "transform.copy", ""),
    ("Move", "transform.move", ""),
    ("M", "transform.move", ""),
    ("Rotate", "transform.rotate", ""),
    ("Rot", "transform.rotate", ""),
    ("Scale", "transform.scale", ""),
    ("S", "transform.scale", ""),
    ("Delete", "transform.delete", ""),
    ("Del", "transform.delete", ""),
    ("Explode", "edit.explode", ""),
    ("Trim", "edit.trim", ""),
    ("Extend Distance", "edit.extend", ""),
    ("Extend", "edit.extend", ""),
    ("Split", "edit.split", ""),
    ("Project To Plane", "edit.project", ""),
    ("Project", "edit.project", ""),
    ("Add Group", "group.add", ""),
    ("Add Edge", "graph.add_edge", ""),
    // Selection, Element, Measure & Doc
    ("Select By Name", "select.by_name", ""),
    ("Select Small", "select.small", ""),
    ("Select Lasso", "select.lasso", ""),
    ("Sel Lasso", "select.lasso", ""),
    ("Lasso", "select.lasso", ""),
    ("Select All", "select.all", ""),
    ("Sel All", "select.all", ""),
    ("Select Clear", "select.clear", ""),
    ("Select None", "select.clear", ""),
    ("Sel None", "select.clear", ""),
    ("Select Object", "select.mode", "object"),
    ("Select Edge", "select.mode", "edge"),
    ("Select Face", "select.mode", "face"),
    ("Select Controls", "select.mode", "controls"),
    ("Select Points", "select.mode", "controls"),
    ("Escape", "select.clear", ""),
    ("Esc", "select.clear", ""),
    ("Lock Off", "select.unlock", ""),
    ("Lock Unlock", "select.unlock", ""),
    ("Unlock", "select.unlock", ""),
    ("Lock", "select.lock", ""),
    ("Hide", "select.hide", ""),
    ("Show", "select.show", ""),
    ("Object", "select.mode", "object"),
    ("Edge", "select.mode", "edge"),
    ("Face", "select.mode", "face"),
    ("Points On", "select.mode", "controls"),
    ("Points Off", "select.mode", "object"),
    ("Controls", "select.mode", "controls"),
    ("Points", "select.mode", "controls"),
    ("Element Attributes", "element.attributes", ""),
    ("Element Interactions", "element.interactions", ""),
    ("Element", "element.box", ""),
    ("Measure Distance", "measure.distance", ""),
    ("Distance", "measure.distance", ""),
    ("Dist", "measure.distance", ""),
    ("Length BoundingBox", "measure.length_bbox", ""),
    ("BoundingBox", "measure.bounding_box", ""),
    ("Bbox", "measure.bounding_box", ""),
    ("Report", "measure.bounding_box", ""),
    ("Length", "measure.length", ""),
    ("Area", "measure.area", ""),
    ("Volume", "measure.volume", ""),
    ("Vol", "measure.volume", ""),
    ("Undo", "doc.undo", ""),
    ("Redo", "doc.redo", ""),
    ("Clear", "doc.clear", ""),
    ("Demo", "doc.demo_scene", ""),
    ("Save", "file.save", ""),
    ("Open", "file.open", ""),
    ("Import", "file.import", ""),
    ("Export Obj", "file.export_obj", ""),
    ("Export", "file.export_obj", ""),
    ("Screenshot", "view.screenshot", ""),
    ("Snap Png", "view.screenshot", ""),
];

fn compact(s: &str) -> String {
    s.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn spells(phrase: &str, words: &[&str]) -> Option<(usize, usize)> {
    let target = compact(phrase);
    let total = target.len();
    let mut rem = target.as_str();
    for (i, &w) in words.iter().enumerate() {
        if w.contains([',', '<', '=', '{', '"', '\'']) {
            return None;
        }
        let cw = compact(w);
        if cw.is_empty() {
            return None;
        }
        rem = rem.strip_prefix(cw.as_str())?;
        if rem.is_empty() {
            return Some((i + 1, total));
        }
    }
    None
}

/// Resolve a raw command line into `(dotted_id_or_head, argument_tail)`.
pub fn resolve_command_head(trimmed: &str) -> (&str, String) {
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    let Some(&first) = words.first() else {
        return ("", String::new());
    };
    if first.contains('.') {
        return (first, trimmed[first.len()..].trim().to_owned());
    }
    let best = PHRASE_ALIASES
        .iter()
        .filter_map(|&(phrase, id, prefix)| {
            let (n_words, n_chars) = spells(phrase, &words)?;
            Some((n_chars, n_words, id, prefix))
        })
        .max_by_key(|&(n_chars, n_words, _, _)| (n_chars, n_words));
    let Some((_, n_words, id, prefix)) = best else {
        return (first, trimmed[first.len()..].trim().to_owned());
    };
    let tail = slice_after_n_words(trimmed, n_words);
    let combined = match (prefix.is_empty(), tail.is_empty()) {
        (true, _) => tail.to_owned(),
        (false, true) => prefix.to_owned(),
        (false, false) => format!("{prefix} {tail}"),
    };
    (id, combined)
}

fn slice_after_n_words(s: &str, n: usize) -> &str {
    let mut rest = s.trim_start();
    for _ in 0..n {
        let Some(idx) = rest.find(char::is_whitespace) else {
            return "";
        };
        rest = rest[idx..].trim_start();
    }
    rest.trim()
}

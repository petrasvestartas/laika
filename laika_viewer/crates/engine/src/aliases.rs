//! Case-insensitive multi-word phrase resolver (`Nurbs Surface Loft`, `Orient 3 Points`, `Rendered`).

/// `(phrase, dotted_command_id, injected_arg_prefix)` resolved by longest compact prefix.
pub static PHRASE_ALIASES: &[(&str, &str, &str)] = &[
    ("Layers On", "layer.panel", "mode=on"),
    ("Layers Off", "layer.panel", "mode=off"),
    ("Layers All", "layer.panel", "mode=all"),
    ("Layer On", "layer.panel", "mode=on"),
    ("Layer Off", "layer.panel", "mode=off"),
    ("Layer All", "layer.panel", "mode=all"),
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
    ("View Show Edges", "view.edges", "true"),
    ("View Hide Edges", "view.edges", "false"),
    ("View Shaded", "view.display_mode", "shaded"),
    ("View Wireframe Off", "view.display_mode", "shaded_edges"),
    ("View Wireframe On", "view.display_mode", "wireframe"),
    ("View Wireframe", "view.display_mode", "wireframe"),
    ("View Arctic", "view.arctic", ""),
    ("View Xray", "view.display_mode", "xray"),
    ("View Outline On", "view.outline", "true"),
    ("View Outline Off", "view.outline", "false"),
    ("View Outline", "view.outline", ""),
    ("View Lighting", "view.lighting", ""),
    ("Lighting", "view.lighting", ""),
    ("View EDL", "view.edl", ""),
    ("EDL", "view.edl", ""),
    ("View Backfaces", "view.backfaces", ""),
    ("View Point Size", "view.point_size", ""),
    ("View Names On", "view.names", "true"),
    ("View Names Off", "view.names", "false"),
    ("View Names", "view.names", ""),
    ("Names", "view.names", ""),
    ("Text", "text.add", ""),
    ("View Hide Selected", "select.hide", ""),
    ("View Show All", "select.show", ""),
    ("Outline", "view.outline", ""),
    ("Arctic", "view.arctic", ""),
    ("Shadows", "view.shadows", ""),
    ("Shadow", "view.shadows", ""),
    ("SSAO", "view.shadows", ""),
    ("Opacity", "view.opacity", ""),
    ("Object Alpha", "edit.alpha", ""),
    ("Alpha", "view.opacity", ""),
    ("Edge Color", "edit.color", "edge=true"),
    ("Color", "edit.color", ""),
    ("Grid Snap", "snap.grid", ""),
    ("Snap", "snap.mode", ""),
    ("Grid", "view.grid", ""),
    ("Default", "view.display_mode", "default"),
    ("Flat", "view.display_mode", "flat"),
    ("Shaded Edges", "view.display_mode", "shaded_edges"),
    ("Edges", "view.display_mode", "shaded_edges"),
    ("Shaded", "view.display_mode", "shaded"),
    ("Wireframe", "view.display_mode", "wireframe"),
    ("Wire", "view.display_mode", "wireframe"),
    ("Xray", "view.display_mode", "xray"),
    ("Realistic", "view.display_mode", "realistic"),
    ("Rendered", "view.display_mode", "realistic"),
    ("Zoom Extents", "view.fit", ""),
    ("Fit", "view.fit", ""),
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
    ("Section", "view.section_plane", ""),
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
    ("Quad Sphere", "solid.quad_sphere", ""),
    ("Capsule", "solid.capsule", ""),
    ("Box", "solid.box", ""),
    ("Cylinder", "solid.cylinder", ""),
    ("Sphere", "solid.sphere", ""),
    ("Cone", "solid.cone", ""),
    ("Torus", "solid.torus", ""),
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
    ("Nurbs Surface Loft Smooth", "surface.loft", "style=smooth"),
    (
        "Nurbs Surface Loft Straight",
        "surface.loft",
        "style=straight",
    ),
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
    ("Extend", "edit.extend", ""),
    ("Split", "edit.split", ""),
    ("Project To Plane", "edit.project", ""),
    ("Project", "edit.project", ""),
    ("Add Group", "group.add", ""),
    ("Add Edge", "graph.add_edge", ""),
    ("Select By Name", "select.by_name", ""),
    ("Select Small", "select.small", ""),
    ("Select Lasso", "select.lasso", ""),
    ("Sel Lasso", "select.lasso", ""),
    ("Lasso", "select.lasso", ""),
    ("Select All", "select.all", ""),
    ("Sel All", "select.all", ""),
    ("Select Clear", "select.clear", ""),
    ("Select None", "select.clear", ""),
    ("Select Object", "select.mode", "object"),
    ("Select Edge", "select.mode", "edge"),
    ("Select Face", "select.mode", "face"),
    ("Select Controls", "select.mode", "controls"),
    ("Select Points", "select.mode", "controls"),
    ("Escape", "select.clear", ""),
    ("Esc", "select.clear", ""),
    ("Lock Off", "select.unlock", ""),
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
    ("Element Features", "element.interactions", ""),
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
    let letters = s.chars().filter(char::is_ascii_alphanumeric);
    letters.map(|c| c.to_ascii_lowercase()).collect()
}

fn spells(phrase: &str, words: &[&str]) -> Option<(usize, usize)> {
    let target = compact(phrase);
    let mut rem = target.as_str();
    for (i, &w) in words.iter().enumerate() {
        let letters = compact(w);
        if letters.is_empty() || w.contains([',', '<', '=', '{', '"', '\'']) {
            return None;
        }
        rem = rem.strip_prefix(letters.as_str())?;
        if rem.is_empty() {
            return Some((i + 1, target.len()));
        }
    }
    None
}

pub fn resolve_command_head(line: &str) -> (&str, String) {
    let trimmed = line.trim();
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    let Some(&first) = words.first() else {
        return ("", String::new());
    };
    if first.contains('.') {
        return (first, trimmed[first.len()..].trim().to_owned());
    }
    // Most letters wins, then most words; `>=` lets the later row win a tie.
    let mut best = (0, 0, "", "");
    for &(phrase, id, prefix) in PHRASE_ALIASES {
        if let Some((word_count, letter_count)) = spells(phrase, &words)
            && (letter_count, word_count) >= (best.0, best.1)
        {
            best = (letter_count, word_count, id, prefix);
        }
    }
    let (_, word_count, id, prefix) = best;
    if word_count == 0 {
        return (first, trimmed[first.len()..].trim().to_owned());
    }
    let mut tail = trimmed;
    for word in &words[..word_count] {
        tail = &tail.trim_start()[word.len()..];
    }
    // The outer trim drops the joining space when `prefix` or `tail` is empty.
    let rest = format!("{prefix} {}", tail.trim());
    (id, rest.trim().to_owned())
}

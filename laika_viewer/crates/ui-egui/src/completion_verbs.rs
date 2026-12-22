//! Static classic Rhino3D / Session Viewer verb table (`CLASSIC_VERBS`) and inline
//! clickable option chips (`OPT_*`) for the Command Dock.

pub(crate) struct ClassicVerb {
    pub name: &'static str,
    pub dotted: &'static str,
    pub needs_args: bool,
    pub options: &'static [(&'static str, &'static str)],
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
const OPT_CLIP: &[(&str, &str)] = &[
    ("XY", "Clipping Plane XY"),
    ("YZ", "Clipping Plane YZ"),
    ("ZX", "Clipping Plane ZX"),
    ("Flip", "Clipping Plane Flip"),
    ("Off", "Clipping Plane Off"),
];

pub(crate) const CLASSIC_VERBS: &[ClassicVerb] = &[
    v("Arc", "curve.arc", true, NO_OPT),
    v("Arctic", "view.arctic", false, OPT_ARCTIC),
    v("Array", "array.create", false, NO_OPT),
    v("Back", "view.standard", false, NO_OPT),
    v("BlockWithHole", "solid.block_with_hole", true, NO_OPT),
    v("BoundingBox", "measure.bounding_box", false, NO_OPT),
    v("Box", "solid.box", true, NO_OPT),
    v("Circle", "curve.circle", true, NO_OPT),
    v("Clear", "doc.clear", false, NO_OPT),
    v("ClippingPlane", "clip.add", false, OPT_CLIP),
    v("Cone", "solid.cone", true, NO_OPT),
    v("ConvertToArray", "array.convert", false, NO_OPT),
    v("Copy", "transform.copy", true, NO_OPT),
    v("CPlane", "view.cplane", false, OPT_CPLANE),
    v("CutPlane", "solid.cut_plane", true, NO_OPT),
    v("Cylinder", "solid.cylinder", true, NO_OPT),
    v("Default", "view.display_mode", false, NO_OPT),
    v("Delete", "transform.delete", false, NO_OPT),
    v("Demo", "doc.demo_scene", false, NO_OPT),
    v("Distance", "measure.distance", true, NO_OPT),
    v("Element", "element.box", true, NO_OPT),
    v("Escape", "select.clear", false, NO_OPT),
    v("Explode", "edit.explode", false, NO_OPT),
    v("Extrude", "surface.extrude", true, NO_OPT),
    v("Fit", "view.fit", false, NO_OPT),
    v("Flat", "view.display_mode", false, NO_OPT),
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
    v("Realistic", "view.display_mode", false, NO_OPT),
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

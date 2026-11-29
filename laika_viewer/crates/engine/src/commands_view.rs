//! Camera, Arctic/shadow display-style, opacity, section-plane, `CPlane`, and SI
//! `measure.*` engine commands (`view.*`, `measure.*`).

use crate::commands_edit::target_ids;
use crate::commands_solids::req_vec3;
use crate::spec::{CommandOutput, ParamSpec};
use laika_rs::Geometry;
use laika_viewer_doc::Document;
use laika_viewer_geometry::{CPlane, StandardView};
use laika_viewer_model::{EntityId, Error, MM_PER_METRE, Result, VolumeM3, ensure_finite};
use laika_viewer_render::DisplayStyle;
use serde_json::{Value, json};

pub const P_VIEW_STD: &[ParamSpec] = &[ParamSpec::req(
    "preset",
    "string",
    "iso | top | front | right | back | left",
)];
pub const P_VIEW_STYLE: &[ParamSpec] = &[ParamSpec::req(
    "style",
    "string",
    "shaded_edges | shaded | wireframe | arctic | xray",
)];
pub const P_VIEW_PROJ: &[ParamSpec] = &[ParamSpec::req(
    "orthographic",
    "bool",
    "true = Ortho, false = Persp",
)];
pub const P_OPT_BOOL: &[ParamSpec] = &[ParamSpec::opt("enabled", "bool", "Optional on/off toggle")];
pub const P_OPACITY: &[ParamSpec] = &[ParamSpec::req(
    "opacity",
    "f64",
    "Surface opacity in [0.05, 1.0]",
)];
pub const P_SECTION: &[ParamSpec] = &[
    ParamSpec::req("enabled", "bool", "Enable section cut"),
    ParamSpec::opt("z_mm", "f64", "Horizontal cut height Z (mm)"),
];
pub const P_CPLANE: &[ParamSpec] = &[ParamSpec::req("plane", "string", "xy | xz | yz")];
pub const P_DIST: &[ParamSpec] = &[
    ParamSpec::req("a", "vec3", "First point [x,y,z] mm"),
    ParamSpec::req("b", "vec3", "Second point [x,y,z] mm"),
];

fn view_out(id: &str, msg: impl Into<String>, data: Value) -> Result<CommandOutput> {
    Ok(CommandOutput {
        command_id: id.to_owned(),
        message: msg.into(),
        created: Vec::new(),
        data,
    })
}

pub fn cmd_view_fit(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    let bounds = doc.selection_or_scene_bounds();
    doc.camera.fit_bounds(&bounds, 16.0 / 9.0)?;
    view_out(
        "view.fit",
        "Framed camera to scene bounds",
        json!({ "distance_m": doc.camera.distance_m }),
    )
}

pub fn cmd_view_standard(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let p = args.get("preset").and_then(Value::as_str).unwrap_or("iso");
    let view = match p.to_ascii_lowercase().as_str() {
        "iso" | "isometric" => StandardView::Isometric,
        "top" => StandardView::Top,
        "front" => StandardView::Front,
        "right" => StandardView::Right,
        "back" | "bottom" => StandardView::Back,
        "left" => StandardView::Left,
        other => return Err(Error::invalid(format!("unknown view preset `{other}`"))),
    };
    doc.camera.set_standard_view(view);
    let name = format!("{view:?}");
    view_out(
        "view.standard",
        format!("Camera preset: {name}"),
        json!({ "preset": name }),
    )
}

pub fn cmd_view_projection(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let ortho = args
        .get("orthographic")
        .and_then(Value::as_bool)
        .unwrap_or(!doc.camera.orthographic);
    doc.camera.orthographic = ortho;
    let label = if ortho { "Orthographic" } else { "Perspective" };
    view_out(
        "view.projection",
        format!("Projection: {label}"),
        json!({ "orthographic": ortho }),
    )
}

pub fn cmd_view_display_mode(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let raw = args
        .get("style")
        .and_then(Value::as_str)
        .unwrap_or("shaded_edges");
    doc.display.style = match raw.to_ascii_lowercase().as_str() {
        "shaded_edges" => DisplayStyle::ShadedEdges,
        "shaded" => DisplayStyle::Shaded,
        "wireframe" => DisplayStyle::Wireframe,
        "arctic" => DisplayStyle::Arctic,
        "xray" => DisplayStyle::XRay,
        other => return Err(Error::invalid(format!("unknown display style `{other}`"))),
    };
    let s = format!("{:?}", doc.display.style);
    view_out(
        "view.display_mode",
        format!("Display style: {s}"),
        json!({ "style": s }),
    )
}

pub fn cmd_view_arctic(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let on = toggle(args, doc.display.style == DisplayStyle::Arctic);
    doc.display.style = [DisplayStyle::ShadedEdges, DisplayStyle::Arctic][usize::from(on)];
    let msg = ["Arctic Off", "Arctic On (GTAO, contact shadows, outline)"][usize::from(on)];
    view_out("view.arctic", msg, json!({ "arctic": on }))
}

pub fn cmd_view_shadows(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let on = toggle(args, doc.display.shadows);
    doc.display.shadows = on;
    let msg = if on { "Shadows On" } else { "Shadows Off" };
    view_out("view.shadows", msg, json!({ "shadows": on }))
}

/// `Outline On|Off`: the black silhouette around every solid, in any display style.
pub fn cmd_view_outline(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let on = toggle(args, doc.display.uses_outline());
    doc.display.outline = Some(on);
    let msg = if on { "Outline On" } else { "Outline Off" };
    view_out("view.outline", msg, json!({ "outline": on }))
}

/// `enabled` when given, else the opposite of `current`.
fn toggle(args: &Value, current: bool) -> bool {
    args.get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(!current)
}

pub fn cmd_view_opacity(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let raw = args
        .get("opacity")
        .and_then(Value::as_f64)
        .ok_or_else(|| Error::invalid("missing `opacity` in [0.05, 1.0]"))?;
    ensure_finite(raw, "opacity")?;
    if !(0.05..=1.0).contains(&raw) {
        return Err(Error::out_of_bounds("`opacity` must be in [0.05, 1.0]"));
    }
    doc.display.opacity = raw as f32;
    view_out(
        "view.opacity",
        format!("Surface opacity: {:.0}%", raw * 100.0),
        json!({ "opacity": doc.display.opacity }),
    )
}

pub fn cmd_view_grid(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let on = toggle(args, doc.display.show_grid);
    doc.display.show_grid = on;
    let msg = if on {
        "CPlane Grid On"
    } else {
        "CPlane Grid Off"
    };
    view_out("view.grid", msg, json!({ "show_grid": on }))
}

pub fn cmd_view_section_plane(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let on = args
        .get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if on {
        let z_mm = args.get("z_mm").and_then(Value::as_f64).unwrap_or(320.0);
        ensure_finite(z_mm, "z_mm")?;
        doc.display.section_plane = Some([0.0, 0.0, -1.0, z_mm]);
        view_out(
            "view.section_plane",
            format!("Section cut active at Z = {z_mm} mm"),
            json!({ "enabled": true, "z_mm": z_mm }),
        )
    } else {
        doc.display.section_plane = None;
        view_out(
            "view.section_plane",
            "Section cut disabled",
            json!({ "enabled": false }),
        )
    }
}

pub fn cmd_view_cplane(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let preset = args.get("plane").and_then(Value::as_str).unwrap_or("xy");
    doc.cplane = match preset.to_ascii_lowercase().as_str() {
        "xy" | "world_xy" => CPlane::world_xy(),
        "xz" | "world_xz" => CPlane::world_xz(),
        "yz" | "world_yz" => CPlane::world_yz(),
        other => return Err(Error::invalid(format!("unknown CPlane `{other}`"))),
    };
    let name = doc.cplane.name.clone();
    view_out(
        "view.cplane",
        format!("Active CPlane: {name}"),
        json!({ "cplane": name }),
    )
}

pub fn cmd_measure_distance(_doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let (a, b) = (req_vec3(args, "a")?, req_vec3(args, "b")?);
    let d = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
    view_out(
        "measure.distance",
        format!("Distance = {d:.3} mm ({:.4} m)", d / MM_PER_METRE),
        json!({ "distance_mm": d, "distance_m": d / MM_PER_METRE }),
    )
}

pub fn cmd_measure_volume(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let ids = target_ids(doc, args);
    let check_ids: Vec<EntityId> = if ids.is_empty() {
        doc.records.iter().map(|r| r.id).collect()
    } else {
        ids
    };
    let world_xforms = doc.session.world_xforms();
    let mut total_mm3 = 0.0;
    for id in check_ids {
        if let Some(rec) = doc.record(id)
            && let Some(geo) = doc.session.get_object(&rec.guid)
        {
            let local_mm3 = match geo {
                Geometry::BRep(b) => b.volume().abs(),
                Geometry::Mesh(m) => m.volume().abs(),
                Geometry::Element(e) => e.element_geometry_brep().volume().abs(),
                _ => 0.0,
            };
            total_mm3 += local_mm3 * world_xforms.get(&rec.guid).map_or(1.0, xform_abs_det3);
        }
    }
    let vol = VolumeM3::from_mm3(total_mm3)?;
    view_out(
        "measure.volume",
        format!("Volume = {:.6} m^3 ({total_mm3:.1} mm^3)", vol.0),
        json!({ "volume_m3": vol.0, "volume_mm3": total_mm3 }),
    )
}

pub fn cmd_measure_bounding_box(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    let b = doc.selection_or_scene_bounds();
    if !b.is_valid() {
        return Err(Error::invalid("no visible geometry for bounding box"));
    }
    let (mn, mx) = (b.min_point(), b.max_point());
    let (dx, dy, dz) = (mx[0] - mn[0], mx[1] - mn[1], mx[2] - mn[2]);
    view_out(
        "measure.bounding_box",
        format!("BBox = [{dx:.1}, {dy:.1}, {dz:.1}] mm"),
        json!({
            "size_mm": [dx, dy, dz],
            "size_m": [dx / MM_PER_METRE, dy / MM_PER_METRE, dz / MM_PER_METRE],
        }),
    )
}

fn xform_abs_det3(xf: &laika_rs::Xform) -> f64 {
    let m = &xf.m;
    let det = m[0] * (m[5] * m[10] - m[6] * m[9]) - m[4] * (m[1] * m[10] - m[2] * m[9])
        + m[8] * (m[1] * m[6] - m[2] * m[5]);
    if det.is_finite() { det.abs() } else { 1.0 }
}

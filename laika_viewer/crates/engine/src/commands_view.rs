//! Camera, Arctic/shadow display-style, opacity, section-plane, `CPlane`, and SI
//! `measure.*` engine commands (`view.*`, `measure.*`).

use crate::commands_edit::target_ids;
pub use crate::commands_measure_ext::{P_DIST, cmd_measure_bounding_box, cmd_measure_distance};
use crate::spec::{CommandOutput, ParamSpec, req_f64};
use laika_rs::Geometry;
use laika_viewer_doc::Document;
use laika_viewer_geometry::{CPlane, StandardView};
use laika_viewer_model::{EntityId, Error, Result, VolumeM3, ensure_finite};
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
    "default (shaded_edges) | flat | shaded | wireframe | arctic | xray | realistic (rendered)",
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

fn view_out(id: &str, msg: impl Into<String>, data: Value) -> Result<CommandOutput> {
    Ok(CommandOutput::ok(id, msg, data))
}

pub fn cmd_view_fit(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    let bounds = doc.selection_or_scene_bounds();
    let aspect = if doc.display.viewport_aspect.is_finite() && doc.display.viewport_aspect > 0.05 {
        doc.display.viewport_aspect
    } else {
        16.0 / 9.0
    };
    doc.camera.fit_bounds(&bounds, aspect)?;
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
    let name = raw.to_ascii_lowercase();
    let style = match name.as_str() {
        "default" | "shaded_edges" | "flat" => DisplayStyle::ShadedEdges,
        "shaded" => DisplayStyle::Shaded,
        "wireframe" => DisplayStyle::Wireframe,
        "arctic" => DisplayStyle::Arctic,
        "xray" => DisplayStyle::XRay,
        "realistic" | "rendered" => DisplayStyle::Realistic,
        other => return Err(Error::invalid(format!("unknown display style `{other}`"))),
    };
    // Arctic brings its own outlines and takes them away again.
    if style == DisplayStyle::Arctic {
        doc.display.outlines = true;
    } else if doc.display.style == DisplayStyle::Arctic {
        doc.display.outlines = false;
    }
    doc.display.style = style;
    doc.display.lighting = name != "flat";
    let s = match name.as_str() {
        "flat" => "Flat".to_owned(),
        _ => format!("{style:?}"),
    };
    view_out(
        "view.display_mode",
        format!("Display style: {s}"),
        json!({ "style": s }),
    )
}

pub fn cmd_view_arctic(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let on = args
        .get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(doc.display.style != DisplayStyle::Arctic);
    if on {
        doc.display.style = DisplayStyle::Arctic;
        doc.display.outlines = true;
        if doc.display.outline_px <= 0.0 {
            doc.display.outline_px = 0.5;
        }
    } else {
        doc.display.style = DisplayStyle::ShadedEdges;
        doc.display.outlines = false;
    }
    let msg = if on {
        "Arctic On (GTAO + ground contact shadows)"
    } else {
        "Arctic Off"
    };
    view_out(
        "view.arctic",
        msg,
        json!({ "arctic": on, "outlines": doc.display.outlines }),
    )
}

pub fn cmd_view_shadows(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let on = args
        .get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(!doc.display.shadows);
    doc.display.shadows = on;
    view_out(
        "view.shadows",
        if on { "Shadows On" } else { "Shadows Off" },
        json!({ "shadows": on }),
    )
}

pub fn cmd_view_opacity(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let raw = req_f64(args, "opacity", "missing `opacity` in [0.05, 1.0]")?;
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
    let on = args
        .get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(!doc.display.show_grid);
    doc.display.show_grid = on;
    let msg = if on {
        "CPlane Grid On"
    } else {
        "CPlane Grid Off"
    };
    view_out("view.grid", msg, json!({ "show_grid": on }))
}

pub fn cmd_view_section_plane(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    if args
        .get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        let z = args.get("z_mm").and_then(Value::as_f64).unwrap_or(320.0);
        ensure_finite(z, "z_mm")?;
        doc.display.section_plane = Some([0.0, 0.0, -1.0, z]);
        view_out(
            "view.section_plane",
            format!("Section cut active at Z = {z} mm"),
            json!({ "enabled": true, "z_mm": z }),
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
            let v = match geo {
                Geometry::BRep(b) => b.volume().abs(),
                Geometry::Mesh(m) => m.volume().abs(),
                Geometry::Element(e) => e.element_geometry_brep().volume().abs(),
                _ => 0.0,
            };
            total_mm3 += v * world_xforms.get(&rec.guid).map_or(1.0, xform_abs_det3);
        }
    }
    let vol = VolumeM3::from_mm3(total_mm3)?;
    view_out(
        "measure.volume",
        format!("Volume = {:.6} m^3 ({total_mm3:.1} mm^3)", vol.0),
        json!({ "volume_m3": vol.0, "volume_mm3": total_mm3 }),
    )
}

fn xform_abs_det3(xf: &laika_rs::Xform) -> f64 {
    let m = &xf.m;
    let det = m[0] * (m[5] * m[10] - m[6] * m[9]) - m[4] * (m[1] * m[10] - m[2] * m[9])
        + m[8] * (m[1] * m[6] - m[2] * m[5]);
    if det.is_finite() { det.abs() } else { 1.0 }
}

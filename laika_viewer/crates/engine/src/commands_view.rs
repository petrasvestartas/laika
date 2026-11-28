//! Camera, display-style, section-plane, `CPlane`, and SI `measure.*` engine commands.

use crate::commands_edit::target_ids;
use crate::commands_solids::req_vec3;
use crate::spec::{CommandOutput, ParamSpec};
use laika_rs::Geometry;
use laika_viewer_doc::Document;
use laika_viewer_geometry::{CPlane, StandardView};
use laika_viewer_model::{EntityId, Error, Result, VolumeM3, ensure_finite};
use laika_viewer_render::DisplayStyle;
use serde_json::{Value, json};

pub const P_VIEW_STD: &[ParamSpec] = &[ParamSpec {
    name: "preset",
    kind: "string",
    required: true,
    description: "iso | top | front | right | back | left",
}];

pub const P_VIEW_STYLE: &[ParamSpec] = &[ParamSpec {
    name: "style",
    kind: "string",
    required: true,
    description: "shaded_edges | shaded | wireframe | arctic | xray",
}];

pub const P_VIEW_PROJ: &[ParamSpec] = &[ParamSpec {
    name: "orthographic",
    kind: "bool",
    required: true,
    description: "true for Orthographic, false for Perspective",
}];

pub const P_SECTION: &[ParamSpec] = &[
    ParamSpec {
        name: "enabled",
        kind: "bool",
        required: true,
        description: "Enable section cut",
    },
    ParamSpec {
        name: "z_mm",
        kind: "f64",
        required: false,
        description: "Horizontal cut height Z (mm)",
    },
];

pub const P_DIST: &[ParamSpec] = &[
    ParamSpec {
        name: "a",
        kind: "vec3",
        required: true,
        description: "First point [x,y,z] mm",
    },
    ParamSpec {
        name: "b",
        kind: "vec3",
        required: true,
        description: "Second point [x,y,z] mm",
    },
];

pub fn cmd_view_fit(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    let bounds = doc.selection_or_scene_bounds();
    doc.camera.fit_bounds(&bounds, 16.0 / 9.0)?;
    Ok(CommandOutput {
        command_id: "view.fit".to_owned(),
        message: "Framed camera to scene bounds".to_owned(),
        created: Vec::new(),
        data: json!({ "distance_m": doc.camera.distance_m }),
    })
}

pub fn cmd_view_standard(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let p = args.get("preset").and_then(Value::as_str).unwrap_or("iso");
    let view = match p.to_ascii_lowercase().as_str() {
        "iso" | "isometric" => StandardView::Isometric,
        "top" => StandardView::Top,
        "front" => StandardView::Front,
        "right" => StandardView::Right,
        "back" => StandardView::Back,
        "left" => StandardView::Left,
        other => return Err(Error::invalid(format!("unknown view preset `{other}`"))),
    };
    doc.camera.set_standard_view(view);
    Ok(CommandOutput {
        command_id: "view.standard".to_owned(),
        message: format!("Camera preset: {view:?}"),
        created: Vec::new(),
        data: json!({ "preset": format!("{view:?}") }),
    })
}

pub fn cmd_view_projection(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let ortho = args
        .get("orthographic")
        .and_then(Value::as_bool)
        .unwrap_or(!doc.camera.orthographic);
    doc.camera.orthographic = ortho;
    let label = if ortho { "Orthographic" } else { "Perspective" };
    Ok(CommandOutput {
        command_id: "view.projection".to_owned(),
        message: format!("Projection: {label}"),
        created: Vec::new(),
        data: json!({ "orthographic": ortho }),
    })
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
    Ok(CommandOutput {
        command_id: "view.display_mode".to_owned(),
        message: format!("Display style: {:?}", doc.display.style),
        created: Vec::new(),
        data: json!({ "style": format!("{:?}", doc.display.style) }),
    })
}

pub fn cmd_view_section_plane(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let on = args
        .get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if on {
        let z_mm = args.get("z_mm").and_then(Value::as_f64).unwrap_or(320.0);
        ensure_finite(z_mm, "z_mm")?;
        // Keep everything below `z_mm`: `-z + z_mm >= 0`.
        doc.display.section_plane = Some([0.0, 0.0, -1.0, z_mm]);
        Ok(CommandOutput {
            command_id: "view.section_plane".to_owned(),
            message: format!("Section cut active at Z = {z_mm} mm"),
            created: Vec::new(),
            data: json!({ "enabled": true, "z_mm": z_mm }),
        })
    } else {
        doc.display.section_plane = None;
        Ok(CommandOutput {
            command_id: "view.section_plane".to_owned(),
            message: "Section cut disabled".to_owned(),
            created: Vec::new(),
            data: json!({ "enabled": false }),
        })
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
    Ok(CommandOutput {
        command_id: "view.cplane".to_owned(),
        message: format!("Active CPlane: {}", doc.cplane.name),
        created: Vec::new(),
        data: json!({ "cplane": doc.cplane.name }),
    })
}

pub fn cmd_measure_distance(_doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let (a, b) = (req_vec3(args, "a")?, req_vec3(args, "b")?);
    let dist_mm = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
    Ok(CommandOutput {
        command_id: "measure.distance".to_owned(),
        message: format!("Distance = {dist_mm:.3} mm ({:.4} m)", dist_mm / 1_000.0),
        created: Vec::new(),
        data: json!({ "distance_mm": dist_mm, "distance_m": dist_mm / 1_000.0 }),
    })
}

pub fn cmd_measure_volume(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let ids = target_ids(doc, args);
    let check_ids: Vec<EntityId> = if ids.is_empty() {
        doc.records.iter().map(|r| r.id).collect()
    } else {
        ids
    };
    let mut total_mm3 = 0.0;
    for id in check_ids {
        let Some(rec) = doc.record(id) else {
            continue;
        };
        if let Some(geo) = doc.session.get_object(&rec.guid) {
            total_mm3 += match geo {
                Geometry::BRep(b) => b.volume().abs(),
                Geometry::Mesh(m) => m.volume().abs(),
                Geometry::Element(e) => e.element_geometry_brep().volume().abs(),
                _ => 0.0,
            };
        }
    }
    let vol = VolumeM3::from_mm3(total_mm3)?;
    Ok(CommandOutput {
        command_id: "measure.volume".to_owned(),
        message: format!("Volume = {:.6} m^3 ({total_mm3:.1} mm^3)", vol.0),
        created: Vec::new(),
        data: json!({ "volume_m3": vol.0, "volume_mm3": total_mm3 }),
    })
}

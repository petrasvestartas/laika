//! Transform, selection, layer, view, measurement, and undo/redo engine commands.

use crate::commands_create::{opt_vec3, req_vec3};
use crate::spec::{CommandOutput, ParamSpec};
use laika_rs::{Geometry, Point, Vector, Xform};
use laika_viewer_doc::{Document, SelectionMode};
use laika_viewer_geometry::{CPlane, Gizmo, StandardView};
use laika_viewer_model::{EntityId, Error, LayerId, Result, Rgba8, VolumeM3, ensure_finite};
use laika_viewer_render::DisplayStyle;
use serde_json::{Value, json};

pub const P_MOVE: &[ParamSpec] = &[ParamSpec {
    name: "delta",
    kind: "vec3",
    required: true,
    description: "Translation [dx,dy,dz] mm",
}];

pub const P_ROTATE: &[ParamSpec] = &[
    ParamSpec {
        name: "axis",
        kind: "vec3",
        required: false,
        description: "Rotation axis [x,y,z]",
    },
    ParamSpec {
        name: "angle_deg",
        kind: "f64",
        required: true,
        description: "Angle in degrees",
    },
];

pub const P_SCALE: &[ParamSpec] = &[ParamSpec {
    name: "factor",
    kind: "f64",
    required: true,
    description: "Uniform scale factor (> 0)",
}];

pub const P_BY_ID: &[ParamSpec] = &[ParamSpec {
    name: "id",
    kind: "u64",
    required: true,
    description: "1-based EntityId",
}];

pub const P_LAYER_CREATE: &[ParamSpec] = &[ParamSpec {
    name: "name",
    kind: "string",
    required: true,
    description: "New layer name",
}];

pub const P_LAYER_VIS: &[ParamSpec] = &[
    ParamSpec {
        name: "layer_id",
        kind: "u64",
        required: true,
        description: "LayerId integer",
    },
    ParamSpec {
        name: "visible",
        kind: "bool",
        required: true,
        description: "Layer visibility",
    },
];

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

pub fn cmd_transform_move(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let d = req_vec3(args, "delta")?;
    let targets = target_ids(doc, args);
    if targets.is_empty() {
        return Err(Error::invalid("nothing selected to move"));
    }
    let count = doc.transform_entities(&targets, &Xform::translation(d[0], d[1], d[2]));
    Ok(CommandOutput {
        command_id: "transform.move".to_owned(),
        message: format!(
            "Moved {count} object(s) by [{}, {}, {}] mm",
            d[0], d[1], d[2]
        ),
        created: Vec::new(),
        data: json!({ "moved": count }),
    })
}

pub fn cmd_transform_rotate(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let axis = opt_vec3(args, "axis", [0.0, 0.0, 1.0])?;
    let deg = args
        .get("angle_deg")
        .and_then(Value::as_f64)
        .ok_or_else(|| Error::invalid("missing `angle_deg`"))?;
    ensure_finite(deg, "angle_deg")?;
    let targets = target_ids(doc, args);
    if targets.is_empty() {
        return Err(Error::invalid("nothing selected to rotate"));
    }
    let bounds = doc.selection_or_scene_bounds();
    let pivot = if bounds.is_valid() {
        bounds.center()
    } else {
        Point::new(0.0, 0.0, 0.0)
    };
    let rot = Xform::rotation(
        &Vector::new(axis[0], axis[1], axis[2]),
        deg.to_radians(),
        false,
    );
    let xf = Gizmo::centred_about(&rot, &pivot);
    let count = doc.transform_entities(&targets, &xf);
    Ok(CommandOutput {
        command_id: "transform.rotate".to_owned(),
        message: format!("Rotated {count} object(s) by {deg} deg"),
        created: Vec::new(),
        data: json!({ "rotated": count }),
    })
}

pub fn cmd_transform_scale(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let s = args
        .get("factor")
        .and_then(Value::as_f64)
        .ok_or_else(|| Error::invalid("missing `factor`"))?;
    ensure_finite(s, "factor")?;
    if !(1.0e-4..=1.0e4).contains(&s) {
        return Err(Error::out_of_bounds(
            "scale `factor` must be in [1e-4, 1e4]",
        ));
    }
    let targets = target_ids(doc, args);
    if targets.is_empty() {
        return Err(Error::invalid("nothing selected to scale"));
    }
    let bounds = doc.selection_or_scene_bounds();
    let pivot = if bounds.is_valid() {
        bounds.center()
    } else {
        Point::new(0.0, 0.0, 0.0)
    };
    let xf = Gizmo::centred_about(&Xform::scale_xyz(s, s, s), &pivot);
    let count = doc.transform_entities(&targets, &xf);
    Ok(CommandOutput {
        command_id: "transform.scale".to_owned(),
        message: format!("Scaled {count} object(s) by {s}x"),
        created: Vec::new(),
        data: json!({ "scaled": count }),
    })
}

pub fn cmd_transform_delete(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let targets = target_ids(doc, args);
    let count = doc.delete_entities(&targets);
    Ok(CommandOutput {
        command_id: "transform.delete".to_owned(),
        message: format!("Deleted {count} object(s)"),
        created: Vec::new(),
        data: json!({ "deleted": count }),
    })
}

pub fn cmd_select_all(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    doc.selection.selected = doc
        .records
        .iter()
        .filter(|r| doc.is_layer_visible(r.layer) && !doc.is_layer_locked(r.layer))
        .map(|r| r.id)
        .collect();
    let n = doc.selection.selected.len();
    Ok(CommandOutput {
        command_id: "select.all".to_owned(),
        message: format!("Selected {n} object(s)"),
        created: Vec::new(),
        data: json!({ "count": n }),
    })
}

pub fn cmd_select_by_id(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let raw = args
        .get("id")
        .and_then(Value::as_u64)
        .ok_or_else(|| Error::invalid("missing `id`"))?;
    let id = EntityId(raw);
    if doc.record(id).is_none() {
        return Err(Error::not_found(format!("EntityId({raw}) not found")));
    }
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "select.by_id".to_owned(),
        message: format!("Selected #{}", id.0),
        created: Vec::new(),
        data: json!({ "id": id.0 }),
    })
}

pub fn cmd_select_clear(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    doc.selection.clear();
    Ok(CommandOutput {
        command_id: "select.clear".to_owned(),
        message: "Selection cleared".to_owned(),
        created: Vec::new(),
        data: json!({}),
    })
}

pub fn cmd_select_mode(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let mode_str = args.get("mode").and_then(Value::as_str).unwrap_or("object");
    doc.selection.mode = match mode_str {
        "object" => SelectionMode::Object,
        "edge" => SelectionMode::Edge,
        "face" => SelectionMode::Face,
        other => return Err(Error::invalid(format!("unknown selection mode `{other}`"))),
    };
    Ok(CommandOutput {
        command_id: "select.mode".to_owned(),
        message: format!("Selection mode: {:?}", doc.selection.mode),
        created: Vec::new(),
        data: json!({ "mode": mode_str }),
    })
}

pub fn cmd_layer_create(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let name = args
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::invalid("missing layer `name`"))?;
    if name.trim().is_empty() {
        return Err(Error::invalid("layer `name` cannot be empty"));
    }
    let palette = [
        Rgba8::rgb(0, 124, 85),
        Rgba8::rgb(184, 123, 66),
        Rgba8::rgb(52, 118, 176),
        Rgba8::rgb(164, 72, 68),
    ];
    let col = palette[doc.layers.len() % palette.len()];
    let id = doc.create_layer(name.trim(), col, None);
    doc.active_layer = id;
    Ok(CommandOutput {
        command_id: "layer.create".to_owned(),
        message: format!("Created layer `{}` (id={})", name.trim(), id.0),
        created: Vec::new(),
        data: json!({ "layer_id": id.0 }),
    })
}

pub fn cmd_layer_set_visible(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let raw = args
        .get("layer_id")
        .and_then(Value::as_u64)
        .ok_or_else(|| Error::invalid("missing `layer_id`"))?;
    let vis = args
        .get("visible")
        .and_then(Value::as_bool)
        .ok_or_else(|| Error::invalid("missing `visible` boolean"))?;
    let id = LayerId(u32::try_from(raw).map_err(|_| Error::invalid("layer_id out of range"))?);
    let layer = doc
        .layer_mut(id)
        .ok_or_else(|| Error::not_found(format!("LayerId({}) not found", id.0)))?;
    layer.visible = vis;
    doc.bump_revision();
    Ok(CommandOutput {
        command_id: "layer.set_visible".to_owned(),
        message: format!("Layer #{} visible={vis}", id.0),
        created: Vec::new(),
        data: json!({ "layer_id": id.0, "visible": vis }),
    })
}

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
    let a = req_vec3(args, "a")?;
    let b = req_vec3(args, "b")?;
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

pub fn cmd_doc_undo(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    let did = doc.undo()?;
    Ok(CommandOutput {
        command_id: "doc.undo".to_owned(),
        message: if did {
            "Undid last command"
        } else {
            "Nothing to undo"
        }
        .to_owned(),
        created: Vec::new(),
        data: json!({ "undone": did }),
    })
}

pub fn cmd_doc_redo(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    let did = doc.redo()?;
    Ok(CommandOutput {
        command_id: "doc.redo".to_owned(),
        message: if did {
            "Redid command"
        } else {
            "Nothing to redo"
        }
        .to_owned(),
        created: Vec::new(),
        data: json!({ "redone": did }),
    })
}

pub fn cmd_doc_clear(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    doc.load_session(laika_rs::Session::new("laika_document"), LayerId::DEFAULT);
    Ok(CommandOutput {
        command_id: "doc.clear".to_owned(),
        message: "Cleared scene objects".to_owned(),
        created: Vec::new(),
        data: json!({}),
    })
}

fn target_ids(doc: &Document, args: &Value) -> Vec<EntityId> {
    if let Some(arr) = args.get("ids").and_then(Value::as_array) {
        arr.iter().filter_map(Value::as_u64).map(EntityId).collect()
    } else {
        doc.selection.selected.clone()
    }
}

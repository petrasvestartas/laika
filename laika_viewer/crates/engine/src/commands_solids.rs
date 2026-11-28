//! Analytical `laika_rs::BRep` & `Element` solid commands (`solid.box`, `solid.block_with_hole`,
//! `solid.cylinder`, `solid.sphere`, `solid.cone`, `solid.torus`, `solid.cut_plane`, `element.box`).

use crate::spec::{CommandOutput, ParamSpec};
use laika_rs::element::ElementFeature;
use laika_rs::{BRep, Element, Geometry, Plane, Point, Polyline, Vector, Xform};
use laika_viewer_doc::Document;
use laika_viewer_model::{EntityId, Error, Result, VolumeM3, ensure_bounded_mm, ensure_finite};
use serde_json::{Value, json};

pub const P_BOX: &[ParamSpec] = &[
    ParamSpec {
        name: "origin",
        kind: "vec3",
        required: false,
        description: "Base center [x,y,z] mm",
    },
    ParamSpec {
        name: "dx",
        kind: "f64",
        required: true,
        description: "Width along X (mm)",
    },
    ParamSpec {
        name: "dy",
        kind: "f64",
        required: true,
        description: "Depth along Y (mm)",
    },
    ParamSpec {
        name: "dz",
        kind: "f64",
        required: true,
        description: "Height along Z (mm)",
    },
];

pub const P_BLOCK_HOLE: &[ParamSpec] = &[
    ParamSpec {
        name: "origin",
        kind: "vec3",
        required: false,
        description: "Base center [x,y,z] mm",
    },
    ParamSpec {
        name: "dx",
        kind: "f64",
        required: true,
        description: "Width along X (mm)",
    },
    ParamSpec {
        name: "dy",
        kind: "f64",
        required: true,
        description: "Depth along Y (mm)",
    },
    ParamSpec {
        name: "dz",
        kind: "f64",
        required: true,
        description: "Height along Z (mm)",
    },
    ParamSpec {
        name: "hole_radius",
        kind: "f64",
        required: true,
        description: "Through-hole radius (mm)",
    },
];

pub const P_CYL: &[ParamSpec] = &[
    ParamSpec {
        name: "origin",
        kind: "vec3",
        required: false,
        description: "Base center [x,y,z] mm",
    },
    ParamSpec {
        name: "radius",
        kind: "f64",
        required: true,
        description: "Radius (mm)",
    },
    ParamSpec {
        name: "height",
        kind: "f64",
        required: true,
        description: "Height along Z (mm)",
    },
];

pub const P_SPHERE: &[ParamSpec] = &[
    ParamSpec {
        name: "origin",
        kind: "vec3",
        required: false,
        description: "Center [x,y,z] mm",
    },
    ParamSpec {
        name: "radius",
        kind: "f64",
        required: true,
        description: "Sphere radius (mm)",
    },
];

pub const P_TORUS: &[ParamSpec] = &[
    ParamSpec {
        name: "origin",
        kind: "vec3",
        required: false,
        description: "Center [x,y,z] mm",
    },
    ParamSpec {
        name: "major_radius",
        kind: "f64",
        required: true,
        description: "Ring radius (mm)",
    },
    ParamSpec {
        name: "minor_radius",
        kind: "f64",
        required: true,
        description: "Tube radius (mm)",
    },
];

pub const P_CUT_PLANE: &[ParamSpec] = &[
    ParamSpec {
        name: "origin",
        kind: "vec3",
        required: true,
        description: "Point on cutting plane [x,y,z] mm",
    },
    ParamSpec {
        name: "normal",
        kind: "vec3",
        required: true,
        description: "Plane normal [nx,ny,nz] pointing into kept half-space",
    },
];

pub fn cmd_solid_box(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let (dx, dy, dz) = (
        pos_f64(args, "dx")?,
        pos_f64(args, "dy")?,
        pos_f64(args, "dz")?,
    );
    let brep = BRep::create_box(dx, dy, dz);
    let vol = VolumeM3::from_mm3(brep.volume().abs())?;
    let id = doc.add_brep(brep, "Box")?;
    place_origin(doc, id, [origin[0], origin[1], origin[2] + dz * 0.5]);
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "solid.box".to_owned(),
        message: format!("Created Box #{} ({dx}x{dy}x{dz} mm)", id.0),
        created: vec![id],
        data: json!({ "id": id.0, "volume_m3": vol.0 }),
    })
}

pub fn cmd_solid_block_with_hole(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let (dx, dy, dz) = (
        pos_f64(args, "dx")?,
        pos_f64(args, "dy")?,
        pos_f64(args, "dz")?,
    );
    let r = pos_f64(args, "hole_radius")?;
    if r * 2.0 >= dx.min(dy) * 0.96 {
        return Err(Error::invalid(
            "hole_radius must fit inside min(dx, dy) / 2",
        ));
    }
    let brep = BRep::create_block_with_hole(dx, dy, dz, r);
    let vol = VolumeM3::from_mm3(brep.volume().abs())?;
    let id = doc.add_brep(brep, "PerforatedBlock")?;
    place_origin(doc, id, [origin[0], origin[1], origin[2] + dz * 0.5]);
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "solid.block_with_hole".to_owned(),
        message: format!("Created Perforated BRep #{} (R={r} mm)", id.0),
        created: vec![id],
        data: json!({ "id": id.0, "volume_m3": vol.0 }),
    })
}

pub fn cmd_solid_cylinder(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let (r, h) = (pos_f64(args, "radius")?, pos_f64(args, "height")?);
    let id = doc.add_brep(BRep::create_cylinder(r, h), "Cylinder")?;
    place_origin(doc, id, origin);
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "solid.cylinder".to_owned(),
        message: format!("Created Cylinder #{} (R={r} mm, H={h} mm)", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

pub fn cmd_solid_sphere(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let r = pos_f64(args, "radius")?;
    let id = doc.add_brep(BRep::create_sphere(r), "Sphere")?;
    place_origin(doc, id, origin);
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "solid.sphere".to_owned(),
        message: format!("Created Sphere #{} (R={r} mm)", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

pub fn cmd_solid_cone(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let (r, h) = (pos_f64(args, "radius")?, pos_f64(args, "height")?);
    let id = doc.add_brep(BRep::create_cone(r, h), "Cone")?;
    place_origin(doc, id, origin);
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "solid.cone".to_owned(),
        message: format!("Created Cone #{} (R={r} mm, H={h} mm)", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

pub fn cmd_solid_torus(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let (r_maj, r_min) = (
        pos_f64(args, "major_radius")?,
        pos_f64(args, "minor_radius")?,
    );
    if r_min >= r_maj {
        return Err(Error::invalid(
            "minor_radius must be smaller than major_radius",
        ));
    }
    let id = doc.add_brep(BRep::create_torus(r_maj, r_min), "Torus")?;
    place_origin(doc, id, origin);
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "solid.torus".to_owned(),
        message: format!("Created Torus #{} ({r_maj}/{r_min} mm)", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

pub fn cmd_solid_cut_plane(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let (o, n) = (req_vec3(args, "origin")?, req_vec3(args, "normal")?);
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len <= 1.0e-9 {
        return Err(Error::invalid("cutting plane normal cannot be zero"));
    }
    let target = doc
        .selection
        .primary()
        .ok_or_else(|| Error::invalid("select a BRep solid before running `solid.cut_plane`"))?;
    let rec = doc
        .record(target)
        .cloned()
        .ok_or_else(|| Error::not_found("selected entity not found"))?;
    let Some(Geometry::BRep(src_brep)) = doc.session.get_object(&rec.guid).cloned() else {
        return Err(Error::invalid("selected entity is not a BRep solid"));
    };
    let xf = doc.session.xform(&rec.guid);
    let mut world_brep = (*src_brep).clone();
    world_brep.transform(&xf);
    let plane = Plane::from_point_normal(
        Point::new(o[0], o[1], o[2]),
        Vector::new(n[0] / len, n[1] / len, n[2] / len),
        Some(true),
    );
    let cut = world_brep.cut_by_plane(&plane);
    if cut.face_count() == 0 {
        return Err(Error::invalid("cutting plane removed the entire solid"));
    }
    doc.delete_entities(&[target]);
    let new_id = doc.add_brep(cut, &format!("{}_Cut", rec.name))?;
    doc.selection.select_single(new_id, None);
    Ok(CommandOutput {
        command_id: "solid.cut_plane".to_owned(),
        message: format!("Cut BRep into #{}", new_id.0),
        created: vec![new_id],
        data: json!({ "id": new_id.0 }),
    })
}

pub fn cmd_element_box(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let (dx, dy, dz) = (
        pos_f64(args, "dx")?,
        pos_f64(args, "dy")?,
        pos_f64(args, "dz")?,
    );
    let mut elem = Element::from_brep(BRep::create_box(dx, dy, dz), "TimberBeam");
    let (y_front, pw, pd, z_top) = (-dy * 0.5 - 0.4, dx * 0.16, dz * 0.45, dz * 0.5);
    let front_pocket = Polyline::new(vec![
        Point::new(-pw, y_front, z_top - pd),
        Point::new(pw, y_front, z_top - pd),
        Point::new(pw, y_front, z_top),
        Point::new(-pw, y_front, z_top),
        Point::new(-pw, y_front, z_top - pd),
    ]);
    let z_seat = dz * 0.5 + 0.4;
    let top_seat = Polyline::new(vec![
        Point::new(-pw, -dy * 0.5, z_seat),
        Point::new(pw, -dy * 0.5, z_seat),
        Point::new(pw, dy * 0.5, z_seat),
        Point::new(-pw, dy * 0.5, z_seat),
        Point::new(-pw, -dy * 0.5, z_seat),
    ]);
    elem.features.push(ElementFeature::new(
        "joint",
        0,
        vec![front_pocket, top_seat],
        "cross_lap",
    ));
    let id = doc.add_element(elem, "TimberBeam");
    place_origin(doc, id, [origin[0], origin[1], origin[2] + dz * 0.5]);
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "element.box".to_owned(),
        message: format!("Created Timber Element #{} with cross-lap joinery", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

pub(crate) fn place_origin(doc: &mut Document, id: EntityId, xyz: [f64; 3]) {
    if xyz != [0.0, 0.0, 0.0] {
        doc.transform_entities(&[id], &Xform::translation(xyz[0], xyz[1], xyz[2]));
    }
}

pub(crate) fn pos_f64(args: &Value, key: &str) -> Result<f64> {
    let v = args
        .get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| Error::invalid(format!("missing numeric parameter `{key}`")))?;
    ensure_finite(v, key)?;
    if v <= 0.0 || v > 1.0e8 {
        return Err(Error::out_of_bounds(format!(
            "`{key}` ({v}) must be in (0, 1e8] mm"
        )));
    }
    Ok(v)
}

pub(crate) fn req_vec3(args: &Value, key: &str) -> Result<[f64; 3]> {
    let v = args
        .get(key)
        .ok_or_else(|| Error::invalid(format!("missing `[x,y,z]` parameter `{key}`")))?;
    val_to_vec3(v, key)
}

pub(crate) fn opt_vec3(args: &Value, key: &str, default: [f64; 3]) -> Result<[f64; 3]> {
    match args.get(key) {
        Some(v) if !v.is_null() => val_to_vec3(v, key),
        _ => Ok(default),
    }
}

pub(crate) fn val_to_vec3(v: &Value, label: &str) -> Result<[f64; 3]> {
    let arr = v
        .as_array()
        .ok_or_else(|| Error::invalid(format!("`{label}` must be a 3-number array [x,y,z]")))?;
    if arr.len() != 3 {
        return Err(Error::invalid(format!("`{label}` must have 3 components")));
    }
    let x = arr[0]
        .as_f64()
        .ok_or_else(|| Error::invalid(format!("`{label}[0]` must be f64")))?;
    let y = arr[1]
        .as_f64()
        .ok_or_else(|| Error::invalid(format!("`{label}[1]` must be f64")))?;
    let z = arr[2]
        .as_f64()
        .ok_or_else(|| Error::invalid(format!("`{label}[2]` must be f64")))?;
    ensure_bounded_mm([x, y, z], label)
}

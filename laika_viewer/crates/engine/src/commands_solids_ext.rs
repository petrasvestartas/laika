//! Platonic solids, pyramid, welded 6-patch `QuadSphere`, and hemispherical `Capsule`
//! commands (`solid.pyramid`, `solid.tetrahedron`, `solid.octahedron`,
//! `solid.dodecahedron`, `solid.icosahedron`, `solid.quad_sphere`, `solid.capsule`).

use crate::commands_solids::{opt_vec3, place_origin, pos_f64};
use crate::spec::{CommandOutput, ParamSpec};
use laika_rs::{BRep, Line, Mesh, Point, Polyline, Primitives, Xform};
use laika_viewer_doc::Document;
use laika_viewer_model::{Error, Result};
use serde_json::{Value, json};
use std::collections::HashMap;

pub const P_PYRAMID: &[ParamSpec] = &[
    ParamSpec::opt("origin", "vec3", "Base center [x,y,z] mm"),
    ParamSpec::req("base", "f64", "Square base edge length (mm)"),
    ParamSpec::req("height", "f64", "Height along Z (mm)"),
    ParamSpec::opt("mesh", "bool", "Emit Mesh instead of analytical BRep"),
];

pub const P_PLATONIC: &[ParamSpec] = &[
    ParamSpec::opt("origin", "vec3", "Center [x,y,z] mm"),
    ParamSpec::req("radius", "f64", "Circumradius to vertices (mm)"),
    ParamSpec::opt("mesh", "bool", "Emit Mesh instead of planar-face BRep"),
];

pub const P_QUAD_SPHERE: &[ParamSpec] = &[
    ParamSpec::opt("origin", "vec3", "Center [x,y,z] mm"),
    ParamSpec::req("radius", "f64", "Sphere radius (mm)"),
    ParamSpec::opt(
        "subdivisions",
        "u64",
        "Quads per cube-patch edge (2..=64, default 8)",
    ),
];

pub const P_CAPSULE: &[ParamSpec] = &[
    ParamSpec::opt("origin", "vec3", "Base center [x,y,z] mm"),
    ParamSpec::req("radius", "f64", "Hemisphere & shaft radius (mm)"),
    ParamSpec::req("height", "f64", "Total height along Z (> 2 * radius, mm)"),
];

pub fn cmd_solid_pyramid(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let (base, h) = (pos_f64(args, "base")?, pos_f64(args, "height")?);
    let as_mesh = args.get("mesh").and_then(Value::as_bool).unwrap_or(false);
    let s = base * 0.5;
    let c = [
        Point::new(-s, -s, 0.0),
        Point::new(s, -s, 0.0),
        Point::new(s, s, 0.0),
        Point::new(-s, s, 0.0),
    ];
    let apex = Point::new(0.0, 0.0, h);
    let loops = [
        Polyline::new(vec![
            c[0].clone(),
            c[3].clone(),
            c[2].clone(),
            c[1].clone(),
            c[0].clone(),
        ]),
        Polyline::new(vec![c[0].clone(), c[1].clone(), apex.clone(), c[0].clone()]),
        Polyline::new(vec![c[1].clone(), c[2].clone(), apex.clone(), c[1].clone()]),
        Polyline::new(vec![c[2].clone(), c[3].clone(), apex.clone(), c[2].clone()]),
        Polyline::new(vec![c[3].clone(), c[0].clone(), apex.clone(), c[3].clone()]),
    ];
    let brep = BRep::from_polylines(&loops, &[]);
    let id = if as_mesh {
        let mesh = weld_meshes(&brep.face_meshes_q(Some((20.0, 0.005))));
        doc.add_mesh(mesh, "Pyramid")?
    } else {
        doc.add_brep(brep, "Pyramid")?
    };
    place_origin(doc, id, origin);
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "solid.pyramid".to_owned(),
        message: format!("Created Pyramid #{} ({base}x{h} mm)", id.0),
        created: vec![id],
        data: json!({ "id": id.0, "mesh": as_mesh }),
    })
}

pub fn cmd_solid_tetrahedron(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    add_platonic(
        doc,
        args,
        "solid.tetrahedron",
        "Tetrahedron",
        Primitives::tetrahedron,
    )
}

pub fn cmd_solid_octahedron(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    add_platonic(
        doc,
        args,
        "solid.octahedron",
        "Octahedron",
        Primitives::octahedron,
    )
}

pub fn cmd_solid_dodecahedron(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    add_platonic(
        doc,
        args,
        "solid.dodecahedron",
        "Dodecahedron",
        Mesh::create_dodecahedron,
    )
}

pub fn cmd_solid_icosahedron(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    add_platonic(
        doc,
        args,
        "solid.icosahedron",
        "Icosahedron",
        Primitives::icosahedron,
    )
}

pub fn cmd_solid_quad_sphere(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let r = pos_f64(args, "radius")?;
    let sub = args
        .get("subdivisions")
        .and_then(Value::as_u64)
        .unwrap_or(8)
        .clamp(2, 64) as usize;
    let patches: Vec<Mesh> = Primitives::quad_sphere(0.0, 0.0, 0.0, r)
        .iter()
        .map(|patch| Primitives::quad_mesh(patch, sub, sub))
        .collect();
    let mesh = weld_meshes(&patches);
    let faces = mesh.number_of_faces();
    let id = doc.add_mesh(mesh, "QuadSphere")?;
    place_origin(doc, id, origin);
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "solid.quad_sphere".to_owned(),
        message: format!("Created QuadSphere #{} (R={r} mm, {faces} quads)", id.0),
        created: vec![id],
        data: json!({ "id": id.0, "faces": faces }),
    })
}

pub fn cmd_solid_capsule(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let (r, h) = (pos_f64(args, "radius")?, pos_f64(args, "height")?);
    if h <= 2.0 * r {
        return Err(Error::invalid(
            "capsule `height` must exceed diameter `2 * radius`",
        ));
    }
    let axis = Line::from_points(&Point::new(0.0, 0.0, r), &Point::new(0.0, 0.0, h - r));
    let mesh = Primitives::capsule_mesh(&axis, r);
    let id = doc.add_mesh(mesh, "Capsule")?;
    place_origin(doc, id, origin);
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "solid.capsule".to_owned(),
        message: format!("Created Capsule #{} (R={r} mm, H={h} mm)", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

fn add_platonic(
    doc: &mut Document,
    args: &Value,
    cmd_id: &str,
    label: &str,
    make: fn(f64) -> Mesh,
) -> Result<CommandOutput> {
    let origin = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let r = pos_f64(args, "radius")?;
    let as_mesh = args.get("mesh").and_then(Value::as_bool).unwrap_or(false);
    let mut unit = make(1.0);
    let center = Point::new(0.0, 0.0, 0.0);
    let mut circumradius = 0.0_f64;
    for vertex in unit.vertex.values() {
        circumradius = circumradius.max(vertex.position().distance(&center, None));
    }
    let scale = r / circumradius.max(1.0e-12);
    unit.transform(&Xform::scale_xyz(scale, scale, scale));
    let faces = unit.number_of_faces();
    let id = if as_mesh {
        doc.add_mesh(unit, label)?
    } else {
        let brep = BRep::from_polylines(&unit.face_outlines(), &[]);
        doc.add_brep(brep, label)?
    };
    place_origin(doc, id, origin);
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: cmd_id.to_owned(),
        message: format!("Created {label} #{} (R={r} mm, {faces} faces)", id.0),
        created: vec![id],
        data: json!({ "id": id.0, "faces": faces, "mesh": as_mesh }),
    })
}

fn weld_meshes(parts: &[Mesh]) -> Mesh {
    let mut polygons = Vec::new();
    let mut size = 0.0_f64;
    for part in parts {
        for outline in part.face_outlines() {
            let mut corners = outline.get_points();
            // An outline repeats its first point at the end.
            corners.pop();
            for p in &corners {
                size = size.max(p[0].abs()).max(p[1].abs()).max(p[2].abs());
            }
            polygons.push(corners);
        }
    }
    let step = (size * 1.0e-9).max(1.0e-12);
    let mut cells: HashMap<[i64; 3], Point> = HashMap::new();
    let mut welded = Vec::with_capacity(polygons.len());
    for corners in polygons {
        let mut ring = Vec::with_capacity(corners.len());
        for corner in corners {
            ring.push(weld_pt(&mut cells, corner, step));
        }
        welded.push(ring);
    }
    Mesh::from_polylines(welded, None)
}

fn weld_pt(cells: &mut HashMap<[i64; 3], Point>, p: Point, step: f64) -> Point {
    let key = [0, 1, 2].map(|i| (p[i] / step).round() as i64);
    for dx in -1..=1 {
        for dy in -1..=1 {
            for dz in -1..=1 {
                if let Some(q) = cells.get(&[key[0] + dx, key[1] + dy, key[2] + dz])
                    && q.distance(&p, None) <= step
                {
                    return q.clone();
                }
            }
        }
    }
    cells.insert(key, p.clone());
    p
}

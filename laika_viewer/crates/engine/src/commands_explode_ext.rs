//! `edit.explode` command: decomposes `Polyline` into `Line`s, `BRep` into single-face
//! `BRep`s (preserving NURBS pcurves/wires), `Mesh` into faces, and `PointCloud` into `Point`s.

use crate::commands_edit::target_ids;
use crate::spec::CommandOutput;
use laika_rs::{BRep, BRepRef, Geometry, Line, Mesh};
use laika_viewer_doc::Document;
use laika_viewer_model::{Error, Result};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::rc::Rc;

const MAX_PARTS: usize = 4_096;

pub fn cmd_edit_explode(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let targets = target_ids(doc, args);
    if targets.iter().any(|&id| doc.is_instance_array(id)) {
        return crate::commands_array::cmd_array_explode(doc, args);
    }
    if targets.is_empty() {
        return Err(Error::invalid(
            "select an object before running `edit.explode`",
        ));
    }
    let mut batches = Vec::new();
    let mut total = 0_usize;
    for id in targets {
        if doc.is_entity_locked(id) {
            return Err(Error::invalid("selected object is locked"));
        }
        let Some(rec) = doc.record(id).cloned() else {
            continue;
        };
        let Some(geo) = doc.session.get_object(&rec.guid).cloned() else {
            continue;
        };
        let parts = explode_pieces(&geo)?;
        total += parts.len();
        if total > MAX_PARTS {
            return Err(Error::out_of_bounds(
                "Explode capped at 4,096 output objects",
            ));
        }
        batches.push((id, rec.name, rec.layer, doc.world_xform(&rec.guid), parts));
    }
    if batches.is_empty() {
        return Err(Error::invalid("nothing explodable in selection"));
    }
    let mut created = Vec::with_capacity(total);
    for (id, base_name, layer, xf, parts) in batches {
        doc.delete_entities(&[id]);
        for (idx, part) in parts.into_iter().enumerate() {
            let new_id = doc.add_geometry(part, &format!("{base_name}_{}", idx + 1), layer)?;
            if let Some(ng) = doc.record(new_id).map(|r| r.guid.clone()) {
                doc.session.set_xform(&ng, xf.clone());
            }
            created.push(new_id);
        }
    }
    doc.selection.selected.clone_from(&created);
    Ok(CommandOutput {
        command_id: "edit.explode".to_owned(),
        message: format!("Exploded into {} objects", created.len()),
        data: json!({ "count": created.len() }),
        created,
    })
}

fn explode_pieces(geo: &Geometry) -> Result<Vec<Geometry>> {
    let mut parts = Vec::new();
    match geo {
        Geometry::Polyline(pl) => {
            for ends in pl.get_points().windows(2) {
                if ends[0].distance(&ends[1], None) > 1.0e-12 {
                    let mut line = Line::from_points(&ends[0], &ends[1]);
                    line.width = pl.width;
                    line.dash = pl.dash.clone();
                    line.linecolor = pl.linecolor.clone();
                    parts.push(Geometry::Line(Rc::new(line)));
                }
            }
        }
        Geometry::BRep(b) if b.face_count() > 1 && b.face_count() <= MAX_PARTS => {
            for face in 0..b.face_count() {
                if let Some(part) = face_brep(b, face) {
                    parts.push(Geometry::BRep(Rc::new(part)));
                }
            }
        }
        Geometry::Mesh(m) if m.number_of_faces() > 1 && m.number_of_faces() <= MAX_PARTS => {
            for face in m.faces() {
                if let Some(part) = face_mesh(m, face) {
                    parts.push(Geometry::Mesh(Rc::new(part)));
                }
            }
        }
        Geometry::PointCloud(pc) if pc.point_count() > 1 && pc.point_count() <= MAX_PARTS => {
            for i in 0..pc.point_count() {
                let mut pt = pc.get_point(i);
                pt.width = pc.point_size;
                if i < pc.color_count() {
                    pt.pointcolor = pc.get_color(i);
                }
                parts.push(Geometry::Point(Rc::new(pt)));
            }
        }
        _ => {}
    }
    if parts.len() < 2 {
        return Err(Error::invalid("object cannot be exploded"));
    }
    Ok(parts)
}

fn face_mesh(mesh: &Mesh, face: usize) -> Option<Mesh> {
    let outer = mesh.face_vertices(face)?;
    let holes = mesh.face_holes.get(&face);
    let (mut map, mut pts) = (HashMap::new(), Vec::new());
    let mut corners = outer.clone();
    if let Some(hole_rings) = holes {
        for hole in hole_rings {
            corners.extend(hole);
        }
    }
    // Number each mesh vertex once, in the order the rings first use it.
    for corner in corners {
        if let Entry::Vacant(slot) = map.entry(corner) {
            slot.insert(pts.len());
            pts.push(mesh.vertex_point(corner)?);
        }
    }
    let ring = outer.iter().map(|k| map[k]).collect();
    let mut part = Mesh::from_vertices_and_faces(pts, vec![ring]);
    if let Some(hole_rings) = holes {
        let mut rings = Vec::new();
        for hole in hole_rings {
            rings.push(hole.iter().map(|k| map[k]).collect());
        }
        part.set_face_holes(*part.faces().first()?, rings);
    }
    part.set_objectcolor(mesh.get_objectcolor().clone());
    Some(part)
}

fn face_brep(brep: &BRep, idx: usize) -> Option<BRep> {
    let face = brep.m_faces.get(idx)?;
    let srf_i = face.surface_index;
    let mut part = BRep::new();
    (part.width, part.surfacecolor) = (brep.width, brep.surfacecolor.clone());
    let surface_slot = usize::try_from(srf_i).ok()?;
    part.add_surface(brep.m_surfaces.get(surface_slot)?);
    let (mut vmap, mut emap, mut wires) = (HashMap::new(), HashMap::new(), Vec::new());
    for w in &face.wires {
        let mut refs = Vec::new();
        let wire_slot = usize::try_from(w.index).ok()?;
        let wire = brep.m_wires.get(wire_slot)?;
        for u in &wire.edges {
            let ei = match emap.get(&u.index) {
                Some(&e) => e,
                None => {
                    let e = copy_brep_edge(brep, &mut part, u.index, srf_i, &mut vmap)?;
                    emap.insert(u.index, e);
                    e
                }
            };
            refs.push(BRepRef::new(ei, u.orientation));
        }
        wires.push(BRepRef::new(part.add_wire(&refs) as i32, w.orientation));
    }
    let fi = part.add_face(0, &wires, face.tolerance);
    part.m_faces[fi].facecolor = face.facecolor.clone();
    part.add_shell(&[BRepRef::new(0, brep.face_orientation(idx))]);
    Some(part)
}

fn copy_brep_edge(
    b: &BRep,
    out: &mut BRep,
    old: i32,
    srf: i32,
    vmap: &mut HashMap<i32, i32>,
) -> Option<i32> {
    let e = b.m_edges.get(usize::try_from(old).ok()?)?;
    let c3 = match usize::try_from(e.curve_3d_index) {
        Ok(ci) if !e.degenerated => out.add_curve_3d(b.m_curves_3d.get(ci)?) as i32,
        _ => -1,
    };
    let mut ends = [0_i32; 2];
    for (slot, ov) in ends.iter_mut().zip([e.start_vertex, e.end_vertex]) {
        *slot = match vmap.get(&ov) {
            Some(&nv) => nv,
            None => {
                let sv = b.m_vertices.get(usize::try_from(ov).ok()?)?;
                let nv = out.add_vertex(&sv.point, sv.tolerance) as i32;
                vmap.insert(ov, nv);
                nv
            }
        };
    }
    let ne = out.add_edge(c3, ends[0], ends[1]);
    (out.m_edges[ne].tolerance, out.m_edges[ne].degenerated) = (e.tolerance, e.degenerated);
    for pc in e.pcurves.iter().filter(|pc| pc.surface_index == srf) {
        let first = usize::try_from(pc.curve_2d_index).ok()?;
        let c1 = out.add_curve_2d(b.m_curves_2d.get(first)?) as i32;
        // Only a seam edge has a second curve; -1 means "none".
        let mut c2 = -1;
        if let Ok(second) = usize::try_from(pc.curve_2d_index_2)
            && let Some(curve) = b.m_curves_2d.get(second)
        {
            c2 = out.add_curve_2d(curve) as i32;
        }
        out.add_pcurve(ne, 0, c1, c2);
    }
    Some(ne as i32)
}

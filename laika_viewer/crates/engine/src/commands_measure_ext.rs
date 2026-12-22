//! Exact SI/mm `measure.length`, `measure.area` (8x8 Gauss-Legendre NURBS quadrature &
//! signed-fan mesh/BRep integration), and `measure.length_bbox` commands.

use crate::commands_edit::target_ids;
use crate::commands_solids::req_vec3;
use crate::spec::{CommandOutput, ParamSpec};
use laika_rs::element::ElementGeometry;
use laika_rs::{BRep, Geometry, Mesh, NurbsSurface, Point, Vector, Xform};
use laika_viewer_doc::Document;
use laika_viewer_model::{Error, MM_PER_METRE, Result};
use serde_json::{Value, json};

pub const P_DIST: &[ParamSpec] = &[
    ParamSpec::req("a", "vec3", "First point [x,y,z] mm"),
    ParamSpec::req("b", "vec3", "Second point [x,y,z] mm"),
];

pub fn cmd_measure_distance(_doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let (a, b) = (req_vec3(args, "a")?, req_vec3(args, "b")?);
    let d = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
    let dm = d / MM_PER_METRE;
    Ok(CommandOutput::ok(
        "measure.distance",
        format!("Distance = {d:.3} mm ({dm:.4} m)"),
        json!({ "distance_mm": d, "distance_m": dm }),
    ))
}

pub fn cmd_measure_bounding_box(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    let b = doc.selection_or_scene_bounds();
    if !b.is_valid() {
        return Err(Error::invalid("no visible geometry for bounding box"));
    }
    let (mn, mx) = (b.min_point(), b.max_point());
    let (dx, dy, dz) = (mx[0] - mn[0], mx[1] - mn[1], mx[2] - mn[2]);
    let sm = [dx / MM_PER_METRE, dy / MM_PER_METRE, dz / MM_PER_METRE];
    Ok(CommandOutput::ok(
        "measure.bounding_box",
        format!("BBox = [{dx:.1}, {dy:.1}, {dz:.1}] mm"),
        json!({ "size_mm": [dx, dy, dz], "size_m": sm }),
    ))
}

const GAUSS_8: [(f64, f64); 8] = [
    (-0.960_289_856_497_536_3, 0.101_228_536_290_376_3),
    (-0.796_666_477_413_626_7, 0.222_381_034_453_374_5),
    (-0.525_532_409_916_329, 0.313_706_645_877_887_3),
    (-0.183_434_642_495_649_8, 0.362_683_783_378_362),
    (0.183_434_642_495_649_8, 0.362_683_783_378_362),
    (0.525_532_409_916_329, 0.313_706_645_877_887_3),
    (0.796_666_477_413_626_7, 0.222_381_034_453_374_5),
    (0.960_289_856_497_536_3, 0.101_228_536_290_376_3),
];

pub fn cmd_measure_length(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let ids = target_ids(doc, args);
    let (mut total_mm, mut curves) = (0.0_f64, 0_usize);
    for id in ids {
        let Some(rec) = doc.record(id) else {
            continue;
        };
        let Some(geo) = doc.session.get_object(&rec.guid) else {
            continue;
        };
        let xf = doc.world_xform(&rec.guid);
        let len = match geo {
            Geometry::Line(l) => Some(l.transformed(&xf).length()),
            Geometry::Polyline(p) => Some(p.transformed(&xf).length()),
            Geometry::NurbsCurve(c) => Some(c.transformed(&xf).length(None)),
            _ => None,
        };
        if let Some(l) = len
            && l.is_finite()
        {
            total_mm += l;
            curves += 1;
        }
    }
    if curves == 0 {
        return Err(Error::invalid(
            "Length measures lines, polylines and NURBS curves; none is selected",
        ));
    }
    let total_m = total_mm / MM_PER_METRE;
    Ok(CommandOutput {
        command_id: "measure.length".to_owned(),
        message: format!(
            "Length {} mm ({total_m:.4} m) · {curves} curve(s)",
            short_num(total_mm)
        ),
        created: Vec::new(),
        data: json!({ "length_mm": total_mm, "length_m": total_m, "curves": curves }),
    })
}

pub fn cmd_measure_area(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let ids = target_ids(doc, args);
    let (mut total_mm2, mut count) = (0.0_f64, 0_usize);
    for id in ids {
        let Some(rec) = doc.record(id) else {
            continue;
        };
        let Some(geo) = doc.session.get_object(&rec.guid) else {
            continue;
        };
        let xf = doc.world_xform(&rec.guid);
        if let Some(a) = geometry_world_area(geo, &xf)
            && a.is_finite()
        {
            total_mm2 += a;
            count += 1;
        }
    }
    if count == 0 {
        return Err(Error::invalid(
            "Area measures meshes, BReps, NURBS surfaces and elements; none is selected",
        ));
    }
    let total_m2 = total_mm2 / (MM_PER_METRE * MM_PER_METRE);
    Ok(CommandOutput {
        command_id: "measure.area".to_owned(),
        message: format!(
            "Area {} mm^2 ({total_m2:.6} m^2) · {count} object(s)",
            short_num(total_mm2)
        ),
        created: Vec::new(),
        data: json!({ "area_mm2": total_mm2, "area_m2": total_m2, "objects": count }),
    })
}

pub fn cmd_measure_length_bbox(doc: &mut Document, _args: &Value) -> Result<CommandOutput> {
    let b = doc.selection_or_scene_bounds();
    if !b.is_valid() {
        return Err(Error::invalid("no visible geometry for Length BoundingBox"));
    }
    let (mn, mx) = (b.min_point(), b.max_point());
    let (dx, dy, dz) = (mx[0] - mn[0], mx[1] - mn[1], mx[2] - mn[2]);
    let msg = format!(
        "Length BoundingBox · X {} · Y {} · Z {} mm",
        short_num(dx),
        short_num(dy),
        short_num(dz)
    );
    Ok(CommandOutput {
        command_id: "measure.length_bbox".to_owned(),
        message: msg,
        created: Vec::new(),
        data: json!({
            "size_mm": [dx, dy, dz],
            "size_m": [dx / MM_PER_METRE, dy / MM_PER_METRE, dz / MM_PER_METRE],
        }),
    })
}

fn geometry_world_area(geo: &Geometry, place: &Xform) -> Option<f64> {
    match geo {
        Geometry::Mesh(m) => Some(mesh_world_area(m, place)),
        Geometry::BRep(b) => Some(brep_world_area(b, place)),
        Geometry::NurbsSurface(s) => Some(nurbs_surface_area(&s.transformed(place))),
        Geometry::Element(e) => match e.geometry() {
            ElementGeometry::Mesh(m) => Some(mesh_world_area(m, place)),
            ElementGeometry::BRep(b) => Some(brep_world_area(b, place)),
            ElementGeometry::None => None,
        },
        _ => None,
    }
}

fn brep_world_area(brep: &BRep, place: &Xform) -> f64 {
    brep.face_meshes_q(Some((20.0, 0.005)))
        .iter()
        .map(|m| mesh_world_area(m, place))
        .sum()
}

fn mesh_world_area(mesh: &Mesh, place: &Xform) -> f64 {
    mesh.faces()
        .into_iter()
        .map(|f| face_world_area(mesh, f, place))
        .sum()
}

fn face_world_area(mesh: &Mesh, face: usize, place: &Xform) -> f64 {
    let world_triangle = |[a, b, c]: [usize; 3]| -> Option<[Point; 3]> {
        let a = mesh.vertex_point(a)?.transformed(place);
        let b = mesh.vertex_point(b)?.transformed(place);
        let c = mesh.vertex_point(c)?.transformed(place);
        Some([a, b, c])
    };
    let mut corner_triples = Vec::new();
    let mut cached = false;
    if let Some(stored) = mesh.triangulation.get(&face)
        && !stored.is_empty()
    {
        corner_triples.clone_from(stored);
        cached = true;
    } else if let Some(ring) = mesh.face.get(&face) {
        // No stored triangles: fan out from the first corner.
        for i in 1..ring.len().saturating_sub(1) {
            corner_triples.push([ring[0], ring[i], ring[i + 1]]);
        }
    }
    let mut tris = Vec::new();
    for corners in corner_triples {
        if let Some(triangle) = world_triangle(corners) {
            tris.push(triangle);
        }
    }
    let (mut summed, mut unsigned) = (Vector::new(0.0, 0.0, 0.0), 0.0_f64);
    for [a, b, c] in &tris {
        let cr = (b - a).cross(&(c - a));
        unsigned += cr.magnitude();
        summed += cr;
    }
    if cached || unsigned - summed.magnitude() <= 1.0e-12 * unsigned {
        return unsigned * 0.5;
    }
    let folded = tris
        .iter()
        .any(|[a, b, c]| (b - a).cross(&(c - a)).dot(&summed) < 0.0);
    if folded {
        summed.magnitude() * 0.5
    } else {
        unsigned * 0.5
    }
}

fn nurbs_surface_area(srf: &NurbsSurface) -> f64 {
    let (us, vs) = (srf.get_span_vector(0), srf.get_span_vector(1));
    let mut total = 0.0;
    for u in us.windows(2) {
        let (uh, um) = ((u[1] - u[0]) * 0.5, (u[1] + u[0]) * 0.5);
        for v in vs.windows(2) {
            let (vh, vm) = ((v[1] - v[0]) * 0.5, (v[1] + v[0]) * 0.5);
            for (su, wu) in GAUSS_8 {
                for (sv, wv) in GAUSS_8 {
                    let d = srf.evaluate(um + uh * su, vm + vh * sv, 1);
                    if let [_, dv, du] = d.as_slice() {
                        total += wu * wv * uh * vh * du.cross(dv).magnitude();
                    }
                }
            }
        }
    }
    total
}

fn short_num(v: f64) -> String {
    if v != 0.0 && v.abs() < 0.0005 {
        return format!("{v:.3e}");
    }
    let s = format!("{v:.3}");
    let t = s.trim_end_matches('0').trim_end_matches('.');
    if t == "-0" {
        "0".to_owned()
    } else {
        t.to_owned()
    }
}

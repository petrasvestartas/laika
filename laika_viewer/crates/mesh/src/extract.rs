//! Top-level `extract_geometry` dispatcher, polygonal `laika_rs::Mesh` `25 deg` crease filter,
//! timber `ElementFeature` Newell facing, and CAD layer color inheritance.

use crate::curves::{
    feature_outline_facing, push_line, push_nurbs_curve, push_obb, push_plane, push_point,
    push_point_cloud, push_polyline, push_polyline_segments, resolve_stroke_color,
};
use crate::layout::{GpuVertex, MarkerDot, StrokeSegment, pack_rgba8};
use crate::octahedral::{NO_FACING, oct32_encode, pack_facing_oct16};
use crate::surfaces::{push_brep, push_nurbs_surface};
use laika_rs::element::ElementGeometry;
use laika_rs::{AABB, Arrowhead, Color, Geometry, Mesh, Point};
use laika_viewer_model::{Error, Result};
use std::collections::HashMap;

/// Sharp crease dihedral threshold: `cos(25 deg) = 0.9063078` separates smooth shading from CAD creases.
pub const CREASE_COS: f32 = 0.906_307_8;

type EdgeKey = ([i64; 3], [i64; 3]);
type EdgeBucket = ([f32; 3], [f32; 3], Vec<[f32; 3]>);
type EdgeMap = HashMap<EdgeKey, EdgeBucket>;

/// Bounded tessellation caps protecting memory against hostile inputs (`AGENTS.md`).
#[derive(Clone, Copy, Debug)]
pub struct ExtractLimits {
    pub max_triangles: usize,
    pub max_segments: usize,
    pub max_points: usize,
    pub brep_vertex_budget: usize,
}

impl Default for ExtractLimits {
    fn default() -> Self {
        Self {
            max_triangles: 2_000_000,
            max_segments: 2_000_000,
            max_points: 5_000_000,
            brep_vertex_budget: 250_000,
        }
    }
}

/// GPU-ready primitives extracted for a single `laika_rs::Geometry` object at `object_row`.
#[derive(Clone, Debug, Default)]
pub struct DisplayBatch {
    pub vertices: Vec<GpuVertex>,
    pub indices: Vec<u32>,
    pub strokes: Vec<StrokeSegment>,
    pub markers: Vec<MarkerDot>,
    pub snap_endpoints: Vec<[f64; 3]>,
    pub local_bounds: AABB,
}

/// Extract triangles, topological/crease strokes, and point markers from `geometry`.
pub fn extract_geometry(
    geometry: &Geometry,
    object_row: u32,
    layer_rgba: [f32; 4],
    edge_rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<DisplayBatch> {
    let mut out = DisplayBatch {
        local_bounds: AABB::empty(),
        ..DisplayBatch::default()
    };
    match geometry {
        Geometry::Point(pt) => push_point(&mut out, pt, object_row, layer_rgba, 0)?,
        Geometry::Line(line) => {
            let rgba = resolve_stroke_color(&line.linecolor, layer_rgba, edge_rgba);
            push_line(&mut out, line, object_row, rgba, 0)?;
        }
        Geometry::Polyline(poly) => {
            let rgba = resolve_stroke_color(&poly.linecolor, layer_rgba, edge_rgba);
            push_polyline(&mut out, poly, object_row, rgba, limits)?;
        }
        Geometry::NurbsCurve(curve) => {
            let rgba = curve
                .linecolors
                .first()
                .map(|c| resolve_stroke_color(c, layer_rgba, edge_rgba))
                .unwrap_or_else(|| resolve_stroke_color(&Color::black(), layer_rgba, edge_rgba));
            push_nurbs_curve(&mut out, curve, object_row, rgba, limits)?;
        }
        Geometry::NurbsSurface(srf) => {
            push_nurbs_surface(&mut out, srf, object_row, layer_rgba, edge_rgba, limits)?;
        }
        Geometry::Mesh(mesh) => {
            push_mesh(&mut out, mesh, object_row, layer_rgba, edge_rgba, limits)?;
        }
        Geometry::BRep(brep) => {
            push_brep(&mut out, brep, object_row, layer_rgba, edge_rgba, limits)?;
        }
        Geometry::Element(elem) => {
            match elem.geometry() {
                ElementGeometry::Mesh(m) => {
                    push_mesh(&mut out, m, object_row, layer_rgba, edge_rgba, limits)?;
                }
                ElementGeometry::BRep(b) => {
                    push_brep(&mut out, b, object_row, layer_rgba, edge_rgba, limits)?;
                }
                ElementGeometry::None => {}
            }
            let feat_color = [0.76, 0.18, 0.16, 1.0];
            for (fi, feat) in elem.features.iter().enumerate() {
                if !feat.visible {
                    continue;
                }
                for poly in &feat.outlines {
                    let facing = feature_outline_facing(poly);
                    push_polyline_segments(
                        &mut out,
                        poly.get_points().as_slice(),
                        object_row,
                        feat_color,
                        2.2,
                        facing,
                        Arrowhead::NONE,
                        fi as u32,
                        limits,
                    )?;
                }
            }
        }
        Geometry::PointCloud(cloud) => {
            push_point_cloud(&mut out, cloud, object_row, layer_rgba, limits)?;
        }
        Geometry::Plane(pln) => push_plane(&mut out, pln, object_row, edge_rgba, limits)?,
        Geometry::OBB(obb) => push_obb(&mut out, obb, object_row, edge_rgba, limits)?,
    }
    Ok(out)
}

fn push_mesh(
    out: &mut DisplayBatch,
    mesh: &Mesh,
    object_row: u32,
    layer_rgba: [f32; 4],
    edge_rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    let rm = mesh.to_render();
    let tri_count = rm.indices.len() / 3;
    if tri_count > limits.max_triangles {
        return Err(Error::out_of_bounds(format!(
            "mesh ({tri_count} triangles) exceeds cap ({})",
            limits.max_triangles
        )));
    }

    let fallback_rgba = resolve_surface_color(mesh.objectcolor(), layer_rgba);
    let use_authored_colors = mesh.color_mode != laika_rs::mesh::ColorMode::OBJECTCOLOR
        || mesh.objectcolor().name != "lightgrey";
    let base_vertex = out.vertices.len() as u32;
    let has_smooth = rm
        .vertices
        .iter()
        .any(|v| v.normal[0].abs() + v.normal[1].abs() + v.normal[2].abs() > 1.0e-5);

    let mut edge_normals: EdgeMap = HashMap::new();

    if has_smooth {
        for v in &rm.vertices {
            emit_mesh_vert(
                out,
                v.position,
                oct32_encode(v.normal),
                use_authored_colors,
                v.color,
                fallback_rgba,
                object_row,
            );
        }
        for tri in rm.indices.chunks_exact(3) {
            let (Some(v0), Some(v1), Some(v2)) = (
                rm.vertices.get(tri[0] as usize),
                rm.vertices.get(tri[1] as usize),
                rm.vertices.get(tri[2] as usize),
            ) else {
                return Err(Error::out_of_bounds("mesh triangle index out of bounds"));
            };
            out.indices.extend_from_slice(&[
                base_vertex + tri[0],
                base_vertex + tri[1],
                base_vertex + tri[2],
            ]);
            let fnrm = triangle_normal(v0.position, v1.position, v2.position);
            for (a, b) in [
                (v0.position, v1.position),
                (v1.position, v2.position),
                (v2.position, v0.position),
            ] {
                record_edge(&mut edge_normals, a, b, fnrm);
            }
        }
    } else {
        for tri in rm.indices.chunks_exact(3) {
            let (Some(v0), Some(v1), Some(v2)) = (
                rm.vertices.get(tri[0] as usize),
                rm.vertices.get(tri[1] as usize),
                rm.vertices.get(tri[2] as usize),
            ) else {
                return Err(Error::out_of_bounds("mesh triangle index out of bounds"));
            };
            let fnrm = triangle_normal(v0.position, v1.position, v2.position);
            let (oct, idx0) = (oct32_encode(fnrm), out.vertices.len() as u32);
            for v in [v0, v1, v2] {
                emit_mesh_vert(
                    out,
                    v.position,
                    oct,
                    use_authored_colors,
                    v.color,
                    fallback_rgba,
                    object_row,
                );
            }
            out.indices.extend_from_slice(&[idx0, idx0 + 1, idx0 + 2]);
            for (a, b) in [
                (v0.position, v1.position),
                (v1.position, v2.position),
                (v2.position, v0.position),
            ] {
                record_edge(&mut edge_normals, a, b, fnrm);
            }
        }
    }

    let packed_edge = pack_rgba8(edge_rgba);
    let mut edges: Vec<_> = edge_normals.into_iter().collect();
    edges.sort_unstable_by_key(|(k, _)| *k);
    for (edge_idx, (_key, (pa, pb, normals))) in edges.into_iter().enumerate() {
        let (is_sharp, facing_oct) = match normals.as_slice() {
            [] => (false, NO_FACING),
            [_boundary] => (true, NO_FACING),
            [n0, n1, ..] => (dot3(*n0, *n1) < CREASE_COS, pack_facing_oct16(*n0, *n1)),
        };
        if is_sharp && out.strokes.len() < limits.max_segments {
            if out.snap_endpoints.len() < 256 {
                out.snap_endpoints
                    .push([f64::from(pa[0]), f64::from(pa[1]), f64::from(pa[2])]);
                out.snap_endpoints
                    .push([f64::from(pb[0]), f64::from(pb[1]), f64::from(pb[2])]);
            }
            out.strokes.push(StrokeSegment {
                p0: pa,
                width_px: 1.4,
                p1: pb,
                object_row,
                color_rgba: packed_edge,
                head_kind: 0,
                sub_id: edge_idx as u32,
                facing_oct,
            });
        }
    }
    Ok(())
}

fn emit_mesh_vert(
    out: &mut DisplayBatch,
    pos: [f32; 3],
    normal: u32,
    authored: bool,
    v_col: [f32; 4],
    fallback: [f32; 4],
    object_row: u32,
) {
    grow_bounds(
        &mut out.local_bounds,
        &Point::new(f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2])),
    );
    out.vertices.push(GpuVertex {
        position: pos,
        normal,
        color_rgba: pack_rgba8(if authored { v_col } else { fallback }),
        object_row,
    });
}

pub(crate) fn resolve_surface_color(authored: &Color, layer_rgba: [f32; 4]) -> [f32; 4] {
    if authored.a <= 0.0 || authored.name == "lightgrey" {
        layer_rgba
    } else {
        [authored.r, authored.g, authored.b, authored.a]
    }
}

pub(crate) fn unit_f32(v: [f32; 3]) -> Option<[f32; 3]> {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (len > 1.0e-8 && len.is_finite()).then(|| [v[0] / len, v[1] / len, v[2] / len])
}

pub(crate) fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn dist_sq(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    dx * dx + dy * dy + dz * dz
}

pub(crate) fn triangle_normal(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    unit_f32([
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ])
    .unwrap_or([0.0, 0.0, 1.0])
}

fn record_edge(map: &mut EdgeMap, a: [f32; 3], b: [f32; 3], normal: [f32; 3]) {
    let qa = [
        (f64::from(a[0]) * 100.0).round() as i64,
        (f64::from(a[1]) * 100.0).round() as i64,
        (f64::from(a[2]) * 100.0).round() as i64,
    ];
    let qb = [
        (f64::from(b[0]) * 100.0).round() as i64,
        (f64::from(b[1]) * 100.0).round() as i64,
        (f64::from(b[2]) * 100.0).round() as i64,
    ];
    if qa != qb {
        let (key, pa, pb) = if qa <= qb {
            ((qa, qb), a, b)
        } else {
            ((qb, qa), b, a)
        };
        map.entry(key)
            .or_insert_with(|| (pa, pb, Vec::with_capacity(2)))
            .2
            .push(normal);
    }
}

pub(crate) fn grow_bounds(bounds: &mut AABB, pt: &Point) {
    let single = AABB::from_point(pt, 0.0);
    *bounds = if bounds.is_valid() {
        AABB::merge(bounds, &single)
    } else {
        single
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_rs::{BRep, Primitives};
    use std::rc::Rc;

    #[test]
    fn brep_box_extracts_twelve_triangles_and_twelve_sharp_creases_without_diagonals() {
        let batch = extract_geometry(
            &Geometry::BRep(Rc::new(BRep::create_box(120.0, 240.0, 600.0))),
            0,
            [0.84, 0.74, 0.60, 1.0],
            [0.12, 0.13, 0.15, 1.0],
            ExtractLimits::default(),
        )
        .unwrap();
        assert_eq!(batch.indices.len(), 36);
        assert_eq!(batch.strokes.len(), 12);
        for v in &batch.vertices {
            let n = crate::octahedral::oct32_decode(v.normal).unwrap();
            assert!(n[0].abs().max(n[1].abs()).max(n[2].abs()) > 0.999);
        }
    }

    #[test]
    fn brep_cylinder_and_nurbs_wave_surface_preserve_analytic_normals_and_clean_borders() {
        let cyl = extract_geometry(
            &Geometry::BRep(Rc::new(BRep::create_cylinder(100.0, 300.0))),
            0,
            [0.84, 0.74, 0.60, 1.0],
            [0.12, 0.13, 0.15, 1.0],
            ExtractLimits::default(),
        )
        .unwrap();
        assert!(cyl.indices.len() >= 96);
        assert!(
            cyl.strokes
                .iter()
                .all(|s| (s.p0[2] - s.p1[2]).abs() < 1.0e-3)
        );

        let wave = extract_geometry(
            &Geometry::NurbsSurface(Rc::new(Primitives::wave_surface(400.0, 45.0))),
            1,
            [0.52, 0.68, 0.78, 1.0],
            [0.12, 0.13, 0.15, 1.0],
            ExtractLimits::default(),
        )
        .unwrap();
        assert!(wave.vertices.len() >= 625);
        assert!(!wave.strokes.is_empty());
    }
}

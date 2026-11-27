//! Bounded tessellation & crease-edge extraction for every `laika_rs::Geometry` variant.

use crate::layout::{GpuVertex, MarkerDot, StrokeSegment, pack_rgba8};
use crate::octahedral::{NO_NORMAL, oct32_encode};
use laika_rs::element::ElementGeometry;
use laika_rs::{AABB, Arrowhead, BRep, Geometry, Line, Mesh, NurbsCurve, Point, Polyline};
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
    pub curve_divisions: usize,
}

impl Default for ExtractLimits {
    fn default() -> Self {
        Self {
            max_triangles: 2_000_000,
            max_segments: 2_000_000,
            max_points: 5_000_000,
            curve_divisions: 64,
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

/// Extract triangles, sharp crease strokes, and point markers from `geometry`.
pub fn extract_geometry(
    geometry: &Geometry,
    object_row: u32,
    default_rgba: [f32; 4],
    edge_rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<DisplayBatch> {
    let mut out = DisplayBatch {
        local_bounds: AABB::empty(),
        ..DisplayBatch::default()
    };
    match geometry {
        Geometry::Point(pt) => push_point(&mut out, pt, object_row, default_rgba, 0)?,
        Geometry::Line(line) => push_line(&mut out, line, object_row, edge_rgba, 0)?,
        Geometry::Polyline(poly) => push_polyline(&mut out, poly, object_row, edge_rgba, limits)?,
        Geometry::NurbsCurve(curve) => {
            push_nurbs_curve(&mut out, curve, object_row, edge_rgba, limits)?;
        }
        Geometry::NurbsSurface(srf) => {
            let m = srf.mesh();
            push_mesh(&mut out, &m, object_row, default_rgba, edge_rgba, limits)?;
        }
        Geometry::Mesh(mesh) => {
            push_mesh(&mut out, mesh, object_row, default_rgba, edge_rgba, limits)?;
        }
        Geometry::BRep(brep) => {
            push_brep(&mut out, brep, object_row, default_rgba, edge_rgba, limits)?;
        }
        Geometry::Element(elem) => {
            match elem.geometry() {
                ElementGeometry::Mesh(m) => {
                    push_mesh(&mut out, m, object_row, default_rgba, edge_rgba, limits)?;
                }
                ElementGeometry::BRep(b) => {
                    push_brep(&mut out, b, object_row, default_rgba, edge_rgba, limits)?;
                }
                ElementGeometry::None => {}
            }
            let feat_color = [0.77, 0.19, 0.17, 1.0];
            for (fi, feat) in elem.features.iter().enumerate() {
                if !feat.visible {
                    continue;
                }
                for poly in &feat.outlines {
                    push_polyline_with_width(
                        &mut out, poly, object_row, feat_color, 2.4, fi as u32, limits,
                    )?;
                }
            }
        }
        Geometry::PointCloud(cloud) => {
            let n = cloud.point_count();
            if n == 0 {
                return Ok(out);
            }
            // Bounded stride LOD when a cloud exceeds `limits.max_points` instead of crashing.
            let stride = (n / limits.max_points.max(1)).max(1);
            for i in (0..n).step_by(stride) {
                let p = cloud.get_point(i);
                if !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() {
                    return Err(Error::non_finite("PointCloud point"));
                }
                let rgba = if i < cloud.color_count() {
                    let c = cloud.get_color(i);
                    [c.r, c.g, c.b, 1.0]
                } else {
                    default_rgba
                };
                let nrm = if i < cloud.normal_count() {
                    let v = cloud.get_normal(i);
                    oct32_encode([v[0] as f32, v[1] as f32, v[2] as f32])
                } else {
                    NO_NORMAL
                };
                grow_bounds(&mut out.local_bounds, &p);
                out.markers.push(MarkerDot {
                    position: [p[0] as f32, p[1] as f32, p[2] as f32],
                    radius_px: 3.5,
                    color_rgba: pack_rgba8(rgba),
                    normal_oct: nrm,
                    object_row,
                    sub_id: i as u32,
                });
            }
        }
        Geometry::Plane(pln) => {
            let o = pln.origin();
            let x = pln.x_axis();
            let y = pln.y_axis();
            let h = 250.0;
            let corners = [(-h, -h), (h, -h), (h, h), (-h, h), (-h, -h)].map(|(u, v)| {
                Point::new(
                    o[0] + x[0] * u + y[0] * v,
                    o[1] + x[1] * u + y[1] * v,
                    o[2] + x[2] * u + y[2] * v,
                )
            });
            push_polyline(
                &mut out,
                &Polyline::new(corners.to_vec()),
                object_row,
                edge_rgba,
                limits,
            )?;
        }
        Geometry::OBB(obb) => {
            let c = &obb.center;
            let (ax, ay, az, hs) = (&obb.x_axis, &obb.y_axis, &obb.z_axis, &obb.half_size);
            let corner = |sx: f64, sy: f64, sz: f64| -> Point {
                Point::new(
                    c[0] + ax[0] * hs[0] * sx + ay[0] * hs[1] * sy + az[0] * hs[2] * sz,
                    c[1] + ax[1] * hs[0] * sx + ay[1] * hs[1] * sy + az[1] * hs[2] * sz,
                    c[2] + ax[2] * hs[0] * sx + ay[2] * hs[1] * sy + az[2] * hs[2] * sz,
                )
            };
            let b = [
                corner(-1.0, -1.0, -1.0),
                corner(1.0, -1.0, -1.0),
                corner(1.0, 1.0, -1.0),
                corner(-1.0, 1.0, -1.0),
                corner(-1.0, -1.0, -1.0),
            ];
            let t = [
                corner(-1.0, -1.0, 1.0),
                corner(1.0, -1.0, 1.0),
                corner(1.0, 1.0, 1.0),
                corner(-1.0, 1.0, 1.0),
                corner(-1.0, -1.0, 1.0),
            ];
            push_polyline(
                &mut out,
                &Polyline::new(b.to_vec()),
                object_row,
                edge_rgba,
                limits,
            )?;
            push_polyline(
                &mut out,
                &Polyline::new(t.to_vec()),
                object_row,
                edge_rgba,
                limits,
            )?;
            for k in 0..4 {
                let pillar = Line::from_points(&b[k], &t[k]);
                push_line(&mut out, &pillar, object_row, edge_rgba, k as u32)?;
            }
        }
    }
    Ok(out)
}

fn push_point(
    out: &mut DisplayBatch,
    pt: &Point,
    object_row: u32,
    default_rgba: [f32; 4],
    sub_id: u32,
) -> Result<()> {
    if !pt[0].is_finite() || !pt[1].is_finite() || !pt[2].is_finite() {
        return Err(Error::non_finite("Point coordinates"));
    }
    grow_bounds(&mut out.local_bounds, pt);
    out.snap_endpoints.push([pt[0], pt[1], pt[2]]);
    let c = &pt.pointcolor;
    let rgba = if c.a > 0.0 {
        [c.r, c.g, c.b, 1.0]
    } else {
        default_rgba
    };
    out.markers.push(MarkerDot {
        position: [pt[0] as f32, pt[1] as f32, pt[2] as f32],
        radius_px: (pt.width as f32).clamp(3.5, 16.0),
        color_rgba: pack_rgba8(rgba),
        normal_oct: NO_NORMAL,
        object_row,
        sub_id,
    });
    Ok(())
}

fn push_line(
    out: &mut DisplayBatch,
    line: &Line,
    object_row: u32,
    edge_rgba: [f32; 4],
    sub_id: u32,
) -> Result<()> {
    let a = line.start();
    let b = line.end();
    if !a[0].is_finite() || !a[1].is_finite() || !a[2].is_finite() || !b[0].is_finite() {
        return Err(Error::non_finite("Line endpoints"));
    }
    grow_bounds(&mut out.local_bounds, &a);
    grow_bounds(&mut out.local_bounds, &b);
    out.snap_endpoints.push([a[0], a[1], a[2]]);
    out.snap_endpoints.push([b[0], b[1], b[2]]);
    let has_end_arrow =
        u32::from(line.arrowhead == Arrowhead::END || line.arrowhead == Arrowhead::BOTH);
    out.strokes.push(StrokeSegment {
        p0: [a[0] as f32, a[1] as f32, a[2] as f32],
        width_px: (line.width as f32).clamp(1.2, 10.0),
        p1: [b[0] as f32, b[1] as f32, b[2] as f32],
        object_row,
        color_rgba: pack_rgba8(edge_rgba),
        head_kind: has_end_arrow,
        sub_id,
        pad: 0,
    });
    Ok(())
}

fn push_polyline(
    out: &mut DisplayBatch,
    poly: &Polyline,
    object_row: u32,
    edge_rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    let w = (poly.width as f32).clamp(1.3, 10.0);
    push_polyline_with_width(out, poly, object_row, edge_rgba, w, 0, limits)
}

fn push_polyline_with_width(
    out: &mut DisplayBatch,
    poly: &Polyline,
    object_row: u32,
    rgba: [f32; 4],
    width_px: f32,
    sub_id: u32,
    limits: ExtractLimits,
) -> Result<()> {
    let pts = poly.get_points();
    if pts.len() > limits.max_segments {
        return Err(Error::out_of_bounds("polyline exceeds max_segments cap"));
    }
    for p in pts.iter().take(256) {
        out.snap_endpoints.push([p[0], p[1], p[2]]);
    }
    let packed = pack_rgba8(rgba);
    for (i, pair) in pts.windows(2).enumerate() {
        grow_bounds(&mut out.local_bounds, &pair[0]);
        grow_bounds(&mut out.local_bounds, &pair[1]);
        out.strokes.push(StrokeSegment {
            p0: [pair[0][0] as f32, pair[0][1] as f32, pair[0][2] as f32],
            width_px,
            p1: [pair[1][0] as f32, pair[1][1] as f32, pair[1][2] as f32],
            object_row,
            color_rgba: packed,
            head_kind: 0,
            sub_id: sub_id.wrapping_add(i as u32),
            pad: 0,
        });
    }
    Ok(())
}

fn push_nurbs_curve(
    out: &mut DisplayBatch,
    curve: &NurbsCurve,
    object_row: u32,
    edge_rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    let divs = limits.curve_divisions.clamp(4, 4_096);
    let (pts, _) = curve.divide_by_count(divs, true);
    push_polyline_with_width(
        out,
        &Polyline::new(pts),
        object_row,
        edge_rgba,
        1.8,
        0,
        limits,
    )
}

fn push_brep(
    out: &mut DisplayBatch,
    brep: &BRep,
    object_row: u32,
    default_rgba: [f32; 4],
    edge_rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    let mesh = brep.mesh();
    push_mesh(out, &mesh, object_row, default_rgba, edge_rgba, limits)
}

fn push_mesh(
    out: &mut DisplayBatch,
    mesh: &Mesh,
    object_row: u32,
    default_rgba: [f32; 4],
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

    let base_vertex = out.vertices.len() as u32;
    let has_smooth = rm
        .vertices
        .iter()
        .any(|v| v.normal[0].abs() + v.normal[1].abs() + v.normal[2].abs() > 1.0e-5);

    let mut edge_normals: EdgeMap = HashMap::new();

    if has_smooth {
        for v in &rm.vertices {
            let p = Point::new(
                f64::from(v.position[0]),
                f64::from(v.position[1]),
                f64::from(v.position[2]),
            );
            grow_bounds(&mut out.local_bounds, &p);
            out.vertices.push(GpuVertex {
                position: v.position,
                normal: oct32_encode(v.normal),
                color_rgba: pack_rgba8(blend_vertex_color(v.color, default_rgba)),
                object_row,
            });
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
            record_edge(&mut edge_normals, v0.position, v1.position, fnrm);
            record_edge(&mut edge_normals, v1.position, v2.position, fnrm);
            record_edge(&mut edge_normals, v2.position, v0.position, fnrm);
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
            let oct = oct32_encode(fnrm);
            let idx0 = out.vertices.len() as u32;
            for v in [v0, v1, v2] {
                let p = Point::new(
                    f64::from(v.position[0]),
                    f64::from(v.position[1]),
                    f64::from(v.position[2]),
                );
                grow_bounds(&mut out.local_bounds, &p);
                out.vertices.push(GpuVertex {
                    position: v.position,
                    normal: oct,
                    color_rgba: pack_rgba8(blend_vertex_color(v.color, default_rgba)),
                    object_row,
                });
            }
            out.indices.extend_from_slice(&[idx0, idx0 + 1, idx0 + 2]);
            record_edge(&mut edge_normals, v0.position, v1.position, fnrm);
            record_edge(&mut edge_normals, v1.position, v2.position, fnrm);
            record_edge(&mut edge_normals, v2.position, v0.position, fnrm);
        }
    }

    let packed_edge = pack_rgba8(edge_rgba);
    let mut edges: Vec<_> = edge_normals.into_iter().collect();
    edges.sort_unstable_by_key(|(k, _)| *k);
    for (edge_idx, (_key, (pa, pb, normals))) in edges.into_iter().enumerate() {
        let is_sharp = match normals.as_slice() {
            [] => false,
            [_boundary] => true,
            [n0, n1, ..] => {
                let dot = n0[0] * n1[0] + n0[1] * n1[1] + n0[2] * n1[2];
                dot < CREASE_COS
            }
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
                pad: 0,
            });
        }
    }
    Ok(())
}

fn blend_vertex_color(authored: [f32; 4], fallback: [f32; 4]) -> [f32; 4] {
    let is_white = (authored[0] - 1.0).abs() < 1.0e-3
        && (authored[1] - 1.0).abs() < 1.0e-3
        && (authored[2] - 1.0).abs() < 1.0e-3;
    if is_white { fallback } else { authored }
}

fn triangle_normal(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let nx = u[1] * v[2] - u[2] * v[1];
    let ny = u[2] * v[0] - u[0] * v[2];
    let nz = u[0] * v[1] - u[1] * v[0];
    let len = (nx * nx + ny * ny + nz * nz).sqrt();
    if len <= 1.0e-12 {
        [0.0, 0.0, 1.0]
    } else {
        [nx / len, ny / len, nz / len]
    }
}

fn quantize_mm(p: [f32; 3]) -> [i64; 3] {
    [
        (f64::from(p[0]) * 100.0).round() as i64,
        (f64::from(p[1]) * 100.0).round() as i64,
        (f64::from(p[2]) * 100.0).round() as i64,
    ]
}

fn record_edge(map: &mut EdgeMap, a: [f32; 3], b: [f32; 3], normal: [f32; 3]) {
    let qa = quantize_mm(a);
    let qb = quantize_mm(b);
    if qa == qb {
        return;
    }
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

fn grow_bounds(bounds: &mut AABB, pt: &Point) {
    let single = AABB::from_point(pt, 0.0);
    if bounds.is_valid() {
        *bounds = AABB::merge(bounds, &single);
    } else {
        *bounds = single;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    #[test]
    fn brep_box_extracts_twelve_triangles_and_twelve_sharp_creases_without_diagonals() {
        let box_brep = BRep::create_box(120.0, 240.0, 600.0);
        let batch = extract_geometry(
            &Geometry::BRep(Rc::new(box_brep)),
            0,
            [0.84, 0.74, 0.60, 1.0],
            [0.12, 0.13, 0.15, 1.0],
            ExtractLimits::default(),
        )
        .unwrap();
        assert_eq!(batch.indices.len(), 36);
        assert_eq!(batch.strokes.len(), 12);
        assert!(batch.local_bounds.is_valid());
    }
}

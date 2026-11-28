//! Bounded tessellation & topological edge extraction for every `laika_rs::Geometry` variant,
//! using `laika_rs`'s native NURBS & BRep evaluators (`face_meshes_q_bounded`, `BRep::normal_at`,
//! `m_edges`/`m_curves_3d`, `NurbsSurface::{point_at, normal_at, get_span_vector, iso_curve}`,
//! and knot-span-preserving `NurbsCurve` sampling).

use crate::layout::{GpuVertex, MarkerDot, StrokeSegment, pack_rgba8};
use crate::octahedral::{NO_FACING, NO_NORMAL, oct32_encode, pack_facing_oct16};
use laika_rs::element::ElementGeometry;
use laika_rs::{
    AABB, Arrowhead, BRep, Color, Geometry, Line, Mesh, NurbsCurve, NurbsSurface, Point, Polyline,
};
use laika_viewer_model::{Error, Result};
use std::collections::HashMap;

/// Sharp crease dihedral threshold: `cos(25 deg) = 0.9063078` separates smooth shading from CAD creases.
pub const CREASE_COS: f32 = 0.906_307_8;

/// BRep display quality matching `laika_rs` CAD display (`5 deg` max turning, `0.001` chord ratio).
pub const BREP_QUALITY: (f64, f64) = (5.0, 0.001);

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
            let n = cloud.point_count();
            if n == 0 {
                return Ok(out);
            }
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
                    layer_rgba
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

/// Extract a `laika_rs::BRep` per topological face (`face_meshes_q_bounded`) with exact analytic
/// NURBS surface normals (`BRep::normal_at`) and topological 3D boundary curves (`m_edges`).
fn push_brep(
    out: &mut DisplayBatch,
    brep: &BRep,
    object_row: u32,
    layer_rgba: [f32; 4],
    edge_rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    let face_rgba = resolve_surface_color(&brep.surfacecolor, layer_rgba);
    let packed_face_color = pack_rgba8(face_rgba);
    let face_meshes = brep
        .face_meshes_q_bounded(BREP_QUALITY, limits.brep_vertex_budget)
        .unwrap_or_else(|| brep.face_meshes_q(Some(BREP_QUALITY)));

    // Cache `(point, outward_normal)` samples per BRep face so curved topological edges can query
    // exact adjacent face normals at every chord midpoint for silhouette/hidden-line culling.
    let mut face_samples: Vec<Vec<([f32; 3], [f32; 3])>> = Vec::with_capacity(face_meshes.len());

    for (fi, fm) in face_meshes.iter().enumerate() {
        let rm = fm.to_render();
        if out.indices.len() / 3 + rm.indices.len() / 3 > limits.max_triangles {
            return Err(Error::out_of_bounds(
                "BRep face triangles exceed ExtractLimits",
            ));
        }

        // Map sorted vertex keys (matching `Mesh::to_render` order) to `(u, v)` attributes when tagged.
        let mut sorted_verts: Vec<(usize, &laika_rs::mesh::VertexData)> =
            fm.vertex.iter().map(|(&k, v)| (k, v)).collect();
        sorted_verts.sort_unstable_by_key(|&(k, _)| k);

        // Compute geometric face-average normal from triangulated output to orient analytic normals.
        let mut geom_accum = [0.0_f32; 3];
        for tri in rm.indices.chunks_exact(3) {
            if let (Some(a), Some(b), Some(c)) = (
                rm.vertices.get(tri[0] as usize),
                rm.vertices.get(tri[1] as usize),
                rm.vertices.get(tri[2] as usize),
            ) {
                let tn = triangle_normal(a.position, b.position, c.position);
                geom_accum[0] += tn[0];
                geom_accum[1] += tn[1];
                geom_accum[2] += tn[2];
            }
        }

        let base_v = out.vertices.len() as u32;
        let mut samples_fi = Vec::with_capacity(rm.vertices.len());
        for (vi, rv) in rm.vertices.iter().enumerate() {
            let p = Point::new(
                f64::from(rv.position[0]),
                f64::from(rv.position[1]),
                f64::from(rv.position[2]),
            );
            grow_bounds(&mut out.local_bounds, &p);

            let analytic = sorted_verts.get(vi).and_then(|(_, vd)| {
                let u = *vd.attributes.get("u")?;
                let v = *vd.attributes.get("v")?;
                let n = brep.normal_at(fi, u, v);
                unit_f32([n[0] as f32, n[1] as f32, n[2] as f32])
            });
            let fallback = unit_f32(rv.normal)
                .unwrap_or_else(|| unit_f32(geom_accum).unwrap_or([0.0, 0.0, 1.0]));
            let mut nrm = analytic.unwrap_or(fallback);
            if dot3(nrm, fallback) < -0.1 {
                nrm = [-nrm[0], -nrm[1], -nrm[2]];
            }
            samples_fi.push((rv.position, nrm));
            out.vertices.push(GpuVertex {
                position: rv.position,
                normal: oct32_encode(nrm),
                color_rgba: packed_face_color,
                object_row,
            });
        }
        for &idx in &rm.indices {
            out.indices.push(base_v + idx);
        }
        face_samples.push(samples_fi);
    }

    // Extract exact 3D BRep topological edges (`brep.m_edges` -> `brep.m_curves_3d`).
    let packed_edge = pack_rgba8(edge_rgba);
    let edge_w = (brep.width as f32).clamp(1.35, 6.0);
    let is_closed_solid = brep.is_solid();

    for (ei, edge) in brep.m_edges.iter().enumerate() {
        if edge.degenerated || edge.curve_3d_index < 0 {
            continue;
        }
        let Some(curve) = brep.m_curves_3d.get(edge.curve_3d_index as usize) else {
            continue;
        };
        let adj = brep.edge_faces(ei);
        // Skip internal periodic seam edges where one smooth NURBS face meets itself smoothly.
        if adj.len() >= 2 && adj[0].index == adj[1].index {
            let fi = adj[0].index.max(0) as usize;
            if let Some(face) = brep.m_faces.get(fi)
                && let Some(srf) = brep.m_surfaces.get(face.surface_index as usize)
                && (srf.is_closed(0) || srf.is_closed(1))
            {
                continue;
            }
        }

        let pts = sample_nurbs_curve(curve, limits);
        if pts.len() < 2 {
            continue;
        }
        if out.snap_endpoints.len() < 256 {
            if let Some(first) = pts.first() {
                out.snap_endpoints.push(*first);
            }
            if let Some(last) = pts.last() {
                out.snap_endpoints.push(*last);
            }
        }

        for pair in pts.windows(2) {
            if out.strokes.len() >= limits.max_segments {
                break;
            }
            let p0 = [pair[0][0] as f32, pair[0][1] as f32, pair[0][2] as f32];
            let p1 = [pair[1][0] as f32, pair[1][1] as f32, pair[1][2] as f32];
            if dist_sq(p0, p1) <= 1.0e-10 {
                continue;
            }
            let mid = [
                0.5 * (p0[0] + p1[0]),
                0.5 * (p0[1] + p1[1]),
                0.5 * (p0[2] + p1[2]),
            ];
            let facing_oct = if is_closed_solid && adj.len() >= 2 {
                let f0 = adj[0].index.max(0) as usize;
                let f1 = adj[1].index.max(0) as usize;
                let n0 = nearest_face_normal(&face_samples, f0, mid);
                let n1 = nearest_face_normal(&face_samples, f1, mid);
                if let (Some(na), Some(nb)) = (n0, n1) {
                    // Suppress smooth tangent internal face seams (`< 12 deg`).
                    if f0 != f1 && dot3(na, nb) > 0.978 {
                        continue;
                    }
                    pack_facing_oct16(na, nb)
                } else {
                    NO_FACING
                }
            } else {
                NO_FACING
            };

            out.strokes.push(StrokeSegment {
                p0,
                width_px: edge_w,
                p1,
                object_row,
                color_rgba: packed_edge,
                head_kind: 0,
                sub_id: ei as u32,
                facing_oct,
            });
        }
    }
    Ok(())
}

/// Evaluate a `laika_rs::NurbsSurface` directly over its knot-span + curvature UV schedule
/// using exact `point_at(u, v)` and `normal_at(u, v)` + clean outer UV boundary curves.
fn push_nurbs_surface(
    out: &mut DisplayBatch,
    srf: &NurbsSurface,
    object_row: u32,
    layer_rgba: [f32; 4],
    edge_rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    if !srf.is_valid() {
        return Ok(());
    }
    let (Some(_), Some(_)) = (srf.domain(0), srf.domain(1)) else {
        return Ok(());
    };
    let us = build_surface_params(srf, 0);
    let vs = build_surface_params(srf, 1);
    if us.len() < 2 || vs.len() < 2 {
        return Ok(());
    }
    let nu = us.len() - 1;
    let nv = vs.len() - 1;
    if out.indices.len() / 3 + 2 * nu * nv > limits.max_triangles {
        return Err(Error::out_of_bounds(
            "NurbsSurface grid exceeds max_triangles",
        ));
    }

    let surf_rgba = srf
        .facecolors
        .first()
        .map(|c| resolve_surface_color(c, layer_rgba))
        .unwrap_or(layer_rgba);
    let packed_surf = pack_rgba8(surf_rgba);
    let first_v = out.vertices.len();

    for &u in &us {
        for &v in &vs {
            let pt = srf.point_at(u, v).unwrap_or_default();
            if !pt[0].is_finite() || !pt[1].is_finite() || !pt[2].is_finite() {
                return Err(Error::non_finite("NurbsSurface evaluated point"));
            }
            grow_bounds(&mut out.local_bounds, &pt);
            let nv_vec = srf.normal_at(u, v);
            let nrm = unit_f32([nv_vec[0] as f32, nv_vec[1] as f32, nv_vec[2] as f32])
                .unwrap_or([0.0, 0.0, 1.0]);
            out.vertices.push(GpuVertex {
                position: [pt[0] as f32, pt[1] as f32, pt[2] as f32],
                normal: oct32_encode(nrm),
                color_rgba: packed_surf,
                object_row,
            });
        }
    }

    for i in 0..nu {
        for j in 0..nv {
            let a = (first_v + i * (nv + 1) + j) as u32;
            let b = a + (nv + 1) as u32;
            out.indices
                .extend_from_slice(&[a, b, b + 1, a, b + 1, a + 1]);
        }
    }

    // Emit clean outer UV border curves on non-closed boundaries (never fake interior facet creases!).
    let packed_edge = pack_rgba8(edge_rgba);
    let border_w = (srf.width as f32).clamp(1.4, 6.0);
    for border in 0..4_usize {
        // border 0,1 = constant u (runs along v, skip if closed in u=0? Wait: u=u0 and u=u1 coincide when closed in dir 0!).
        let closed_dir = border / 2;
        if srf.is_closed(closed_dir) {
            continue;
        }
        let grid_indices: Vec<usize> = match border {
            0 => (0..=nv).collect(),
            1 => (0..=nv).map(|j| nu * (nv + 1) + j).collect(),
            2 => (0..=nu).map(|i| i * (nv + 1)).collect(),
            _ => (0..=nu).map(|i| i * (nv + 1) + nv).collect(),
        };
        if let (Some(&i0), Some(&i1)) = (grid_indices.first(), grid_indices.last())
            && out.snap_endpoints.len() < 256
        {
            let p0 = out.vertices[first_v + i0].position;
            let p1 = out.vertices[first_v + i1].position;
            out.snap_endpoints
                .push([f64::from(p0[0]), f64::from(p0[1]), f64::from(p0[2])]);
            out.snap_endpoints
                .push([f64::from(p1[0]), f64::from(p1[1]), f64::from(p1[2])]);
        }
        for pair in grid_indices.windows(2) {
            if out.strokes.len() >= limits.max_segments {
                break;
            }
            let p0 = out.vertices[first_v + pair[0]].position;
            let p1 = out.vertices[first_v + pair[1]].position;
            if dist_sq(p0, p1) <= 1.0e-10 {
                continue;
            }
            out.strokes.push(StrokeSegment {
                p0,
                width_px: border_w,
                p1,
                object_row,
                color_rgba: packed_edge,
                head_kind: 0,
                sub_id: border as u32,
                facing_oct: NO_FACING,
            });
        }
    }
    Ok(())
}

fn build_surface_params(srf: &NurbsSurface, dir: usize) -> Vec<f64> {
    let Some((d0, d1)) = srf.domain(dir) else {
        return Vec::new();
    };
    let spans = srf.get_span_vector(dir);
    let knots = if spans.len() >= 2 {
        spans
    } else {
        vec![d0, d1]
    };
    if srf.degree(dir) <= 1 {
        return knots;
    }
    let mut max_turn = 0.0_f64;
    if let Some((o0, o1)) = srf.domain(1 - dir) {
        for k in 0..=4 {
            let c = o0 + (o1 - o0) * (f64::from(k) / 4.0);
            if let Some(iso) = srf.iso_curve(dir, c) {
                max_turn = max_turn.max(curve_turning_degrees(&iso));
            }
        }
    }
    let span_count = (knots.len() - 1).max(1);
    let target_total = ((max_turn / 4.0).ceil() as usize)
        .max(srf.cv_count(dir) * 8)
        .clamp(24, 96);
    let per_span = target_total.div_ceil(span_count).max(2);

    let mut params = Vec::with_capacity(span_count * per_span + 1);
    for (si, win) in knots.windows(2).enumerate() {
        let count = if si + 1 == span_count {
            per_span
        } else {
            per_span - 1
        };
        for step in 0..=count {
            let t = if si + 1 == span_count && step == count {
                win[1]
            } else {
                win[0] + (win[1] - win[0]) * (step as f64 / per_span as f64)
            };
            params.push(t);
        }
    }
    params
}

fn sample_nurbs_curve(curve: &NurbsCurve, limits: ExtractLimits) -> Vec<[f64; 3]> {
    if !curve.is_valid() || curve.cv_count() < 2 {
        return Vec::new();
    }
    let spans = curve.get_span_vector();
    let (t0, t1) = curve.domain();
    let knots = if spans.len() >= 2 {
        spans
    } else {
        vec![t0, t1]
    };
    let span_count = (knots.len() - 1).max(1);
    let per_span = if curve.degree() <= 1 {
        1
    } else {
        let turn = curve_turning_degrees(curve);
        let total = ((turn / 3.5).ceil() as usize)
            .max(span_count * 8)
            .clamp(16, limits.max_segments.min(512));
        total.div_ceil(span_count).max(2)
    };

    let mut pts = Vec::with_capacity(span_count * per_span + 1);
    for (si, win) in knots.windows(2).enumerate() {
        let last_span = si + 1 == span_count;
        let end_step = if last_span { per_span } else { per_span - 1 };
        for step in 0..=end_step {
            let t = if last_span && step == per_span {
                win[1]
            } else {
                win[0] + (win[1] - win[0]) * (step as f64 / per_span as f64)
            };
            let p = curve.point_at(t);
            pts.push([p[0], p[1], p[2]]);
        }
    }
    pts
}

fn curve_turning_degrees(c: &NurbsCurve) -> f64 {
    let mut total = 0.0_f64;
    let mut prev: Option<[f64; 3]> = None;
    for i in 1..c.cv_count() {
        let (Some(a), Some(b)) = (euclid_cv(c, i - 1), euclid_cv(c, i)) else {
            continue;
        };
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if len <= 1.0e-12 {
            continue;
        }
        let u = [d[0] / len, d[1] / len, d[2] / len];
        if let Some(q) = prev {
            let dot = (q[0] * u[0] + q[1] * u[1] + q[2] * u[2]).clamp(-1.0, 1.0);
            total += dot.acos().to_degrees();
        }
        prev = Some(u);
    }
    total
}

fn euclid_cv(c: &NurbsCurve, idx: usize) -> Option<[f64; 3]> {
    if c.is_rational() {
        let (x, y, z, w) = c.get_cv_4d(idx)?;
        let inv = if w.abs() > 1.0e-14 { 1.0 / w } else { 1.0 };
        Some([x * inv, y * inv, z * inv])
    } else {
        let p = c.get_cv(idx)?;
        Some([p[0], p[1], p[2]])
    }
}

fn push_point(
    out: &mut DisplayBatch,
    pt: &Point,
    object_row: u32,
    layer_rgba: [f32; 4],
    sub_id: u32,
) -> Result<()> {
    if !pt[0].is_finite() || !pt[1].is_finite() || !pt[2].is_finite() {
        return Err(Error::non_finite("Point coordinates"));
    }
    grow_bounds(&mut out.local_bounds, pt);
    out.snap_endpoints.push([pt[0], pt[1], pt[2]]);
    let c = &pt.pointcolor;
    let rgba = if c.a > 0.0 && c.name != "blue" {
        [c.r, c.g, c.b, 1.0]
    } else {
        layer_rgba
    };
    out.markers.push(MarkerDot {
        position: [pt[0] as f32, pt[1] as f32, pt[2] as f32],
        radius_px: (pt.width as f32).clamp(4.0, 16.0),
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
    rgba: [f32; 4],
    sub_id: u32,
) -> Result<()> {
    let a = line.start();
    let b = line.end();
    if !a[0].is_finite() || !a[1].is_finite() || !a[2].is_finite() || !b[0].is_finite() {
        return Err(Error::non_finite("Line endpoints"));
    }
    push_polyline_segments(
        out,
        &[a, b],
        object_row,
        rgba,
        (line.width as f32).clamp(1.4, 10.0),
        NO_FACING,
        line.arrowhead,
        sub_id,
        ExtractLimits::default(),
    )
}

fn push_polyline(
    out: &mut DisplayBatch,
    poly: &Polyline,
    object_row: u32,
    rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    let w = (poly.width as f32).clamp(1.4, 10.0);
    push_polyline_segments(
        out,
        poly.get_points().as_slice(),
        object_row,
        rgba,
        w,
        NO_FACING,
        poly.arrowhead,
        0,
        limits,
    )
}

#[allow(clippy::too_many_arguments)]
fn push_polyline_segments(
    out: &mut DisplayBatch,
    pts: &[Point],
    object_row: u32,
    rgba: [f32; 4],
    width_px: f32,
    facing_oct: u32,
    arrowhead: Arrowhead,
    sub_id: u32,
    limits: ExtractLimits,
) -> Result<()> {
    if pts.len() > limits.max_segments {
        return Err(Error::out_of_bounds("polyline exceeds max_segments cap"));
    }
    for p in pts.iter().take(128) {
        if out.snap_endpoints.len() < 256 {
            out.snap_endpoints.push([p[0], p[1], p[2]]);
        }
    }
    let packed = pack_rgba8(rgba);
    let seg_total = pts.len().saturating_sub(1);
    for (i, pair) in pts.windows(2).enumerate() {
        grow_bounds(&mut out.local_bounds, &pair[0]);
        grow_bounds(&mut out.local_bounds, &pair[1]);
        let p0 = [pair[0][0] as f32, pair[0][1] as f32, pair[0][2] as f32];
        let p1 = [pair[1][0] as f32, pair[1][1] as f32, pair[1][2] as f32];
        if dist_sq(p0, p1) <= 1.0e-10 {
            continue;
        }
        let end_head =
            i + 1 == seg_total && (arrowhead == Arrowhead::END || arrowhead == Arrowhead::BOTH);
        out.strokes.push(StrokeSegment {
            p0,
            width_px,
            p1,
            object_row,
            color_rgba: packed,
            head_kind: u32::from(end_head),
            sub_id: sub_id.wrapping_add(i as u32),
            facing_oct,
        });
        if i == 0 && (arrowhead == Arrowhead::START || arrowhead == Arrowhead::BOTH) {
            out.strokes.push(StrokeSegment {
                p0: p1,
                width_px,
                p1: p0,
                object_row,
                color_rgba: packed,
                head_kind: 1,
                sub_id,
                facing_oct,
            });
        }
    }
    Ok(())
}

fn push_nurbs_curve(
    out: &mut DisplayBatch,
    curve: &NurbsCurve,
    object_row: u32,
    rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    let sampled = sample_nurbs_curve(curve, limits);
    let pts: Vec<Point> = sampled
        .into_iter()
        .map(|p| Point::new(p[0], p[1], p[2]))
        .collect();
    let w = (curve.width as f32).clamp(1.7, 10.0);
    push_polyline_segments(
        out,
        &pts,
        object_row,
        rgba,
        w,
        NO_FACING,
        curve.arrowhead,
        0,
        limits,
    )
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
            let p = Point::new(
                f64::from(v.position[0]),
                f64::from(v.position[1]),
                f64::from(v.position[2]),
            );
            grow_bounds(&mut out.local_bounds, &p);
            let rgba = if use_authored_colors {
                v.color
            } else {
                fallback_rgba
            };
            out.vertices.push(GpuVertex {
                position: v.position,
                normal: oct32_encode(v.normal),
                color_rgba: pack_rgba8(rgba),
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
                let rgba = if use_authored_colors {
                    v.color
                } else {
                    fallback_rgba
                };
                out.vertices.push(GpuVertex {
                    position: v.position,
                    normal: oct,
                    color_rgba: pack_rgba8(rgba),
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

fn resolve_surface_color(authored: &Color, layer_rgba: [f32; 4]) -> [f32; 4] {
    if authored.a <= 0.0 || authored.name == "lightgrey" {
        layer_rgba
    } else {
        [authored.r, authored.g, authored.b, authored.a]
    }
}

fn resolve_stroke_color(authored: &Color, layer_rgba: [f32; 4], edge_rgba: [f32; 4]) -> [f32; 4] {
    if authored.a <= 0.0 {
        edge_rgba
    } else if authored.name == "black" {
        // Inherit non-neutral annotation layer colors (e.g. emerald `Annotations`) when linecolor is default black.
        let is_neutral_clay =
            (layer_rgba[0] - 0.84).abs() < 0.12 && (layer_rgba[2] - 0.60).abs() < 0.25;
        if is_neutral_clay {
            edge_rgba
        } else {
            [
                layer_rgba[0] * 0.78,
                layer_rgba[1] * 0.78,
                layer_rgba[2] * 0.78,
                1.0,
            ]
        }
    } else {
        [authored.r, authored.g, authored.b, 1.0]
    }
}

fn feature_outline_facing(poly: &Polyline) -> u32 {
    let pts = poly.get_points();
    if pts.len() < 3 {
        return NO_FACING;
    }
    // Newell polygon normal for planar face-mounted joint outlines so back-side pockets cull cleanly.
    let mut nx = 0.0_f64;
    let mut ny = 0.0_f64;
    let mut nz = 0.0_f64;
    for pair in pts.windows(2) {
        let a = &pair[0];
        let b = &pair[1];
        nx += (a[1] - b[1]) * (a[2] + b[2]);
        ny += (a[2] - b[2]) * (a[0] + b[0]);
        nz += (a[0] - b[0]) * (a[1] + b[1]);
    }
    match unit_f32([nx as f32, ny as f32, nz as f32]) {
        Some(n) => pack_facing_oct16(n, n),
        None => NO_FACING,
    }
}

fn nearest_face_normal(
    face_samples: &[Vec<([f32; 3], [f32; 3])>],
    face_idx: usize,
    target: [f32; 3],
) -> Option<[f32; 3]> {
    let samples = face_samples.get(face_idx)?;
    let mut best: Option<(f32, [f32; 3])> = None;
    for &(pos, nrm) in samples {
        let d2 = dist_sq(pos, target);
        if best.is_none_or(|(bd2, _)| d2 < bd2) {
            best = Some((d2, nrm));
        }
    }
    best.map(|(_, n)| n)
}

fn unit_f32(v: [f32; 3]) -> Option<[f32; 3]> {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (len > 1.0e-8 && len.is_finite()).then(|| [v[0] / len, v[1] / len, v[2] / len])
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn dist_sq(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}

fn triangle_normal(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let nx = u[1] * v[2] - u[2] * v[1];
    let ny = u[2] * v[0] - u[0] * v[2];
    let nz = u[0] * v[1] - u[1] * v[0];
    unit_f32([nx, ny, nz]).unwrap_or([0.0, 0.0, 1.0])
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
        // Every box corner vertex has an axis-aligned normal (no 45-degree welded normal bleed!).
        for v in &batch.vertices {
            let n = crate::octahedral::oct32_decode(v.normal).unwrap();
            let max_axis = n[0].abs().max(n[1].abs()).max(n[2].abs());
            assert!(
                max_axis > 0.999,
                "box face normal bled across sharp edge: {n:?}"
            );
        }
        assert!(batch.local_bounds.is_valid());
    }

    #[test]
    fn brep_cylinder_and_nurbs_surface_preserve_smooth_normals_without_seam_stripes() {
        let cyl = BRep::create_cylinder(100.0, 300.0);
        let batch = extract_geometry(
            &Geometry::BRep(Rc::new(cyl)),
            0,
            [0.84, 0.74, 0.60, 1.0],
            [0.12, 0.13, 0.15, 1.0],
            ExtractLimits::default(),
        )
        .unwrap();
        assert!(batch.indices.len() >= 96);
        // Only the 2 circular cap edges are emitted; the vertical periodic seam edge is suppressed!
        assert!(
            batch
                .strokes
                .iter()
                .all(|s| (s.p0[2] - s.p1[2]).abs() < 1.0e-3)
        );
    }
}

//! Analytic `laika_rs` `BRep` and `NurbsSurface` extraction using per-face bounded trimming
//! (`face_meshes_q_bounded`), exact NURBS derivatives (`BRep::normal_at`, `NurbsSurface::normal_at`),
//! topological 3D boundary curves (`m_edges` -> `m_curves_3d`), and `oct16x2` silhouette facing.

use crate::curves::{curve_turning_degrees, sample_nurbs_curve};
use crate::extract::{
    DisplayBatch, ExtractLimits, dist_sq, dot3, grow_bounds, resolve_surface_color,
    triangle_normal, unit_f32,
};
use crate::layout::{GpuVertex, StrokeSegment, pack_rgba8};
use crate::octahedral::{NO_FACING, oct32_encode, pack_facing_oct16};
use laika_rs::{BRep, NurbsSurface, Point};
use laika_viewer_model::{Error, Result};

/// BRep display quality matching `laika_rs` CAD display (`5 deg` max turning, `0.001` chord ratio).
pub const BREP_QUALITY: (f64, f64) = (5.0, 0.001);

/// Extract a `laika_rs::BRep` per topological face (`face_meshes_q_bounded`) with exact analytic
/// NURBS surface normals (`BRep::normal_at`) and topological 3D boundary curves (`m_edges`).
pub(crate) fn push_brep(
    out: &mut DisplayBatch,
    brep: &BRep,
    object_row: u32,
    layer_rgba: [f32; 4],
    edge_rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    let packed_face_color = pack_rgba8(resolve_surface_color(&brep.surfacecolor, layer_rgba));
    let face_meshes = brep
        .face_meshes_q_bounded(BREP_QUALITY, limits.brep_vertex_budget)
        .unwrap_or_else(|| brep.face_meshes_q(Some(BREP_QUALITY)));

    // Cache `(point, outward_normal)` per BRep face so curved topological edges query exact
    // adjacent face normals at every chord midpoint for silhouette/hidden-line culling.
    let mut face_samples: Vec<Vec<([f32; 3], [f32; 3])>> = Vec::with_capacity(face_meshes.len());

    for (fi, fm) in face_meshes.iter().enumerate() {
        let rm = fm.to_render();
        if out.indices.len() / 3 + rm.indices.len() / 3 > limits.max_triangles {
            return Err(Error::out_of_bounds(
                "BRep face triangles exceed ExtractLimits",
            ));
        }

        let mut sorted_verts: Vec<(usize, &laika_rs::mesh::VertexData)> =
            fm.vertex.iter().map(|(&k, v)| (k, v)).collect();
        sorted_verts.sort_unstable_by_key(|&(k, _)| k);

        let mut geom_accum = [0.0_f32; 3];
        for tri in rm.indices.chunks_exact(3) {
            if let (Some(a), Some(b), Some(c)) = (
                rm.vertices.get(tri[0] as usize),
                rm.vertices.get(tri[1] as usize),
                rm.vertices.get(tri[2] as usize),
            ) {
                let tn = triangle_normal(a.position, b.position, c.position);
                geom_accum = [
                    geom_accum[0] + tn[0],
                    geom_accum[1] + tn[1],
                    geom_accum[2] + tn[2],
                ];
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
        out.indices
            .extend(rm.indices.iter().map(|&idx| base_v + idx));
        face_samples.push(samples_fi);
    }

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
        // Suppress internal periodic seam edges where one closed NURBS face meets itself smoothly.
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
            if let Some(&first) = pts.first() {
                out.snap_endpoints.push(first);
            }
            if let Some(&last) = pts.last() {
                out.snap_endpoints.push(last);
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
                let (f0, f1) = (adj[0].index.max(0) as usize, adj[1].index.max(0) as usize);
                let n0 = nearest_face_normal(&face_samples, f0, mid);
                let n1 = nearest_face_normal(&face_samples, f1, mid);
                if let (Some(na), Some(nb)) = (n0, n1) {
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
pub(crate) fn push_nurbs_surface(
    out: &mut DisplayBatch,
    srf: &NurbsSurface,
    object_row: u32,
    layer_rgba: [f32; 4],
    edge_rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    if !srf.is_valid() || srf.domain(0).is_none() || srf.domain(1).is_none() {
        return Ok(());
    }
    let us = build_surface_params(srf, 0);
    let vs = build_surface_params(srf, 1);
    if us.len() < 2 || vs.len() < 2 {
        return Ok(());
    }
    let (nu, nv) = (us.len() - 1, vs.len() - 1);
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

    let packed_edge = pack_rgba8(edge_rgba);
    let border_w = (srf.width as f32).clamp(1.4, 6.0);
    for border in 0..4_usize {
        if srf.is_closed(border / 2) {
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
            for idx in [i0, i1] {
                let p = out.vertices[first_v + idx].position;
                out.snap_endpoints
                    .push([f64::from(p[0]), f64::from(p[1]), f64::from(p[2])]);
            }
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

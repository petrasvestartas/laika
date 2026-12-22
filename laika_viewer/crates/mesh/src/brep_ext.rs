//! Analytic `laika_rs::BRep` extraction with single-pass `O(F + E)` edge-to-face adjacency,
//! zero-allocation stack `eval_curve_fast` / `eval_surface_fast` pcurve/normal evaluation,
//! C0-split `rv.normal` preservation, seam suppression, and `oct16x2` silhouette facing.

use crate::extract::{
    DisplayBatch, ExtractLimits, dist_sq, dot3, grow_bounds_xyz, resolve_surface_color, unit_f32,
};
use crate::layout::{GpuVertex, STROKE_SURFACE_EDGE, StrokeSegment, pack_rgba8};
use crate::mesh_ext::triangle_normal;
use crate::nurbs_eval::{eval_curve_fast, eval_surface_fast, sample_nurbs_curve};
use crate::octahedral::{NO_FACING, oct32_encode, pack_facing_oct16};
use laika_rs::brep::{BRepOrientation, BRepRef};
use laika_rs::{BRep, NurbsSurface};
use laika_viewer_model::{Error, Result};

/// BRep display quality matching `laika_rs` CAD display (`5 deg` max turning, `0.001` chord ratio).
pub const BREP_QUALITY: (f64, f64) = (5.0, 0.001);
/// Coarser fallback qualities tried under `brep_vertex_budget`.
pub const BREP_FALLBACK_QUALITIES: [(f64, f64); 2] = [(15.0, 0.004), (30.0, 0.01)];
/// Budget multiplier for the coarsest fallback on heavily mortised curved timber solids.
pub const BREP_LAST_BUDGET_FACTOR: usize = 32;

fn bounded_face_meshes(brep: &BRep, vertex_budget: usize) -> Result<Vec<laika_rs::Mesh>> {
    if brep.m_surfaces.iter().any(|s| s.m_mesh.is_some()) {
        return Ok(brep.face_meshes_q(Some(BREP_QUALITY)));
    }
    let [coarse, coarsest] = BREP_FALLBACK_QUALITIES;
    for quality in [BREP_QUALITY, coarse, coarsest] {
        if let Some(meshes) = brep.face_meshes_q_bounded(quality, vertex_budget) {
            return Ok(meshes);
        }
    }
    let last_budget = vertex_budget.saturating_mul(BREP_LAST_BUDGET_FACTOR);
    match brep.face_meshes_q_bounded(coarsest, last_budget) {
        Some(meshes) => Ok(meshes),
        None => Err(Error::out_of_bounds(
            "BRep tessellation exceeds vertex budget at every display quality",
        )),
    }
}

pub(crate) fn push_brep(
    out: &mut DisplayBatch,
    brep: &BRep,
    object_row: u32,
    layer_rgba: [f32; 4],
    edge_rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    let packed_face_color = pack_rgba8(resolve_surface_color(&brep.surfacecolor, layer_rgba));
    let face_meshes = bounded_face_meshes(brep, limits.brep_vertex_budget)?;
    let mut face_samples: Vec<Vec<([f32; 3], [f32; 3])>> = Vec::with_capacity(face_meshes.len());

    for fm in &face_meshes {
        let rm = fm.to_render();
        if out.indices.len() / 3 + rm.indices.len() / 3 > limits.max_triangles {
            return Err(Error::out_of_bounds(
                "BRep face triangles exceed ExtractLimits",
            ));
        }
        let mut geom_accum = [0.0_f32; 3];
        for tri in rm.indices.as_chunks::<3>().0 {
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
        let stride = (rm.vertices.len() / 64).max(1);
        let mut samples_fi = Vec::with_capacity(rm.vertices.len().div_ceil(stride));
        out.vertices.reserve(rm.vertices.len());
        out.indices.reserve(rm.indices.len());
        let fallback_face = unit_f32(geom_accum).unwrap_or([0.0, 0.0, 1.0]);
        for (vi, rv) in rm.vertices.iter().enumerate() {
            if !rv.position[0].is_finite()
                || !rv.position[1].is_finite()
                || !rv.position[2].is_finite()
            {
                return Err(Error::non_finite("BRep vertex coordinates"));
            }
            grow_bounds_xyz(&mut out.local_bounds, rv.position.map(f64::from));
            let nrm = unit_f32(rv.normal).unwrap_or(fallback_face);
            if vi % stride == 0 {
                samples_fi.push((rv.position, nrm));
            }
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

    let edge_w = crate::curves::curve_pen_px(brep.width).min(6.0);
    let (packed_edge, is_closed_solid) = (pack_rgba8(edge_rgba), brep.is_solid());
    out.is_closed_solid |= is_closed_solid;
    let all_adj = build_all_edge_faces(brep);

    for (ei, edge) in brep.m_edges.iter().enumerate() {
        if edge.degenerated || edge.curve_3d_index < 0 {
            continue;
        }
        let Some(curve) = brep.m_curves_3d.get(edge.curve_3d_index as usize) else {
            continue;
        };
        let adj = all_adj.get(ei).map_or(&[][..], Vec::as_slice);
        if adj.len() >= 2 && adj[0].index == adj[1].index {
            let fi = adj[0].index.max(0) as usize;
            if let Some(surface) = face_surface(brep, fi)
                && (surface.is_closed(0) || surface.is_closed(1))
            {
                continue;
            }
        }
        let pts = sample_nurbs_curve(curve, limits);
        if pts.len() < 2 || (adj.len() >= 2 && is_smooth_seam(brep, &face_samples, ei, adj, &pts)) {
            continue;
        }
        if let (Some(&a), Some(&b)) = (pts.first(), pts.last())
            && out.snap_endpoints.len() < 256
        {
            out.snap_endpoints.extend_from_slice(&[a, b]);
        }

        let n_seg = (pts.len() - 1).max(1) as f64;
        for (si, pair) in pts.windows(2).enumerate() {
            if out.strokes.len() >= limits.max_segments {
                break;
            }
            if pair.iter().flatten().any(|v| !v.is_finite()) {
                return Err(Error::non_finite("BRep edge coordinates"));
            }
            let (p0, p1) = (pair[0].map(|v| v as f32), pair[1].map(|v| v as f32));
            if dist_sq(p0, p1) <= 1.0e-10 {
                continue;
            }
            let (frac, mid) = (
                (si as f64 + 0.5) / n_seg,
                [0, 1, 2].map(|k| 0.5 * (p0[k] + p1[k])),
            );
            let facing_oct = if is_closed_solid && adj.len() >= 2 {
                let normal_a = edge_face_nrm(brep, &face_samples, ei, &adj[0], frac, mid);
                let normal_b = edge_face_nrm(brep, &face_samples, ei, &adj[1], frac, mid);
                match (normal_a, normal_b) {
                    (Some(na), Some(nb)) => pack_facing_oct16(na, nb),
                    _ => NO_FACING,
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
                head_kind: STROKE_SURFACE_EDGE,
                sub_id: ei as u32,
                facing_oct,
            });
        }
    }
    Ok(())
}

fn build_all_edge_faces(brep: &BRep) -> Vec<Vec<BRepRef>> {
    let mut table = vec![Vec::with_capacity(2); brep.m_edges.len()];
    for fi in 0..brep.m_faces.len() {
        let fo = brep.face_orientation(fi);
        for wr in &brep.m_faces[fi].wires {
            for er in brep.wire_edges(wr) {
                if let Ok(edge_index) = usize::try_from(er.index)
                    && let Some(slot) = table.get_mut(edge_index)
                {
                    let composed = if fo == er.orientation {
                        BRepOrientation::Forward
                    } else {
                        BRepOrientation::Reversed
                    };
                    slot.push(BRepRef::new(fi as i32, composed));
                }
            }
        }
    }
    table
}

fn face_surface(brep: &BRep, fi: usize) -> Option<&NurbsSurface> {
    let face = brep.m_faces.get(fi)?;
    let surface_index = usize::try_from(face.surface_index).ok()?;
    brep.m_surfaces.get(surface_index)
}

fn is_smooth_seam(
    brep: &BRep,
    samples: &[Vec<([f32; 3], [f32; 3])>],
    ei: usize,
    adj: &[BRepRef],
    pts: &[[f64; 3]],
) -> bool {
    if adj[0].index == adj[1].index {
        return false;
    }
    for frac in [0.25_f64, 0.5, 0.75] {
        let idx = (((pts.len() - 1) as f64 * frac).round() as usize).min(pts.len() - 1);
        let mid = pts[idx].map(|v| v as f32);
        let normal_a = edge_face_nrm(brep, samples, ei, &adj[0], frac, mid);
        let normal_b = edge_face_nrm(brep, samples, ei, &adj[1], frac, mid);
        let (Some(na), Some(nb)) = (normal_a, normal_b) else {
            return false;
        };
        let is_smooth = dot3(na, nb) > crate::mesh_ext::CREASE_COS;
        if !is_smooth {
            return false;
        }
    }
    true
}

/// Normal of the face sample closest to `mid`; runs for every edge segment, so it is a plain loop.
fn nearest_normal(samples: &[([f32; 3], [f32; 3])], mid: [f32; 3]) -> Option<[f32; 3]> {
    let mut best_normal = samples.first()?.1;
    let mut best_distance = f32::INFINITY;
    for (point, normal) in samples {
        let distance = dist_sq(*point, mid);
        if distance < best_distance {
            best_distance = distance;
            best_normal = *normal;
        }
    }
    Some(best_normal)
}

fn edge_face_nrm(
    brep: &BRep,
    samples: &[Vec<([f32; 3], [f32; 3])>],
    ei: usize,
    u_ref: &BRepRef,
    frac: f64,
    mid: [f32; 3],
) -> Option<[f32; 3]> {
    let fi = u_ref.index.max(0) as usize;
    let face_samples = samples.get(fi)?;
    let ref_n = nearest_normal(face_samples, mid)?;
    let ci = brep.pcurve_index(ei, fi, u_ref.orientation);
    if ci >= 0
        && let Some(c2) = brep.m_curves_2d.get(ci as usize)
        && c2.is_valid()
        && let Some(s) = face_surface(brep, fi)
    {
        let (t0, t1) = c2.domain();
        // The trim curve may run either way along the edge: try both ends, keep the nearer point.
        let uv_a = eval_curve_fast(c2, t0 + frac * (t1 - t0));
        let uv_b = eval_curve_fast(c2, t1 - frac * (t1 - t0));
        let (point_a, normal_a) = eval_surface_fast(s, uv_a[0], uv_a[1]);
        let (point_b, normal_b) = eval_surface_fast(s, uv_b[0], uv_b[1]);
        let distance_a = dist_sq(point_a.map(|v| v as f32), mid);
        let distance_b = dist_sq(point_b.map(|v| v as f32), mid);
        let a_is_nearer = distance_a <= distance_b;
        let n = if a_is_nearer { normal_a } else { normal_b };
        if let Some(an) = unit_f32(n.map(|v| v as f32)) {
            let sign = if dot3(an, ref_n) < 0.0 { -1.0 } else { 1.0 };
            return Some(an.map(|v| v * sign));
        }
    }
    Some(ref_n)
}

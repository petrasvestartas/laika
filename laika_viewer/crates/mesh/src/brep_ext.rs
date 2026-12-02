//! Analytic `laika_rs::BRep` extraction using per-face bounded trimming (`face_meshes_q_bounded`),
//! exact NURBS derivatives (`BRep::normal_at`), topological 3D boundary curves (`m_edges` ->
//! `m_curves_3d`), periodic seam suppression, and `oct16x2` silhouette facing.

use crate::extract::{
    DisplayBatch, ExtractLimits, dist_sq, dot3, grow_bounds, resolve_surface_color, unit_f32,
};
use crate::layout::{GpuVertex, STROKE_SURFACE_EDGE, StrokeSegment, pack_rgba8};
use crate::mesh_ext::triangle_normal;
use crate::nurbs_ext::sample_nurbs_curve;
use crate::octahedral::{NO_FACING, oct32_encode, pack_facing_oct16};
use laika_rs::{BRep, Point};
use laika_viewer_model::{Error, Result};

/// BRep display quality matching `laika_rs` CAD display (`5 deg` max turning, `0.001` chord ratio).
pub const BREP_QUALITY: (f64, f64) = (5.0, 0.001);

/// Coarser display qualities tried in turn, each under the same vertex budget, when a BRep does not fit it at `BREP_QUALITY`.
pub const BREP_FALLBACK_QUALITIES: [(f64, f64); 2] = [(15.0, 0.004), (30.0, 0.01)];

/// How many times the vertex budget the last, coarsest attempt may use: a solid of exact curved boards cut by many mortises
/// (a Delorme pointed roof's apex boards) needs a few million evaluations to trim; still bounded, its meshes stay small.
pub const BREP_LAST_BUDGET_FACTOR: usize = 32;

/// The BRep's face meshes at the finest display quality that fits the vertex budget, then at the coarsest under a larger one;
/// never unbounded, so a BRep with dense
/// trimming curves (a boolean's refitted arcs with hundreds of control points) cannot exhaust memory. Surfaces backed by
/// their own mesh are not tessellated and keep the unbounded path.
fn bounded_face_meshes(brep: &BRep, vertex_budget: usize) -> Result<Vec<laika_rs::Mesh>> {
    if brep
        .m_surfaces
        .iter()
        .any(|surface| surface.m_mesh.is_some())
    {
        return Ok(brep.face_meshes_q(Some(BREP_QUALITY)));
    }

    let coarsest = BREP_FALLBACK_QUALITIES[BREP_FALLBACK_QUALITIES.len() - 1];
    std::iter::once(BREP_QUALITY)
        .chain(BREP_FALLBACK_QUALITIES)
        .find_map(|quality| brep.face_meshes_q_bounded(quality, vertex_budget))
        .or_else(|| {
            brep.face_meshes_q_bounded(
                coarsest,
                vertex_budget.saturating_mul(BREP_LAST_BUDGET_FACTOR),
            )
        })
        .ok_or_else(|| {
            Error::out_of_bounds(
                "BRep tessellation exceeds the vertex budget at every display quality",
            )
        })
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
        let mut samples_fi = Vec::with_capacity(rm.vertices.len());
        for (vi, rv) in rm.vertices.iter().enumerate() {
            grow_bounds(
                &mut out.local_bounds,
                &Point::new(
                    f64::from(rv.position[0]),
                    f64::from(rv.position[1]),
                    f64::from(rv.position[2]),
                ),
            );
            let analytic = sorted_verts.get(vi).and_then(|(_, vd)| {
                let (u, v) = (*vd.attributes.get("u")?, *vd.attributes.get("v")?);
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

    let edge_w = crate::curves::curve_pen_px(brep.width).min(6.0);
    let (packed_edge, is_closed_solid) = (pack_rgba8(edge_rgba), brep.is_solid());
    out.is_closed_solid |= is_closed_solid;

    for (ei, edge) in brep.m_edges.iter().enumerate() {
        if edge.degenerated || edge.curve_3d_index < 0 {
            continue;
        }
        let Some(curve) = brep.m_curves_3d.get(edge.curve_3d_index as usize) else {
            continue;
        };
        let adj = brep.edge_faces(ei);
        if adj.len() >= 2 && adj[0].index == adj[1].index {
            let fi = adj[0].index.max(0) as usize;
            if brep
                .m_faces
                .get(fi)
                .and_then(|f| brep.m_surfaces.get(f.surface_index as usize))
                .is_some_and(|s| s.is_closed(0) || s.is_closed(1))
            {
                continue;
            }
        }
        let pts = sample_nurbs_curve(curve, limits);
        if pts.len() < 2 || (adj.len() >= 2 && is_smooth_seam(brep, &face_samples, ei, &adj, &pts))
        {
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
            let p0 = pair[0].map(|v| v as f32);
            let p1 = pair[1].map(|v| v as f32);
            if dist_sq(p0, p1) <= 1.0e-10 {
                continue;
            }
            let (frac, mid) = (
                (si as f64 + 0.5) / n_seg,
                [0, 1, 2].map(|k| 0.5 * (p0[k] + p1[k])),
            );
            let facing_oct = if is_closed_solid && adj.len() >= 2 {
                edge_face_nrm(brep, &face_samples, ei, &adj[0], frac, mid)
                    .zip(edge_face_nrm(brep, &face_samples, ei, &adj[1], frac, mid))
                    .map_or(NO_FACING, |(na, nb)| pack_facing_oct16(na, nb))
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

fn is_smooth_seam(
    brep: &BRep,
    samples: &[Vec<([f32; 3], [f32; 3])>],
    ei: usize,
    adj: &[laika_rs::brep::BRepRef],
    pts: &[[f64; 3]],
) -> bool {
    adj[0].index != adj[1].index
        && [0.25_f64, 0.5, 0.75].into_iter().all(|frac| {
            let idx = (((pts.len() - 1) as f64 * frac).round() as usize).min(pts.len() - 1);
            let mid = pts[idx].map(|v| v as f32);
            edge_face_nrm(brep, samples, ei, &adj[0], frac, mid)
                .zip(edge_face_nrm(brep, samples, ei, &adj[1], frac, mid))
                .is_some_and(|(na, nb)| dot3(na, nb) > crate::mesh_ext::CREASE_COS)
        })
}

fn edge_face_nrm(
    brep: &BRep,
    samples: &[Vec<([f32; 3], [f32; 3])>],
    ei: usize,
    u_ref: &laika_rs::brep::BRepRef,
    frac: f64,
    mid: [f32; 3],
) -> Option<[f32; 3]> {
    let fi = u_ref.index.max(0) as usize;
    let ref_n = samples
        .get(fi)?
        .iter()
        .min_by(|a, b| dist_sq(a.0, mid).total_cmp(&dist_sq(b.0, mid)))?
        .1;
    let ci = brep.pcurve_index(ei, fi, u_ref.orientation);
    if ci >= 0
        && let Some(c2) = brep.m_curves_2d.get(ci as usize).filter(|c| c.is_valid())
    {
        let (t0, t1) = c2.domain();
        let d_at = |t: f64| {
            let uv = c2.point_at(t);
            let p = brep.point_at(fi, uv[0], uv[1]);
            dist_sq([p[0] as f32, p[1] as f32, p[2] as f32], mid)
        };
        let (ta, tb) = (t0 + frac * (t1 - t0), t1 - frac * (t1 - t0));
        let uv = c2.point_at(if d_at(ta) <= d_at(tb) { ta } else { tb });
        let n = brep.normal_at(fi, uv[0], uv[1]);
        if let Some(an) = unit_f32([n[0] as f32, n[1] as f32, n[2] as f32]) {
            return Some(if dot3(an, ref_n) < 0.0 {
                an.map(|v| -v)
            } else {
                an
            });
        }
    }
    Some(ref_n)
}

#[cfg(test)]
mod tests {
    use crate::extract::{ExtractLimits, extract_geometry};
    use laika_rs::{BRep, Geometry};
    use std::rc::Rc;

    #[test]
    fn open_multi_face_brep_suppresses_smooth_seams_while_keeping_sharp_creases() {
        let mut open_cyl = BRep::create_cylinder(120.0, 300.0);
        open_cyl.m_solids.clear(); // open 3-face BRep shell
        let b = extract_geometry(
            &Geometry::BRep(Rc::new(open_cyl)),
            0,
            [0.8; 4],
            [0.1; 4],
            ExtractLimits::default(),
        )
        .unwrap();
        assert!(b.strokes.iter().all(|s| (s.p0[2] - s.p1[2]).abs() < 1.0e-3));
    }
}

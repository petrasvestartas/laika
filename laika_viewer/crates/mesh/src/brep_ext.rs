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

    let packed_edge = pack_rgba8(edge_rgba);
    let edge_w = (brep.width as f32).clamp(1.35, 6.0);
    let is_closed_solid = brep.is_solid();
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
                match (
                    nearest_face_normal(&face_samples, f0, mid),
                    nearest_face_normal(&face_samples, f1, mid),
                ) {
                    (Some(na), Some(nb)) if f0 != f1 && dot3(na, nb) > 0.978 => continue,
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

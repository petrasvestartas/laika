//! Polygonal `laika_rs::Mesh` triangle & crease extraction (`push_mesh`), smooth open-shell
//! detection, and `oct16x2` silhouette facing.

use crate::extract::{
    DisplayBatch, ExtractLimits, grow_bounds_xyz, resolve_surface_color, unit_f32,
};
use crate::layout::{GpuVertex, STROKE_SURFACE_EDGE, StrokeSegment, pack_rgba8};
use crate::mesh_edges::collect_polygon_edges;
use crate::octahedral::{NO_FACING, oct32_encode, pack_facing_oct16};
use laika_rs::{AABB, Mesh};
use laika_viewer_model::{Error, Result};

/// Sharp crease dihedral threshold: `cos(25 deg) = 0.9063078` separates smooth shading from CAD creases.
pub const CREASE_COS: f32 = 0.906_307_8;

pub(crate) fn push_mesh(
    out: &mut DisplayBatch,
    mesh: &Mesh,
    object_row: u32,
    layer_rgba: [f32; 4],
    edge_rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    let mut v_bounds = AABB::empty();
    for p in mesh.vertex.values() {
        if !p.x.is_finite() || !p.y.is_finite() || !p.z.is_finite() {
            return Err(Error::non_finite("Mesh vertex coordinates"));
        }
        grow_bounds_xyz(&mut v_bounds, [p.x, p.y, p.z]);
    }
    let rm = mesh.to_render();
    let tri_count = rm.indices.len() / 3;
    if tri_count > limits.max_triangles {
        return Err(Error::out_of_bounds(format!(
            "mesh ({tri_count} triangles) exceeds cap ({})",
            limits.max_triangles
        )));
    }

    let edge_normals = collect_polygon_edges(mesh, &v_bounds);
    let all_manifold_2 = !edge_normals.is_empty() && edge_normals.values().all(|e| e.count == 2);
    let closed = all_manifold_2 || (edge_normals.is_empty() && mesh.is_closed());
    out.is_closed_solid |= closed;
    let fallback_rgba = resolve_surface_color(mesh.objectcolor(), layer_rgba);
    let use_authored_colors = mesh.color_mode != laika_rs::mesh::ColorMode::OBJECTCOLOR
        || mesh.objectcolor().name != "lightgrey";
    let base_vertex = out.vertices.len() as u32;
    let has_smooth = rm
        .vertices
        .iter()
        .any(|v| v.normal[0].abs() + v.normal[1].abs() + v.normal[2].abs() > 1.0e-5);
    let (shared_smooth, shared_total) = edge_normals.values().fold((0, 0), |(sm, tot), e| {
        let s = usize::from(e.count >= 2);
        (sm + usize::from(s == 1 && !e.sharp), tot + s)
    });
    let smooth_open_shell = !closed
        && mesh.face.len() > 16
        && shared_smooth * 2 > shared_total
        && mesh.color_mode != laika_rs::mesh::ColorMode::FACECOLORS;

    if has_smooth || smooth_open_shell {
        out.vertices.reserve(rm.vertices.len());
        out.indices.reserve(rm.indices.len());
        let mut accum = vec![[0.0_f32; 3]; if has_smooth { 0 } else { rm.vertices.len() }];
        for tri in rm.indices.as_chunks::<3>().0 {
            let (Some(v0), Some(v1), Some(v2)) = (
                rm.vertices.get(tri[0] as usize),
                rm.vertices.get(tri[1] as usize),
                rm.vertices.get(tri[2] as usize),
            ) else {
                return Err(Error::out_of_bounds("mesh triangle index out of bounds"));
            };
            if !has_smooth {
                let w = triangle_area_vec(v0.position, v1.position, v2.position);
                for &vi in &[tri[0] as usize, tri[1] as usize, tri[2] as usize] {
                    accum[vi] = [
                        accum[vi][0] + w[0],
                        accum[vi][1] + w[1],
                        accum[vi][2] + w[2],
                    ];
                }
            }
            out.indices.extend_from_slice(&[
                base_vertex + tri[0],
                base_vertex + tri[1],
                base_vertex + tri[2],
            ]);
        }
        for (vi, v) in rm.vertices.iter().enumerate() {
            let nrm = if has_smooth {
                v.normal
            } else {
                unit_f32(accum[vi]).unwrap_or([0.0, 0.0, 1.0])
            };
            emit_mesh_vert(
                out,
                v.position,
                oct32_encode(nrm),
                use_authored_colors,
                v.color,
                fallback_rgba,
                object_row,
            );
        }
    } else {
        out.vertices.reserve(tri_count * 3);
        out.indices.reserve(tri_count * 3);
        for tri in rm.indices.as_chunks::<3>().0 {
            let (Some(v0), Some(v1), Some(v2)) = (
                rm.vertices.get(tri[0] as usize),
                rm.vertices.get(tri[1] as usize),
                rm.vertices.get(tri[2] as usize),
            ) else {
                return Err(Error::out_of_bounds("mesh triangle index out of bounds"));
            };
            let Some(fnrm) = unit_f32(triangle_area_vec(v0.position, v1.position, v2.position))
            else {
                continue;
            };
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
        }
    }

    let packed_edge = pack_rgba8(edge_rgba);
    let mut edges: Vec<_> = edge_normals.into_iter().collect();
    edges.sort_unstable_by_key(|(k, _)| *k);
    for (edge_idx, (_key, e)) in edges.into_iter().enumerate() {
        if !e.has_valid {
            continue;
        }
        let (is_sharp, facing_oct) = match e.count {
            0 => (false, NO_FACING),
            1 => (true, NO_FACING),
            2 if closed => (e.sharp, pack_facing_oct16(e.n0, e.n1)),
            _ => (e.sharp, NO_FACING),
        };
        if is_sharp && out.strokes.len() < limits.max_segments {
            if out.snap_endpoints.len() < 256 {
                for p in [e.pa, e.pb] {
                    out.snap_endpoints.push(p.map(f64::from));
                }
            }
            out.strokes.push(StrokeSegment {
                p0: e.pa,
                width_px: 1.5,
                p1: e.pb,
                object_row,
                color_rgba: packed_edge,
                head_kind: STROKE_SURFACE_EDGE,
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
    grow_bounds_xyz(&mut out.local_bounds, pos.map(f64::from));
    out.vertices.push(GpuVertex {
        position: pos,
        normal,
        color_rgba: pack_rgba8(if authored { v_col } else { fallback }),
        object_row,
    });
}

fn triangle_area_vec(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let (u, v) = (
        [0, 1, 2].map(|i| b[i] - a[i]),
        [0, 1, 2].map(|i| c[i] - a[i]),
    );
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}

pub(crate) fn triangle_normal(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    unit_f32(triangle_area_vec(a, b, c)).unwrap_or([0.0, 0.0, 1.0])
}

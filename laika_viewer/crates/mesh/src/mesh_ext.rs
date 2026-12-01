//! Polygonal `laika_rs::Mesh` extraction with `25 deg` (`CREASE_COS`) dihedral crease
//! detection and `oct16x2` adjacent-triangle facing.

use crate::extract::{
    DisplayBatch, ExtractLimits, dot3, grow_bounds, resolve_surface_color, unit_f32,
};
use crate::layout::{GpuVertex, STROKE_SURFACE_EDGE, StrokeSegment, pack_rgba8};
use crate::octahedral::{NO_FACING, oct32_encode, pack_facing_oct16};
use laika_rs::{Mesh, Point};
use laika_viewer_model::{Error, Result};
use std::collections::HashMap;

/// Sharp crease dihedral threshold: `cos(25 deg) = 0.9063078` separates smooth shading from CAD creases.
pub const CREASE_COS: f32 = 0.906_307_8;

type EdgeKey = ([i64; 3], [i64; 3]);
type EdgeBucket = ([f32; 3], [f32; 3], Vec<[f32; 3]>);
type EdgeMap = HashMap<EdgeKey, EdgeBucket>;

pub(crate) fn push_mesh(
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

    let closed = mesh.is_closed();
    let flip = closed && mesh.volume() < 0.0;
    out.is_closed_solid |= closed;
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
        for tri in rm.indices.as_chunks::<3>().0 {
            let (Some(v0), Some(v1), Some(v2)) = (
                rm.vertices.get(tri[0] as usize),
                rm.vertices.get(tri[1] as usize),
                rm.vertices.get(tri[2] as usize),
            ) else {
                return Err(Error::out_of_bounds("mesh triangle index out of bounds"));
            };
            let (i1, i2) = if flip {
                (tri[2], tri[1])
            } else {
                (tri[1], tri[2])
            };
            out.indices.extend_from_slice(&[
                base_vertex + tri[0],
                base_vertex + i1,
                base_vertex + i2,
            ]);
            let (v1, v2) = if flip { (v2, v1) } else { (v1, v2) };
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
        for tri in rm.indices.as_chunks::<3>().0 {
            let (Some(v0), Some(v1), Some(v2)) = (
                rm.vertices.get(tri[0] as usize),
                rm.vertices.get(tri[1] as usize),
                rm.vertices.get(tri[2] as usize),
            ) else {
                return Err(Error::out_of_bounds("mesh triangle index out of bounds"));
            };
            let (v1, v2) = if flip { (v2, v1) } else { (v1, v2) };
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

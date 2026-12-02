//! Polygonal `laika_rs::Mesh` extraction with polygon-ring topology (`mesh.face` + holes,
//! zero triangulation diagonals), `25 deg` (`CREASE_COS`) CAD solid creases, smooth shading +
//! boundary-only strokes on open surface shells, and `oct16x2` silhouette facing.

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

    let raw_edges = collect_polygon_edges(mesh, false);
    let closed = mesh.is_closed()
        || (!raw_edges.is_empty() && raw_edges.values().all(|(_, _, ns)| ns.len() == 2));
    let flip = closed && mesh.volume() < 0.0;
    let edge_normals = if flip {
        collect_polygon_edges(mesh, true)
    } else {
        raw_edges
    };
    out.is_closed_solid |= closed;
    let fallback_rgba = resolve_surface_color(mesh.objectcolor(), layer_rgba);
    let use_authored_colors = mesh.color_mode != laika_rs::mesh::ColorMode::OBJECTCOLOR
        || mesh.objectcolor().name != "lightgrey";
    let base_vertex = out.vertices.len() as u32;
    let has_smooth = rm
        .vertices
        .iter()
        .any(|v| v.normal[0].abs() + v.normal[1].abs() + v.normal[2].abs() > 1.0e-5);
    let (shared_smooth, shared_total) =
        edge_normals.values().fold((0, 0), |(sm, tot), (_, _, ns)| {
            let s = usize::from(ns.len() >= 2);
            (
                sm + usize::from(s == 1 && dot3(ns[0], ns[1]) >= CREASE_COS),
                tot + s,
            )
        });
    let smooth_open_shell = !closed
        && mesh.face.len() > 16
        && shared_smooth * 2 > shared_total
        && mesh.color_mode != laika_rs::mesh::ColorMode::FACECOLORS;

    if has_smooth || smooth_open_shell {
        let mut accum = vec![[0.0_f32; 3]; if has_smooth { 0 } else { rm.vertices.len() }];
        for tri in rm.indices.as_chunks::<3>().0 {
            let (Some(v0), Some(v1), Some(v2)) = (
                rm.vertices.get(tri[0] as usize),
                rm.vertices.get(tri[1] as usize),
                rm.vertices.get(tri[2] as usize),
            ) else {
                return Err(Error::out_of_bounds("mesh triangle index out of bounds"));
            };
            let (i1, i2, b, c) = if flip {
                (tri[2], tri[1], v2.position, v1.position)
            } else {
                (tri[1], tri[2], v1.position, v2.position)
            };
            if !has_smooth {
                let w = triangle_area_vec(v0.position, b, c);
                for &vi in &[tri[0] as usize, i1 as usize, i2 as usize] {
                    accum[vi] = [
                        accum[vi][0] + w[0],
                        accum[vi][1] + w[1],
                        accum[vi][2] + w[2],
                    ];
                }
            }
            out.indices.extend_from_slice(&[
                base_vertex + tri[0],
                base_vertex + i1,
                base_vertex + i2,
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
        }
    }

    let packed_edge = pack_rgba8(edge_rgba);
    let mut edges: Vec<_> = edge_normals.into_iter().collect();
    edges.sort_unstable_by_key(|(k, _)| *k);
    for (edge_idx, (_key, (pa, pb, normals))) in edges.into_iter().enumerate() {
        let (is_sharp, facing_oct) = match normals.as_slice() {
            [] => (false, NO_FACING),
            [_boundary] => (true, NO_FACING),
            [n0, n1, ..] if closed => (dot3(*n0, *n1) < CREASE_COS, pack_facing_oct16(*n0, *n1)),
            [n0, n1, ..] => (dot3(*n0, *n1) < CREASE_COS, NO_FACING),
        };
        if is_sharp && out.strokes.len() < limits.max_segments {
            if out.snap_endpoints.len() < 256 {
                for p in [pa, pb] {
                    out.snap_endpoints.push(p.map(f64::from));
                }
            }
            out.strokes.push(StrokeSegment {
                p0: pa,
                width_px: 1.5,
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

fn collect_polygon_edges(mesh: &Mesh, flip: bool) -> EdgeMap {
    let mut map: EdgeMap = HashMap::new();
    let mut fkeys: Vec<usize> = mesh.face.keys().copied().collect();
    fkeys.sort_unstable();
    for fk in fkeys {
        let Some(ring) = mesh.face.get(&fk) else {
            continue;
        };
        let Some(fnrm) = polygon_normal(mesh, ring).map(|n| if flip { n.map(|v| -v) } else { n })
        else {
            continue;
        };
        record_ring_edges(&mut map, mesh, ring, fnrm);
        for hring in mesh.face_holes.get(&fk).map_or(&[][..], Vec::as_slice) {
            record_ring_edges(&mut map, mesh, hring, fnrm);
        }
    }
    map
}

fn polygon_normal(mesh: &Mesh, ring: &[usize]) -> Option<[f32; 3]> {
    if ring.len() < 3 {
        return None;
    }
    let mut n = [0.0_f64; 3];
    for i in 0..ring.len() {
        let (a, b) = (
            mesh.vertex.get(&ring[i])?,
            mesh.vertex.get(&ring[(i + 1) % ring.len()])?,
        );
        n = [
            n[0] + (a.y - b.y) * (a.z + b.z),
            n[1] + (a.z - b.z) * (a.x + b.x),
            n[2] + (a.x - b.x) * (a.y + b.y),
        ];
    }
    unit_f32(n.map(|v| v as f32))
}

fn record_ring_edges(map: &mut EdgeMap, mesh: &Mesh, ring: &[usize], normal: [f32; 3]) {
    if ring.len() < 2 {
        return;
    }
    for i in 0..ring.len() {
        if let (Some(va), Some(vb)) = (
            mesh.vertex.get(&ring[i]),
            mesh.vertex.get(&ring[(i + 1) % ring.len()]),
        ) {
            record_edge(
                map,
                [va.x, va.y, va.z].map(|v| v as f32),
                [vb.x, vb.y, vb.z].map(|v| v as f32),
                normal,
            );
        }
    }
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
    let p = pos.map(f64::from);
    grow_bounds(&mut out.local_bounds, &Point::new(p[0], p[1], p[2]));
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

fn record_edge(map: &mut EdgeMap, a: [f32; 3], b: [f32; 3], normal: [f32; 3]) {
    let [qa, qb] = [a, b].map(|p| p.map(|v| (f64::from(v) * 100.0).round() as i64));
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

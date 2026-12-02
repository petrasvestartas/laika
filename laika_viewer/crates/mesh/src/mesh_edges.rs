//! Zero-`Vec` inline polygon-ring crease welding (`EdgeEntry`, `collect_polygon_edges`)
//! with scale-relative `f64` coordinate quantization (`10^-6 * diag`) and sliver guards.

use crate::extract::{dot3, unit_f32};
use crate::mesh_ext::CREASE_COS;
use laika_rs::{AABB, Mesh};
use std::collections::HashMap;

pub(crate) type EdgeKey = ([i64; 3], [i64; 3]);

#[derive(Clone, Copy)]
pub(crate) struct EdgeEntry {
    pub pa: [f32; 3],
    pub pb: [f32; 3],
    pub n0: [f32; 3],
    pub n1: [f32; 3],
    pub count: u8,
    pub sharp: bool,
    pub has_valid: bool,
}

pub(crate) type EdgeMap = HashMap<EdgeKey, EdgeEntry>;

pub(crate) fn collect_polygon_edges(mesh: &Mesh, bounds: &AABB) -> EdgeMap {
    let diag = if bounds.is_valid() {
        bounds.diagonal().max(1.0e-6)
    } else {
        1.0
    };
    let origin = if bounds.is_valid() {
        [bounds.cx, bounds.cy, bounds.cz]
    } else {
        [0.0; 3]
    };
    let inv_cell = 1.0e6 / diag;
    let mut map: EdgeMap = HashMap::with_capacity(mesh.face.len().saturating_mul(2));
    for (&fk, ring) in &mesh.face {
        let fnrm = polygon_normal(mesh, ring);
        record_ring_edges(&mut map, mesh, ring, fnrm, origin, inv_cell);
        for hring in mesh.face_holes.get(&fk).map_or(&[][..], Vec::as_slice) {
            record_ring_edges(&mut map, mesh, hring, fnrm, origin, inv_cell);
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

fn record_ring_edges(
    map: &mut EdgeMap,
    mesh: &Mesh,
    ring: &[usize],
    normal: Option<[f32; 3]>,
    origin: [f64; 3],
    inv_cell: f64,
) {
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
                [va.x, va.y, va.z],
                [vb.x, vb.y, vb.z],
                normal,
                origin,
                inv_cell,
            );
        }
    }
}

fn record_edge(
    map: &mut EdgeMap,
    a: [f64; 3],
    b: [f64; 3],
    normal: Option<[f32; 3]>,
    origin: [f64; 3],
    inv_cell: f64,
) {
    let qa = [0, 1, 2].map(|k| ((a[k] - origin[k]) * inv_cell).round() as i64);
    let qb = [0, 1, 2].map(|k| ((b[k] - origin[k]) * inv_cell).round() as i64);
    if qa == qb {
        return;
    }
    let (af, bf) = (a.map(|v| v as f32), b.map(|v| v as f32));
    let (key, pa, pb) = if qa <= qb {
        ((qa, qb), af, bf)
    } else {
        ((qb, qa), bf, af)
    };
    let ent = map.entry(key).or_insert(EdgeEntry {
        pa,
        pb,
        n0: [0.0; 3],
        n1: [0.0; 3],
        count: 0,
        sharp: false,
        has_valid: false,
    });
    if let Some(n) = normal {
        ent.has_valid = true;
        match ent.count {
            0 => (ent.n0, ent.count) = (n, 1),
            1 => {
                (ent.n1, ent.count) = (n, 2);
                ent.sharp = dot3(ent.n0, n) < CREASE_COS;
            }
            _ => {
                ent.sharp |= dot3(ent.n0, n) < CREASE_COS || dot3(ent.n1, n) < CREASE_COS;
                ent.count = ent.count.saturating_add(1);
            }
        }
    } else if ent.count == 0 {
        ent.count = 2;
    }
}

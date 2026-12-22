//! Clusterizer and `MeshPool` properties: cluster limits, every triangle exactly once with its
//! winding, Morton idempotence, colour words and degenerate inputs.

use crate::cluster::{CLUSTER_TRIS, CLUSTER_VERTS, cut_clusters, morton_order};
use crate::extract::{ExtractLimits, extract_geometry};
use crate::layout::GpuVertex;
use crate::pool::{CLUSTER_VERTEX_COLORS, MeshPool};
use laika_rs::{BRep, Geometry};
use std::rc::Rc;

/// `side × side` quads of a wavy sheet, vertex colours alternating per column when `striped`.
fn sheet(side: u32, striped: bool) -> (Vec<GpuVertex>, Vec<u32>) {
    let mut v = Vec::new();
    for j in 0..=side {
        for i in 0..=side {
            let (x, y) = (i as f32 * 10.0, j as f32 * 10.0);
            v.push(GpuVertex {
                position: [x, y, (x * 0.05).sin() * 20.0],
                normal: 7,
                color_rgba: if striped && i % 2 == 1 {
                    0xff00_00ff
                } else {
                    0xffff_ffff
                },
                object_row: 0,
            });
        }
    }
    let at = |i: u32, j: u32| j * (side + 1) + i;
    let mut idx = Vec::new();
    for j in 0..side {
        for i in 0..side {
            idx.extend([at(i, j), at(i + 1, j), at(i + 1, j + 1)]);
            idx.extend([at(i, j), at(i + 1, j + 1), at(i, j + 1)]);
        }
    }
    (v, idx)
}

/// Deterministic triangle soup: `n` triangles over `n` random vertices.
fn soup(n: u32) -> (Vec<GpuVertex>, Vec<u32>) {
    let mut s = 0x1234_5678_u32;
    let mut rnd = || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        s
    };
    let mut v = Vec::new();
    for _ in 0..n {
        let position = [0, 1, 2].map(|_| (rnd() % 10_000) as f32 * 0.1);
        v.push(GpuVertex {
            position,
            ..GpuVertex::default_zeroed()
        });
    }
    let idx = (0..3 * n).map(|_| rnd() % n).collect();
    (v, idx)
}

trait Zeroed {
    fn default_zeroed() -> Self;
}

impl Zeroed for GpuVertex {
    fn default_zeroed() -> Self {
        bytemuck::Zeroable::zeroed()
    }
}

fn tris(v: &[GpuVertex], idx: &[u32]) -> Vec<[[f32; 3]; 3]> {
    let (triangles, _) = idx.as_chunks::<3>();
    let mut out = Vec::new();
    for corners in triangles {
        out.push(corners.map(|i| v[i as usize].position));
    }
    out
}

fn check(v: &[GpuVertex], mut idx: Vec<u32>) -> MeshPool {
    let before = tris(v, &idx);
    morton_order(v, &mut idx);
    let mut again = idx.clone();
    morton_order(v, &mut again);
    assert_eq!(again, idx, "a sorted mesh keeps its order");
    let mut sorted_a = before.clone();
    let mut sorted_b = tris(v, &idx);
    let key = |t: &[[f32; 3]; 3]| t.map(|p| p.map(f32::to_bits));
    sorted_a.sort_by_key(key);
    sorted_b.sort_by_key(key);
    assert_eq!(sorted_a, sorted_b, "every triangle once, winding kept");

    let positions: Vec<[f32; 3]> = v.iter().map(|x| x.position).collect();
    let runs = cut_clusters(&positions, &idx).unwrap();
    let mut next = 0;
    for &[a, n] in &runs {
        assert_eq!(a, next);
        assert!(n >= 1 && n as usize <= CLUSTER_TRIS);
        let mut used: Vec<u32> = idx[3 * a as usize..3 * (a + n) as usize].to_vec();
        used.sort_unstable();
        used.dedup();
        assert!(used.len() <= CLUSTER_VERTS);
        next += n;
    }
    assert_eq!(next as usize, idx.len() / 3);

    let mut pool = MeshPool::default();
    let id = pool.insert(v, &idx).unwrap();
    assert_eq!(pool.mesh_tris(id).collect::<Vec<_>>(), tris(v, &idx));
    assert_eq!(pool.tri_totals[id as usize] as usize, idx.len() / 3);
    for c in pool.mesh_clusters(id) {
        assert!(c.tri_count() as usize <= CLUSTER_TRIS);
        assert!(c.vtx_count() as usize <= CLUSTER_VERTS);
        let vs = &pool.vertices[c.vtx_base as usize..(c.vtx_base + c.vtx_count()) as usize];
        for vertex in vs {
            for k in 0..3 {
                assert!(c.lo[k] <= vertex.position[k]);
                assert!(vertex.position[k] <= c.hi[k]);
            }
        }
    }
    pool
}

#[test]
fn clusters_hold_at_most_128_triangles_and_255_vertices_and_keep_every_triangle_once() {
    let (v, idx) = sheet(60, false);
    let pool = check(&v, idx);
    assert!(pool.clusters.len() >= 7200 / CLUSTER_TRIS);
    assert!(
        pool.clusters
            .iter()
            .all(|c| c.counts & CLUSTER_VERTEX_COLORS == 0)
    );
    assert!(
        pool.words.len() == 7200,
        "uniform colours need no colour words"
    );

    let (v, idx) = soup(5000);
    let pool = check(&v, idx);
    assert!(pool.clusters.iter().all(|c| c.vtx_count() <= 255));

    let brep = Geometry::BRep(Rc::new(BRep::create_cylinder(100.0, 300.0)));
    let lim = ExtractLimits::default();
    let b = extract_geometry(&brep, 0, [0.8, 0.7, 0.6, 1.0], [0.1; 4], lim).unwrap();
    let mut sorted = b.indices.clone();
    morton_order(&b.vertices, &mut sorted);
    assert_eq!(
        sorted, b.indices,
        "extraction returns Morton-ordered triangles"
    );
    check(&b.vertices, b.indices.clone());
}

#[test]
fn small_meshes_stay_one_cluster_and_mixed_colours_get_vertex_words() {
    let brep = Geometry::BRep(Rc::new(BRep::create_box(100.0, 200.0, 300.0)));
    let lim = ExtractLimits::default();
    let b = extract_geometry(&brep, 0, [0.8, 0.7, 0.6, 1.0], [0.1; 4], lim).unwrap();
    let pool = check(&b.vertices, b.indices.clone());
    assert_eq!(pool.clusters.len(), 1);
    assert_eq!(pool.clusters[0].tri_count(), 12);

    let (v, idx) = sheet(4, true);
    let pool = check(&v, idx);
    let c = pool.clusters[0];
    assert!(c.counts & CLUSTER_VERTEX_COLORS != 0);
    let cols = &pool.words[c.color as usize..(c.color + c.vtx_count()) as usize];
    assert!(cols.contains(&0xff00_00ff) && cols.contains(&0xffff_ffff));
}

#[test]
fn bad_and_empty_meshes_are_rejected_without_panicking() {
    let (v, mut idx) = sheet(3, false);
    let mut pool = MeshPool::default();
    assert_eq!(pool.insert(&v, &[]), None);
    idx[4] = 9_999;
    let before = idx.clone();
    morton_order(&v, &mut idx);
    assert_eq!(idx, before, "an out-of-range index leaves the order alone");
    assert_eq!(pool.insert(&v, &idx), None);
    assert!(pool.meshes.is_empty() && pool.vertices.is_empty());
    let flat = vec![GpuVertex::default_zeroed(); 3];
    let id = pool.insert(&flat, &[0, 1, 2, 2, 2, 2]).unwrap();
    assert_eq!(pool.mesh_clusters(id)[0].vtx_count(), 3);
}

// GPU scene v2 vertex pulling (`pull.wgsl`), composed after `common.wgsl`. The indexed draw's
// index `item << 8 | v` names vertex `v` of a visible `(row, cluster)` item, so the vertex cache
// reuses a cluster's shared vertices; the pick draw is non-indexed, `3 × visible triangles`
// vertices over triangle entries `item << 7 | triangle`, so it knows each mesh-local triangle.

struct PulledVertex {
    pos: vec3<f32>,
    normal: u32,
};

struct GpuCluster {
    lo: vec3<f32>,
    vtx_base: u32,
    hi: vec3<f32>,
    tri_base: u32,
    counts: u32,
    color: u32,
    mesh_tri: u32,
    pad: u32,
};

// Fields of the indexed `GpuVertex` plus the mesh-local triangle index (pick `sub_id`).
struct Pulled {
    pos: vec3<f32>,
    normal_oct: u32,
    color_rgba: u32,
    object_row: u32,
    tri: u32,
};

const CLUSTER_VERTEX_COLORS: u32 = 65536u;

@group(2) @binding(0) var<storage, read> pool_vertices: array<PulledVertex>;
// Packed triangles, then one colour per vertex of mixed-colour clusters.
@group(2) @binding(1) var<storage, read> pool_words: array<u32>;
@group(2) @binding(2) var<storage, read> pool_clusters: array<GpuCluster>;
// The culling scratch buffer: `(row, cluster)` items from `pull_params.y`, triangle entries of
// the pick draw from `pull_params.x`.
@group(2) @binding(3) var<storage, read> draw_list: array<u32>;
@group(2) @binding(4) var<uniform> pull_params: vec4<u32>;

fn pulled_vertex(item: u32, local: u32, t: u32) -> Pulled {
    let at = pull_params.y + 2u * item;
    let c = pool_clusters[draw_list[at + 1u]];
    let v = pool_vertices[c.vtx_base + local];
    var color = c.color;
    if ((c.counts & CLUSTER_VERTEX_COLORS) != 0u) {
        color = pool_words[c.color + local];
    }
    return Pulled(v.pos, v.normal, color, draw_list[at], c.mesh_tri + t);
}

// Vertex of the indexed draw; `tri` is not known and left at the cluster's first triangle.
fn pulled(index: u32) -> Pulled {
    return pulled_vertex(index >> 8u, index & 255u, 0u);
}

// Vertex of the non-indexed pick draw, with its mesh-local triangle.
fn pulled_tri(vertex_index: u32) -> Pulled {
    let entry = draw_list[pull_params.x + vertex_index / 3u];
    let item = entry >> 7u;
    let t = entry & 127u;
    let c = pool_clusters[draw_list[pull_params.y + 2u * item + 1u]];
    let local = (pool_words[c.tri_base + t] >> (8u * (vertex_index % 3u))) & 255u;
    return pulled_vertex(item, local, t);
}

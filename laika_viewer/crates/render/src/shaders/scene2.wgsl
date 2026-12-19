// GPU scene v2 culling data (`scene2.wgsl`), composed after `common.wgsl`: the row, mesh and
// cluster records, the work and draw-list layouts, block scans and the row and cluster boxes.

struct InstanceCull {
    lo: vec3<f32>,
    mesh: u32,
    hi: vec3<f32>,
    pair_base: u32,
};

struct Mesh {
    lo: vec3<f32>,
    first_cluster: u32,
    hi: vec3<f32>,
    cluster_count: u32,
};

struct Cluster {
    lo: vec3<f32>,
    vtx_base: u32,
    hi: vec3<f32>,
    tri_base: u32,
    counts: u32,
    color: u32,
    mesh_tri: u32,
    pad: u32,
};

struct Scene2Params {
    rows: u32,
    pairs: u32,
    tri_cap: u32,
    flags: u32,
    width: u32,
    height: u32,
    mips: u32,
    // Word offset of the draw list in `work`.
    list: u32,
};

struct Box {
    c: vec3<f32>,
    e: vec3<f32>,
};

@group(1) @binding(0) var<uniform> sp: Scene2Params;
@group(1) @binding(1) var<storage, read> inst_cull: array<InstanceCull>;
@group(1) @binding(2) var<storage, read> meshes: array<Mesh>;
@group(1) @binding(3) var<storage, read> clusters: array<Cluster>;
// Row offsets and block sums, item offsets and block sums, one visibility word per pair, then
// the draw list from `sp.list`: `(row, cluster)` items, then the indices (or pick entries).
@group(1) @binding(4) var<storage, read_write> work: array<u32>;
@group(1) @binding(5) var<storage, read> words: array<u32>;
@group(1) @binding(6) var<storage, read_write> args: array<atomic<u32>, 32>;

const NO_MESH: u32 = 0xffffffffu;
const BLOCK: u32 = 256u;
const MAX_GROUPS: u32 = 65535u;
// `args`: the indexed draw, the item and expansion dispatches, item and triangle totals, the
// chain's mode, the occlusion switch, the phase-1 and learning totals and the pick draw.
const A_DRAW: u32 = 0u;
const A_ITEMS: u32 = 5u;
const A_EXPAND: u32 = 8u;
const A_N: u32 = 11u;
const A_T: u32 = 12u;
const A_MODE: u32 = 13u;
const A_ON: u32 = 14u;
const A_FRUSTUM: u32 = 15u;
const A_SEEN: u32 = 16u;
const A_SEEN_FRUSTUM: u32 = 17u;
const A_PICK_DRAW: u32 = 20u;
const M_ALL: u32 = 0u;
const M_FRUSTUM: u32 = 1u;
const M_P1: u32 = 2u;
const M_P2: u32 = 3u;
const M_LEARN: u32 = 4u;
const M_PICK: u32 = 5u;
const RESET: u32 = 1u;

var<workgroup> partial: array<u32, 256>;
var<workgroup> wg_word: u32;
var<workgroup> wg_count: u32;
var<workgroup> seg_dst: array<u32, 256>;
var<workgroup> seg_tri: array<u32, 256>;

fn flat_id(wid: vec3<u32>, nwg: vec3<u32>) -> u32 {
    return wid.y * nwg.x + wid.x;
}

fn row_blocks() -> u32 {
    return (sp.rows + BLOCK - 1u) / BLOCK;
}

fn items_at() -> u32 {
    return sp.rows + row_blocks();
}

fn hist_at() -> u32 {
    return items_at() + sp.pairs + (sp.pairs + BLOCK - 1u) / BLOCK;
}

// `args[word]` loaded once per workgroup, uniform for barriers.
fn uniform_arg(t: u32, word: u32) -> u32 {
    if (t == 0u) {
        wg_word = atomicLoad(&args[word]);
    }
    return workgroupUniformLoad(&wg_word);
}

// Inclusive Hillis-Steele scan of `partial`; every invocation of the workgroup must call it.
fn scan_partial(t: u32) {
    workgroupBarrier();
    for (var s = 1u; s < BLOCK; s *= 2u) {
        var v = 0u;
        if (t >= s) {
            v = partial[t - s];
        }
        workgroupBarrier();
        partial[t] += v;
        workgroupBarrier();
    }
}

// Offsets of the values `v` of block `b` at `work[base + i]`, the block total at
// `work[base + n + b]`; every invocation calls it.
fn keep_block(base: u32, n: u32, b: u32, t: u32, i: u32, v: u32) {
    workgroupBarrier();
    partial[t] = v;
    scan_partial(t);
    if (i < n) {
        work[base + i] = partial[t] - v;
    }
    if (t == BLOCK - 1u && b < (n + BLOCK - 1u) / BLOCK) {
        work[base + n + b] = partial[t];
    }
}

// Turn `nb` block sums at `work[sums..]` into block offsets; returns the total to everyone.
fn scan_blocks(sums: u32, nb: u32, t: u32) -> u32 {
    let per = (nb + BLOCK - 1u) / BLOCK;
    let a = min(t * per, nb);
    let e = min(a + per, nb);
    var sum = 0u;
    for (var i = a; i < e; i++) {
        sum += work[sums + i];
    }
    partial[t] = sum;
    scan_partial(t);
    var run = partial[t] - sum;
    for (var i = a; i < e; i++) {
        let s = work[sums + i];
        work[sums + i] = run;
        run += s;
    }
    return partial[BLOCK - 1u];
}

fn store_dispatch(at: u32, groups: u32) {
    atomicStore(&args[at], min(groups, MAX_GROUPS));
    atomicStore(&args[at + 1u], (groups + MAX_GROUPS - 1u) / MAX_GROUPS);
    atomicStore(&args[at + 2u], 1u);
}

fn row_off(r: u32) -> u32 {
    return work[r] + work[sp.rows + r / BLOCK];
}

fn item_off(j: u32) -> u32 {
    return work[items_at() + j] + work[items_at() + sp.pairs + j / BLOCK];
}

// The last row whose first item is at or before `j`: the row that owns item `j`.
fn find_row(j: u32) -> u32 {
    var lo = 0u;
    var hi = sp.rows;
    while (hi - lo > 1u) {
        let mid = (lo + hi) / 2u;
        if (row_off(mid) <= j) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    return lo;
}

fn mat_row(m: mat4x4<f32>, i: u32) -> vec4<f32> {
    return vec4<f32>(m[0][i], m[1][i], m[2][i], m[3][i]);
}

// Row boxes are precomputed relative to the row's translation; cluster boxes go through Arvo.
fn row_box(r: u32, ic: InstanceCull) -> Box {
    return Box(0.5 * (ic.lo + ic.hi) + translations[r].xyz, 0.5 * (ic.hi - ic.lo));
}

fn cluster_box(r: u32, c: Cluster) -> Box {
    let m = instances[r].model;
    let el = 0.5 * (c.hi - c.lo);
    let center = (m * vec4<f32>(0.5 * (c.lo + c.hi), 1.0)).xyz + translations[r].xyz;
    let ext = abs(m[0].xyz) * el.x + abs(m[1].xyz) * el.y + abs(m[2].xyz) * el.z;
    return Box(center, ext);
}

// The six clip-space half-spaces `-w <= x, y <= w`, `0 <= z <= w`, with `cull.wgsl`'s slack.
fn in_frustum(bx: Box) -> bool {
    let vp = frame.view_proj;
    let r0 = mat_row(vp, 0u);
    let r1 = mat_row(vp, 1u);
    let r2 = mat_row(vp, 2u);
    let r3 = mat_row(vp, 3u);
    let planes = array<vec4<f32>, 6>(r3 + r0, r3 - r0, r3 + r1, r3 - r1, r2, r3 - r2);
    for (var i = 0u; i < 6u; i++) {
        let p = planes[i];
        let d = dot(p.xyz, bx.c) + p.w;
        let r = dot(abs(p.xyz), bx.e);
        if (d + r + 1e-4 * (abs(d) + r) < 0.0) {
            return false;
        }
    }
    return true;
}

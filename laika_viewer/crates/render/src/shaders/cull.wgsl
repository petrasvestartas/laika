// GPU frustum culling (`cull.wgsl`), composed after `common.wgsl`: per-chunk visibility with a
// scan inside each 256-chunk block, a scan of the block sums, and order-preserving compaction.

struct CullChunk {
    lo: vec3<f32>,
    row: u32,
    hi: vec3<f32>,
    first: u32,
    count: u32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
};

struct CullParams {
    chunks: u32,
    opaque_chunks: u32,
    indices: u32,
    opaque_indices: u32,
    // Depth target size, pyramid mips and `RESET` for the occlusion entry points.
    width: u32,
    height: u32,
    mips: u32,
    flags: u32,
};

@group(1) @binding(0) var<uniform> params: CullParams;
@group(1) @binding(1) var<storage, read> chunks: array<CullChunk>;
@group(1) @binding(2) var<storage, read> src_indices: array<u32>;
// `[0, n)` offsets inside each block, `[n, n + blocks)` block sums (then block offsets),
// `[n + blocks, 2n + blocks)` visible chunk ids in any order, `[2n + blocks, 3n + blocks)` the
// chunks visible last frame (`occlusion.wgsl`).
@group(1) @binding(3) var<storage, read_write> offsets: array<u32>;
@group(1) @binding(4) var<storage, read_write> out_indices: array<u32>;
// Words `0..10`: opaque and translucent draws of the compacted buffer; `10..20`: the same ranges
// of the full buffer (exactly one pair is non-zero); `20..23`: compaction dispatch; `23`: visible;
// `24..128`: occlusion draws and dispatches (`occlusion.wgsl`).
@group(1) @binding(5) var<storage, read_write> args: array<atomic<u32>, 128>;

const BLOCK: u32 = 256u;
const MAX_GROUPS: u32 = 65535u;
var<workgroup> partial: array<u32, 256>;
var<workgroup> wg_visible: atomic<u32>;
var<workgroup> wg_base: u32;
const PER_GROUP: u32 = 8u;
var<workgroup> seg_dst: array<u32, 8>;
var<workgroup> seg_src: array<u32, 8>;
var<workgroup> seg_end: array<u32, 8>;

fn mat_row(m: mat4x4<f32>, i: u32) -> vec4<f32> {
    return vec4<f32>(m[0][i], m[1][i], m[2][i], m[3][i]);
}

// Arvo world box of a chunk, then the six clip-space half-spaces `-w <= x, y <= w`, `0 <= z <= w`.
fn chunk_visible(c: CullChunk) -> bool {
    // Only the fields the test needs: it is bound by memory traffic per chunk.
    if ((instances[c.row].flags & FLAG_CULLED_SOLID) != 0u) {
        return false;
    }
    let m = instances[c.row].model;
    let el = 0.5 * (c.hi - c.lo);
    let center = (m * vec4<f32>(0.5 * (c.lo + c.hi), 1.0)).xyz + translations[c.row].xyz;
    let ext = abs(m[0].xyz) * el.x + abs(m[1].xyz) * el.y + abs(m[2].xyz) * el.z;
    let vp = frame.view_proj;
    let r0 = mat_row(vp, 0u);
    let r1 = mat_row(vp, 1u);
    let r2 = mat_row(vp, 2u);
    let r3 = mat_row(vp, 3u);
    let planes = array<vec4<f32>, 6>(r3 + r0, r3 - r0, r3 + r1, r3 - r1, r2, r3 - r2);
    for (var i = 0u; i < 6u; i++) {
        let p = planes[i];
        let d = dot(p.xyz, center) + p.w;
        let r = dot(abs(p.xyz), ext);
        if (d + r + 1e-4 * (abs(d) + r) < 0.0) {
            return false;
        }
    }
    return true;
}

fn flat_id(wid: vec3<u32>, nwg: vec3<u32>) -> u32 {
    return wid.y * nwg.x + wid.x;
}

fn blocks() -> u32 {
    return (params.chunks + BLOCK - 1u) / BLOCK;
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

// Scan the kept index counts `v` of block `b` and list the kept chunks; every invocation calls it.
fn keep_block(b: u32, t: u32, i: u32, v: u32) {
    let n = params.chunks;
    var slot = 0u;
    if (v > 0u) {
        slot = atomicAdd(&wg_visible, 1u);
    }
    // One global atomic per workgroup instead of one per visible chunk.
    workgroupBarrier();
    if (t == 0u) {
        wg_base = atomicAdd(&args[23], atomicLoad(&wg_visible));
    }
    partial[t] = v;
    scan_partial(t);
    if (v > 0u) {
        offsets[n + blocks() + wg_base + slot] = i;
    }
    if (i < n) {
        offsets[i] = partial[t] - v;
    }
    if (t == BLOCK - 1u && b < blocks()) {
        offsets[n + b] = partial[t];
    }
}

@compute @workgroup_size(256)
fn cs_cull(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
    @builtin(local_invocation_index) t: u32,
) {
    let b = flat_id(wid, nwg);
    let i = b * BLOCK + t;
    var v = 0u;
    if (i < params.chunks) {
        let c = chunks[i];
        if (chunk_visible(c)) {
            v = c.count;
        }
    }
    keep_block(b, t, i, v);
}

fn store_pair(at: u32, opaque: u32, total: u32, on: bool) {
    let k = select(0u, 1u, on);
    var w = array<u32, 10>(opaque * k, k, 0u, 0u, 0u, (total - opaque) * k, k, opaque * k, 0u, 0u);
    for (var j = 0u; j < 10u; j++) {
        atomicStore(&args[at + j], w[j]);
    }
}

// Turn the block sums into block offsets; returns the kept index total to every invocation.
fn scan_blocks(t: u32) -> u32 {
    let n = params.chunks;
    let nb = blocks();
    let per = (nb + BLOCK - 1u) / BLOCK;
    let a = min(t * per, nb);
    let e = min(a + per, nb);
    var sum = 0u;
    for (var i = a; i < e; i++) {
        sum += offsets[n + i];
    }
    partial[t] = sum;
    scan_partial(t);
    var run = partial[t] - sum;
    for (var i = a; i < e; i++) {
        let s = offsets[n + i];
        offsets[n + i] = run;
        run += s;
    }
    storageBarrier();
    return partial[BLOCK - 1u];
}

fn store_dispatch(at: u32, groups: u32) {
    atomicStore(&args[at], min(groups, MAX_GROUPS));
    atomicStore(&args[at + 1u], (groups + MAX_GROUPS - 1u) / MAX_GROUPS);
    atomicStore(&args[at + 2u], 1u);
}

@compute @workgroup_size(256)
fn cs_scan(@builtin(local_invocation_index) t: u32) {
    let total = scan_blocks(t);
    if (t == 0u) {
        let n = params.chunks;
        let oc = params.opaque_chunks;
        var opaque = total;
        if (oc < n) {
            opaque = offsets[oc] + offsets[n + oc / BLOCK];
        }
        // Compacting costs about 42 drawn indices per visible chunk plus a third of a drawn index per
        // copied index (fit to the 40% and 74% break-evens of 36- and 3072-index chunks on an
        // RTX 4080 Laptop); when that exceeds the culled indices, draw the full buffer instead.
        let vis = atomicLoad(&args[23]);
        let full = total * 4u + vis * 128u >= params.indices * 3u;
        store_pair(0u, opaque, total, !full);
        store_pair(10u, params.opaque_indices, params.indices, full);
        store_dispatch(20u, select((vis + PER_GROUP - 1u) / PER_GROUP, 0u, full));
    }
}

// `PER_GROUP` visible chunks per workgroup, their indices spread over all invocations, so small
// and large chunks both keep every lane busy.
@compute @workgroup_size(256)
fn cs_compact(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
    @builtin(local_invocation_index) t: u32,
) {
    let n = params.chunks;
    if (t < PER_GROUP) {
        let k = flat_id(wid, nwg) * PER_GROUP + t;
        var count = 0u;
        if (k < atomicLoad(&args[23])) {
            let ci = offsets[n + blocks() + k];
            let c = chunks[ci];
            count = c.count;
            seg_dst[t] = offsets[ci] + offsets[n + ci / BLOCK];
            seg_src[t] = c.first;
        }
        seg_end[t] = count;
    }
    workgroupBarrier();
    if (t == 0u) {
        for (var e = 1u; e < PER_GROUP; e++) {
            seg_end[e] += seg_end[e - 1u];
        }
    }
    workgroupBarrier();
    var e = 0u;
    var base = 0u;
    for (var j = t; j < seg_end[PER_GROUP - 1u]; j += BLOCK) {
        while (j >= seg_end[e]) {
            base = seg_end[e];
            e++;
        }
        out_indices[seg_dst[e] + j - base] = src_indices[seg_src[e] + j - base];
    }
}

// Two-phase Hi-Z occlusion culling (`occlusion.wgsl`), composed after `common.wgsl` and `cull.wgsl`.
// Phase 1 keeps the opaque chunks visible last frame for a depth-only pass; phase 2 tests every
// frustum survivor against the farthest-depth pyramid of that pass before the single color pass.

// Farthest (smallest Reverse-Z) depth per texel; mip `l` covers `2^(l+1)`-pixel squares.
@group(2) @binding(0) var hzb: texture_2d<f32>;

const RESET: u32 = 1u;
// `args` words after the frustum ones: the phase-1 depth draw, the persistent occlusion switch, the
// frustum index total, the phase-1 dispatches (mirrored into the dispatch buffer before use), and
// the index totals a learning frame sees.
const P1_DRAW: u32 = 24u;
const ON: u32 = 29u;
const FRUSTUM: u32 = 30u;
const P1_CULL: u32 = 31u;
const P1_SCAN: u32 = 34u;
const SEEN: u32 = 37u;
const SEEN_FRUSTUM: u32 = 38u;
var<workgroup> wg_on: u32;

// Sum of `v` over the workgroup, without contended atomics; every invocation must call it.
fn block_sum(t: u32, v: u32) -> u32 {
    workgroupBarrier();
    partial[t] = v;
    scan_partial(t);
    return partial[BLOCK - 1u];
}

fn seen_at(i: u32) -> u32 {
    return 2u * params.chunks + blocks() + i;
}

// Conservative: false only when the box's nearest depth lies behind the farthest depth of every
// pyramid texel under its screen rectangle; boxes touching the near plane are always visible.
fn hzb_visible(c: CullChunk) -> bool {
    let m = instances[c.row].model;
    let el = 0.5 * (c.hi - c.lo);
    let center = (m * vec4<f32>(0.5 * (c.lo + c.hi), 1.0)).xyz + translations[c.row].xyz;
    var ext = abs(m[0].xyz) * el.x + abs(m[1].xyz) * el.y + abs(m[2].xyz) * el.z;
    // Covers the rounding difference between this box and the vertex shader's positions.
    ext += 1e-5 * (abs(center) + ext);
    // Starting inside the screen keeps the rectangle non-empty after clamping.
    var lo = vec2<f32>(1.0);
    var hi = vec2<f32>(-1.0);
    var near = 0.0;
    for (var k = 0u; k < 8u; k++) {
        let s = vec3<f32>(vec3<u32>(k, k >> 1u, k >> 2u) & vec3<u32>(1u)) * 2.0 - 1.0;
        let p = frame.view_proj * vec4<f32>(center + s * ext, 1.0);
        if (p.w <= 0.0 || p.z >= p.w) {
            return true;
        }
        let ndc = p.xyz / p.w;
        lo = min(lo, ndc.xy);
        hi = max(hi, ndc.xy);
        near = max(near, ndc.z);
    }
    // Pixel rectangle grown by one pixel; NDC `y` points up, texel rows down.
    let size = vec2<f32>(f32(params.width), f32(params.height));
    let fa = (vec2<f32>(lo.x, -hi.y) * 0.5 + 0.5) * size - 1.0;
    let fb = (vec2<f32>(hi.x, -lo.y) * 0.5 + 0.5) * size + 1.0;
    let top = size - 1.0;
    let a = vec2<u32>(clamp(floor(fa), vec2<f32>(0.0), top));
    let b = vec2<u32>(clamp(floor(fb), vec2<f32>(0.0), top));
    // The finest pixel level where the rectangle spans at most 2×2 texels.
    var l = 1u;
    while (l < params.mips && any((b >> vec2<u32>(l)) - (a >> vec2<u32>(l)) > vec2<u32>(1u))) {
        l++;
    }
    let ta = vec2<i32>(a >> vec2<u32>(l));
    let tb = vec2<i32>(b >> vec2<u32>(l));
    let mip = i32(l) - 1;
    let far = min(
        min(textureLoad(hzb, ta, mip).x, textureLoad(hzb, vec2<i32>(tb.x, ta.y), mip).x),
        min(textureLoad(hzb, vec2<i32>(ta.x, tb.y), mip).x, textureLoad(hzb, tb, mip).x),
    );
    return near * 1.0001 >= far;
}

// Phase 1 runs only while the last decision says occlusion pays and history survived.
@compute @workgroup_size(1)
fn cs_gate() {
    let on = (params.flags & RESET) == 0u && atomicLoad(&args[ON]) != 0u;
    for (var j = 20u; j < 29u; j++) {
        atomicStore(&args[j], 0u);
    }
    atomicStore(&args[FRUSTUM], 0u);
    store_dispatch(P1_CULL, select(0u, blocks(), on));
    store_dispatch(P1_SCAN, select(0u, 1u, on));
    atomicStore(&args[ON], select(0u, 1u, on));
}

// Occlusion pays while the phase-1 depth draw and its compaction cost less than the indices it
// culls: `2 p + f / 16 < f` for `p` phase-1 and `f` frustum indices.
fn pays(p: u32, f: u32) -> bool {
    return p > 0u && 2u * p + f / 16u < f;
}

// Phase 1: opaque frustum survivors seen last frame, plus the frustum index total.
@compute @workgroup_size(256)
fn cs_cull_p1(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
    @builtin(local_invocation_index) t: u32,
) {
    let b = flat_id(wid, nwg);
    let i = b * BLOCK + t;
    var v = 0u;
    var f = 0u;
    if (i < params.chunks) {
        let c = chunks[i];
        if (chunk_visible(c)) {
            f = c.count;
            if (i < params.opaque_chunks && offsets[seen_at(i)] != 0u) {
                v = c.count;
            }
        }
    }
    let total = block_sum(t, f);
    keep_block(b, t, i, v);
    if (t == 0u) {
        atomicAdd(&args[FRUSTUM], total);
    }
}

@compute @workgroup_size(256)
fn cs_scan_p1(@builtin(local_invocation_index) t: u32) {
    let p = scan_blocks(t);
    if (t == 0u) {
        let on = pays(p, atomicLoad(&args[FRUSTUM]));
        let k = select(0u, 1u, on);
        // `DrawIndexedIndirect` of the compacted phase-1 indices.
        var w = array<u32, 5>(p * k, k, 0u, 0u, 0u);
        for (var j = 0u; j < 5u; j++) {
            atomicStore(&args[P1_DRAW + j], w[j]);
        }
        store_dispatch(20u, k * ((atomicLoad(&args[23]) + PER_GROUP - 1u) / PER_GROUP));
        atomicStore(&args[ON], k);
    }
}

// Phase 2: frustum survivors that pass the pyramid test; they also become next frame's phase 1.
@compute @workgroup_size(256)
fn cs_cull_p2(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
    @builtin(local_invocation_index) t: u32,
) {
    let b = flat_id(wid, nwg);
    let i = b * BLOCK + t;
    if (t == 0u) {
        wg_on = atomicLoad(&args[ON]);
    }
    let on = workgroupUniformLoad(&wg_on) != 0u;
    var v = 0u;
    if (i < params.chunks) {
        let c = chunks[i];
        var keep = chunk_visible(c);
        if (on) {
            keep = keep && hzb_visible(c);
            if (i < params.opaque_chunks) {
                offsets[seen_at(i)] = select(0u, 1u, keep);
            }
        }
        v = select(0u, c.count, keep);
    }
    keep_block(b, t, i, v);
}

// Learning frames record next frame's phase 1 from the pyramid of their own final depth.
@compute @workgroup_size(256)
fn cs_learn(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
    @builtin(local_invocation_index) t: u32,
) {
    let i = flat_id(wid, nwg) * BLOCK + t;
    var f = 0u;
    var seen = 0u;
    if (i < params.opaque_chunks) {
        let c = chunks[i];
        if (chunk_visible(c)) {
            f = c.count;
            seen = select(0u, c.count, hzb_visible(c));
        }
        offsets[seen_at(i)] = select(0u, 1u, seen > 0u);
    }
    let fs = block_sum(t, f);
    let ss = block_sum(t, seen);
    if (t == 0u) {
        atomicAdd(&args[SEEN], ss);
        atomicAdd(&args[SEEN_FRUSTUM], fs);
    }
}

@compute @workgroup_size(1)
fn cs_decide() {
    let on = pays(atomicLoad(&args[SEEN]), atomicLoad(&args[SEEN_FRUSTUM]));
    atomicStore(&args[ON], select(0u, 1u, on));
}

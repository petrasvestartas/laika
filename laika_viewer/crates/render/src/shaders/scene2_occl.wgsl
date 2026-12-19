// GPU scene v2 two-phase Hi-Z occlusion (`scene2_occl.wgsl`), composed after `scene2_cull.wgsl`.
// Phase 1 keeps the frustum pairs visible last frame; phase 2 tests rows, then the clusters of
// multi-cluster meshes, against the farthest-depth pyramid and records which pairs it keeps.

// Farthest (smallest Reverse-Z) depth per texel; mip `l` covers `2^(l+1)`-pixel squares.
@group(2) @binding(0) var hzb: texture_2d<f32>;

var<workgroup> wg_on: u32;

// `occlusion.wgsl`'s test on a box: false only when its nearest depth lies behind the farthest
// pyramid depth under its grown screen rectangle; boxes touching the near plane are visible.
fn hzb_box(bx: Box) -> bool {
    let ext = bx.e + 1e-5 * (abs(bx.c) + bx.e);
    var lo = vec2<f32>(1.0);
    var hi = vec2<f32>(-1.0);
    var near = 0.0;
    for (var k = 0u; k < 8u; k++) {
        let s = vec3<f32>(vec3<u32>(k, k >> 1u, k >> 2u) & vec3<u32>(1u)) * 2.0 - 1.0;
        let p = frame.view_proj * vec4<f32>(bx.c + s * ext, 1.0);
        if (p.w <= 0.0 || p.z >= p.w) {
            return true;
        }
        let ndc = p.xyz / p.w;
        lo = min(lo, ndc.xy);
        hi = max(hi, ndc.xy);
        near = max(near, ndc.z);
    }
    let size = vec2<f32>(f32(sp.width), f32(sp.height));
    let fa = (vec2<f32>(lo.x, -hi.y) * 0.5 + 0.5) * size - 1.0;
    let fb = (vec2<f32>(hi.x, -lo.y) * 0.5 + 0.5) * size + 1.0;
    let top = size - 1.0;
    let a = vec2<u32>(clamp(floor(fa), vec2<f32>(0.0), top));
    let b = vec2<u32>(clamp(floor(fb), vec2<f32>(0.0), top));
    var l = 1u;
    while (l < sp.mips && any((b >> vec2<u32>(l)) - (a >> vec2<u32>(l)) > vec2<u32>(1u))) {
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

fn occlusion_on(t: u32) -> bool {
    if (t == 0u) {
        wg_on = atomicLoad(&args[A_ON]);
    }
    return workgroupUniformLoad(&wg_on) != 0u;
}

// Sum of `v` over the workgroup; every invocation must call it.
fn block_sum(t: u32, v: u32) -> u32 {
    workgroupBarrier();
    partial[t] = v;
    scan_partial(t);
    return partial[BLOCK - 1u];
}

// Rows of `P1` and `LEARN`: the frustum; `P2` with occlusion on also the pyramid, forgetting the
// pairs of a hidden row.
@compute @workgroup_size(256)
fn cs_rows_occl(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
    @builtin(local_invocation_index) t: u32,
) {
    let mode = uniform_arg(t, A_MODE);
    let on = occlusion_on(t) && mode == M_P2;
    let b = flat_id(wid, nwg);
    let r = b * BLOCK + t;
    var v = 0u;
    if (r < sp.rows) {
        let ic = inst_cull[r];
        if (ic.mesh != NO_MESH) {
            let bx = row_box(r, ic);
            var keep = in_frustum(bx);
            let count = meshes[ic.mesh].cluster_count;
            if (keep && on && !hzb_box(bx)) {
                keep = false;
                for (var k = 0u; k < count; k++) {
                    work[hist_at() + ic.pair_base + k] = 0u;
                }
            }
            v = select(0u, count, keep);
        }
    }
    keep_block(0u, sp.rows, b, t, r, v);
}

// Items of `P1` (seen last frame), `P2` (cluster pyramid test, recorded for next frame) and
// `LEARN` (every frustum pair against this frame's final depth; nothing is drawn).
@compute @workgroup_size(256)
fn cs_items_occl(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
    @builtin(local_invocation_index) t: u32,
) {
    let mode = uniform_arg(t, A_MODE);
    let on = occlusion_on(t);
    let gate = on && (sp.flags & RESET) == 0u;
    let b = flat_id(wid, nwg);
    let j = b * BLOCK + t;
    var v = 0u;
    var f = 0u;
    var seen = 0u;
    if (j < atomicLoad(&args[A_N])) {
        let r = find_row(j);
        let ic = inst_cull[r];
        let m = meshes[ic.mesh];
        let k = j - row_off(r);
        let ci = m.first_cluster + k;
        let c = clusters[ci];
        work[sp.list + 2u * j] = r;
        work[sp.list + 2u * j + 1u] = ci;
        let multi = m.cluster_count > 1u;
        var bx = row_box(r, ic);
        if (multi) {
            bx = cluster_box(r, c);
        }
        let tris = c.counts & 255u;
        let at = hist_at() + ic.pair_base + k;
        let vis = !multi || in_frustum(bx);
        f = select(0u, tris, vis);
        if (mode == M_P1) {
            v = select(0u, f, gate && work[at] != 0u);
        } else if (mode == M_P2) {
            var keep = vis;
            if (on) {
                keep = keep && (!multi || hzb_box(bx));
                work[at] = select(0u, 1u, keep);
            }
            v = select(0u, tris, keep);
        } else {
            seen = select(0u, tris, vis && hzb_box(bx));
            work[at] = select(0u, 1u, seen > 0u);
        }
    }
    if (mode == M_LEARN) {
        let fs = block_sum(t, f);
        let ss = block_sum(t, seen);
        if (t == 0u) {
            atomicAdd(&args[A_SEEN], ss);
            atomicAdd(&args[A_SEEN_FRUSTUM], fs);
        }
        return;
    }
    if (mode == M_P1) {
        let fs = block_sum(t, f);
        if (t == 0u) {
            atomicAdd(&args[A_FRUSTUM], fs);
        }
    }
    keep_block(items_at(), sp.pairs, b, t, j, v);
}

@compute @workgroup_size(1)
fn cs_decide() {
    let on = pays(atomicLoad(&args[A_SEEN]), atomicLoad(&args[A_SEEN_FRUSTUM]));
    atomicStore(&args[A_ON], select(0u, 1u, on));
}

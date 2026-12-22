// Overlay culling (`overlay_cull.wgsl`), composed after `common.wgsl` and `cull.wgsl`, whose block
// scan and visible-chunk list it reuses. A chunk is up to 64 strokes, markers or curve segments of
// one row; it survives when its pixel-padded box meets the frustum and, where depth hides
// overlays, the ink pyramid. Each slot (a kind's 128 MiB page) then receives its kept ids in draw
// order, or draws in full when culling would remove too little. The scan leaves the kept-chunk
// count in `args[22]` for the compaction and zeroes the counter `args[23]` for the next call.

// `params` here: `opaque_chunks` counts slots and `flags` holds the `ON_*` bits.
const ON_STROKES: u32 = 1u;
const ON_MARKERS: u32 = 2u;
const ON_CURVES: u32 = 4u;
const HZB_INK: u32 = 8u;
const HZB_MARKERS: u32 = 16u;
// `pad2` of a chunk: its kind in the low two bits, then what it holds.
const KIND_MARKER: u32 = 1u;
const KIND_CURVE: u32 = 2u;
const HAS_ARROW: u32 = 4u;
const HAS_CLOUD: u32 = 8u;
const ALWAYS: u32 = 16u;
// Draw words per slot from `args[24]`: the culled draw, then the full draw.
const SLOT_ARGS: u32 = 24u;
const FILTER: f32 = 0.70711;

struct OverlaySlot {
    first_chunk: u32,
    end_chunk: u32,
    items: u32,
    region: u32,
    verts: u32,
    kind: u32,
    pad0: u32,
    pad1: u32,
};

@group(1) @binding(6) var<storage, read> slots: array<OverlaySlot>;
@group(1) @binding(7) var<storage, read_write> visible: array<u32>;
// Mip `l` keeps, per `2^(l+1)`-pixel square, the lowest depth a ribbon's tangent-plane straddle
// can reach there (`cs_from_ink` in `hzb.wgsl`), never above the depth itself.
@group(2) @binding(0) var ink_hzb: texture_2d<f32>;

// Screen pixels a chunk's items reach beyond its projected box: ribbon half-width, filter and the
// two-pixel straddle neighbourhood, or the arrowhead; marker discs; cloud splats (`<= 8 px`).
fn reach_px(c: CullChunk) -> f32 {
    let dpr = clamp(abs(frame.view_flags.z), 1.0, 4.0);
    let size = bitcast<f32>(c.pad1);
    if ((c.pad2 & 3u) == KIND_MARKER) {
        let disc = clamp(size * max(frame.view_flags.w, 0.25), 2.5, 32.0) * dpr + 2.0;
        return select(disc, max(disc, 10.0), (c.pad2 & HAS_CLOUD) != 0u);
    }
    let pen = max(size * max(instances[c.row].line_width_px, 0.5), 0.5) * dpr;
    let ribbon = max(0.5 * pen, 0.5) + FILTER + 2.0;
    return select(ribbon, max(ribbon, max(16.0 * pen, 24.0 * dpr) + 4.0 * dpr + 2.0), (c.pad2 & HAS_ARROW) != 0u);
}

// Gribb-Hartmann planes with the four sides widened by `pad` pixels, the near plane `z <= w` and
// `z >= 0`; out when the whole box lies behind one of them.
fn padded_frustum(center: vec3<f32>, ext: vec3<f32>, pad: f32) -> bool {
    let vp = max(frame.viewport_px.xy, vec2<f32>(1.0));
    let g = vec2<f32>(1.0) + 2.0 * pad / vp;
    let m = frame.view_proj;
    let r0 = mat_row(m, 0u);
    let r1 = mat_row(m, 1u);
    let r2 = mat_row(m, 2u);
    let r3 = mat_row(m, 3u);
    let planes = array<vec4<f32>, 6>(r3 * g.x + r0, r3 * g.x - r0, r3 * g.y + r1, r3 * g.y - r1, r2, r3 - r2);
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

// False only when the box's nearest depth, raised by the ribbon and marker depth biases, lies
// below the ink floor everywhere under its padded screen rectangle.
fn ink_visible(center: vec3<f32>, ext: vec3<f32>, pad: f32) -> bool {
    var lo = vec2<f32>(1.0);
    var hi = vec2<f32>(-1.0);
    var near = 0.0;
    for (var k = 0u; k < 8u; k++) {
        let s = vec3<f32>(vec3<u32>(k, k >> 1u, k >> 2u) & vec3<u32>(1u)) * 2.0 - 1.0;
        let p = frame.view_proj * vec4<f32>(center + s * ext, 1.0);
        if (p.w <= 1e-5 || p.z >= p.w) {
            return true;
        }
        let ndc = p.xyz / p.w;
        lo = min(lo, ndc.xy);
        hi = max(hi, ndc.xy);
        near = max(near, ndc.z);
    }
    let vp = max(frame.viewport_px.xy, vec2<f32>(1.0));
    let fa = (vec2<f32>(lo.x, -hi.y) * 0.5 + 0.5) * vp - pad;
    let fb = (vec2<f32>(hi.x, -lo.y) * 0.5 + 0.5) * vp + pad;
    let top = vec2<f32>(f32(params.width), f32(params.height)) - 1.0;
    let a = vec2<u32>(clamp(floor(fa), vec2<f32>(0.0), top));
    let b = vec2<u32>(clamp(floor(fb), vec2<f32>(0.0), top));
    var l = 1u;
    while (l < params.mips && any((b >> vec2<u32>(l)) - (a >> vec2<u32>(l)) > vec2<u32>(1u))) {
        l++;
    }
    let ta = vec2<i32>(a >> vec2<u32>(l));
    let tb = vec2<i32>(b >> vec2<u32>(l));
    let mip = i32(l) - 1;
    let floor_z = min(
        min(textureLoad(ink_hzb, ta, mip).x, textureLoad(ink_hzb, vec2<i32>(tb.x, ta.y), mip).x),
        min(textureLoad(ink_hzb, vec2<i32>(ta.x, tb.y), mip).x, textureLoad(ink_hzb, tb, mip).x),
    );
    return near * 1.0001 + 4.0e-5 >= floor_z;
}

fn overlay_visible(c: CullChunk) -> bool {
    let kind = c.pad2 & 3u;
    let on = array<u32, 3>(ON_STROKES, ON_MARKERS, ON_CURVES);
    if ((params.flags & on[min(kind, 2u)]) == 0u) {
        return false;
    }
    if ((c.pad2 & ALWAYS) != 0u) {
        return true;
    }
    if ((instances[c.row].flags & FLAG_HIDDEN) != 0u) {
        return false;
    }
    let m = instances[c.row].model;
    let el = 0.5 * (c.hi - c.lo);
    let center = (m * vec4<f32>(0.5 * (c.lo + c.hi), 1.0)).xyz + translations[c.row].xyz;
    var ext = abs(m[0].xyz) * el.x + abs(m[1].xyz) * el.y + abs(m[2].xyz) * el.z;
    ext += 1e-5 * (abs(center) + ext);
    let pad = reach_px(c);
    if (!padded_frustum(center, ext, pad)) {
        return false;
    }
    let hzb = select(HZB_INK, HZB_MARKERS, kind == KIND_MARKER);
    return (params.flags & hzb) == 0u || ink_visible(center, ext, pad);
}

@compute @workgroup_size(256)
fn cs_overlay_cull(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
    @builtin(local_invocation_index) t: u32,
) {
    let b = flat_id(wid, nwg);
    let i = b * BLOCK + t;
    var v = 0u;
    if (i < params.chunks) {
        let c = chunks[i];
        if (overlay_visible(c)) {
            v = c.count;
        }
    }
    keep_block(b, t, i, v);
}

// Kept items before chunk `i`, once `scan_blocks` has turned block sums into offsets.
fn kept_before(i: u32, total: u32) -> u32 {
    if (i >= params.chunks) {
        return total;
    }
    return offsets[i] + offsets[params.chunks + i / BLOCK];
}

// Per slot: the culled draw of its kept ids, or the full draw once at least 7/8 of it survives;
// writing and reading an id costs little, so only an almost unculled slot skips it.
@compute @workgroup_size(256)
fn cs_overlay_scan(@builtin(local_invocation_index) t: u32) {
    let total = scan_blocks(t);
    // Slots of kinds this call skips keep the draws an earlier call of the frame wrote.
    if (t < params.opaque_chunks && (params.flags & (1u << slots[t].kind)) != 0u) {
        let s = slots[t];
        let vis = kept_before(s.end_chunk, total) - kept_before(s.first_chunk, total);
        let full = vis * 8u >= s.items * 7u;
        let w = array<u32, 8>(s.verts, select(vis, 0u, full), 0u, 0u, s.verts, select(0u, s.items, full), 0u, 0u);
        for (var j = 0u; j < 8u; j++) {
            atomicStore(&args[SLOT_ARGS + 8u * t + j], w[j]);
        }
    }
    storageBarrier();
    if (t == 0u) {
        // Nothing to compact when every slot draws its whole page.
        var culls = false;
        for (var s = 0u; s < params.opaque_chunks; s++) {
            let on = (params.flags & (1u << slots[s].kind)) != 0u;
            culls = culls || (on && atomicLoad(&args[SLOT_ARGS + 8u * s + 5u]) == 0u);
        }
        atomicStore(&args[22], select(0u, atomicLoad(&args[23]), culls));
        atomicStore(&args[23], 0u);
    }
}

// `PER_GROUP` kept chunks per workgroup write their item ids into their slot's region; chunks of
// slots that draw in full write nothing.
@compute @workgroup_size(256)
fn cs_overlay_compact(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(num_workgroups) nwg: vec3<u32>,
    @builtin(local_invocation_index) t: u32,
) {
    let n = params.chunks;
    if (t < PER_GROUP) {
        let k = flat_id(wid, nwg) * PER_GROUP + t;
        var count = 0u;
        if (k < atomicLoad(&args[22])) {
            let ci = offsets[n + blocks() + k];
            let c = chunks[ci];
            let s = slots[c.pad0];
            if (atomicLoad(&args[SLOT_ARGS + 8u * c.pad0 + 5u]) == 0u) {
                count = c.count;
                seg_dst[t] = s.region + kept_before(ci, 0u) - kept_before(s.first_chunk, 0u);
                seg_src[t] = c.first;
            }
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
        visible[seg_dst[e] + j - base] = seg_src[e] + j - base;
    }
}

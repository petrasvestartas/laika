// Hi-Z pyramid (`hzb.wgsl`): each texel keeps the farthest (smallest Reverse-Z) depth of the 2×2
// texels below it, and one `8×8` workgroup writes up to four mips through workgroup memory.

// Valid source size (textures are padded to powers of two) and mips written by this dispatch.
struct Level {
    src: vec2<u32>,
    mips: u32,
    pad: u32,
};

@group(0) @binding(0) var<uniform> level: Level;
@group(0) @binding(1) var dst0: texture_storage_2d<r32float, write>;
@group(0) @binding(2) var dst1: texture_storage_2d<r32float, write>;
@group(0) @binding(3) var dst2: texture_storage_2d<r32float, write>;
@group(0) @binding(4) var dst3: texture_storage_2d<r32float, write>;
@group(0) @binding(5) var depth: texture_depth_2d;
@group(0) @binding(6) var src: texture_2d<f32>;

// Above every depth: texels outside a mip's valid size never lower a minimum, so odd sizes
// keep exactly the depths their texels cover.
const NONE: f32 = 2.0;
var<workgroup> tile: array<f32, 64>;

fn valid(m: u32) -> vec2<u32> {
    return (level.src + (vec2<u32>(2u) << vec2<u32>(m)) - 1u) >> vec2<u32>(m + 1u);
}

fn store(m: u32, p: vec2<u32>, v: f32) {
    if (any(p >= valid(m))) {
        return;
    }
    let c = vec4<f32>(v, 0.0, 0.0, 0.0);
    switch (m) {
        case 0u: { textureStore(dst0, p, c); }
        case 1u: { textureStore(dst1, p, c); }
        case 2u: { textureStore(dst2, p, c); }
        default: { textureStore(dst3, p, c); }
    }
}

// Mip 0 of this dispatch is given; mips 1..3 reduce the workgroup's tile in place.
fn reduce(wid: vec2<u32>, lid: vec2<u32>, first: f32) {
    var v = select(NONE, first, all(wid * 8u + lid < valid(0u)));
    store(0u, wid * 8u + lid, v);
    tile[lid.y * 8u + lid.x] = v;
    for (var m = 1u; m < level.mips; m++) {
        workgroupBarrier();
        let n = 8u >> m;
        let live = all(lid < vec2<u32>(n));
        if (live) {
            let a = min(tile[2u * lid.y * 8u + 2u * lid.x], tile[2u * lid.y * 8u + 2u * lid.x + 1u]);
            let b = min(tile[(2u * lid.y + 1u) * 8u + 2u * lid.x], tile[(2u * lid.y + 1u) * 8u + 2u * lid.x + 1u]);
            v = min(a, b);
        }
        workgroupBarrier();
        if (live) {
            tile[lid.y * 8u + lid.x] = v;
            store(m, wid * n + lid, v);
        }
    }
}

fn tap(p: vec2<u32>, d: u32) -> vec2<u32> {
    return min(p * 2u + vec2<u32>(d & 1u, d >> 1u), level.src - 1u);
}

@compute @workgroup_size(8, 8)
fn cs_from_depth(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    let p = wid.xy * 8u + lid.xy;
    var v = NONE;
    for (var d = 0u; d < 4u; d++) {
        v = min(v, textureLoad(depth, tap(p, d), 0));
    }
    reduce(wid.xy, lid.xy, v);
}

@compute @workgroup_size(8, 8)
fn cs_down(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    let p = wid.xy * 8u + lid.xy;
    var v = NONE;
    for (var d = 0u; d < 4u; d++) {
        v = min(v, textureLoad(src, tap(p, d), 0).x);
    }
    reduce(wid.xy, lid.xy, v);
}

// Procedural Z-up studio environment (`studio_radiance`) and its one-time IBL bake: GGX-prefiltered
// specular cube mips, a cosine-convolved irradiance cube and the split-sum BRDF lookup table.
// `vs_bake` reads the target slot from `instance_index`, so the bake needs no uniform buffer.

const PI: f32 = 3.14159265;
const SPEC_SIZE: f32 = 128.0; // `env_map.rs` `SPEC_SIZE`
const SPEC_MIPS: u32 = 6u;    // `env_map.rs` `SPEC_MIPS`
const IRR_SIZE: f32 = 16.0;
const LUT_SIZE: f32 = 64.0;
const KEY_BOX: vec3<f32> = vec3<f32>(-0.5507, -0.1502, 0.8211); // `shadow_map.rs` `KEY_LIGHT_DIR`
const FILL_BOX: vec3<f32> = vec3<f32>(0.7849, -0.4529, 0.4229);

struct BakeOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) slot: u32,
};

@vertex
fn vs_bake(@builtin(vertex_index) i: u32, @builtin(instance_index) slot: u32) -> BakeOut {
    let p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    var out: BakeOut;
    out.pos = vec4<f32>(p[i], 0.0, 1.0);
    out.slot = slot;
    return out;
}

// WebGPU cube-face orientation: texel `uv` on face `+X, -X, +Y, -Y, +Z, -Z` to a world direction.
fn cube_dir(face: u32, uv: vec2<f32>) -> vec3<f32> {
    let a = uv.x * 2.0 - 1.0;
    let b = uv.y * 2.0 - 1.0;
    switch face {
        case 0u: { return normalize(vec3<f32>(1.0, -b, -a)); }
        case 1u: { return normalize(vec3<f32>(-1.0, -b, a)); }
        case 2u: { return normalize(vec3<f32>(a, 1.0, b)); }
        case 3u: { return normalize(vec3<f32>(a, -1.0, -b)); }
        case 4u: { return normalize(vec3<f32>(a, -b, 1.0)); }
        default: { return normalize(vec3<f32>(-a, -b, -1.0)); }
    }
}

// Rectangular softbox seen along `axis`: gnomonic projection onto its plane, edges softened by
// `0.04` so the prefilter's finite sample set does not alias them.
fn softbox(d: vec3<f32>, axis: vec3<f32>, half_size: vec2<f32>) -> f32 {
    let c = dot(d, axis);
    if (c <= 0.0) {
        return 0.0;
    }
    let t = normalize(cross(vec3<f32>(0.0, 0.0, 1.0), axis));
    let e = abs(vec2<f32>(dot(d, t), dot(d, cross(axis, t))) / c) - half_size;
    return (1.0 - smoothstep(-0.04, 0.04, e.x)) * (1.0 - smoothstep(-0.04, 0.04, e.y));
}

// Linear radiance: a cool sky gradient over a darker warm floor, with a key softbox behind the
// shadow-casting light and a dimmer fill opposite it.
fn studio_radiance(d: vec3<f32>) -> vec3<f32> {
    let sky = mix(vec3<f32>(0.66, 0.67, 0.69), vec3<f32>(0.44, 0.49, 0.58), smoothstep(0.0, 0.9, d.z));
    let ground = vec3<f32>(0.17, 0.16, 0.15) * mix(1.0, 0.7, smoothstep(-0.1, -0.8, d.z));
    var l = mix(ground, sky, smoothstep(-0.05, 0.05, d.z));
    l += vec3<f32>(3.6, 3.5, 3.4) * softbox(d, KEY_BOX, vec2<f32>(0.32, 0.22));
    l += vec3<f32>(1.6, 1.65, 1.75) * softbox(d, FILL_BOX, vec2<f32>(0.45, 0.28));
    return l;
}

fn hammersley(i: u32, n: u32) -> vec2<f32> {
    var b = (i << 16u) | (i >> 16u);
    b = ((b & 0x55555555u) << 1u) | ((b & 0xAAAAAAAAu) >> 1u);
    b = ((b & 0x33333333u) << 2u) | ((b & 0xCCCCCCCCu) >> 2u);
    b = ((b & 0x0F0F0F0Fu) << 4u) | ((b & 0xF0F0F0F0u) >> 4u);
    b = ((b & 0x00FF00FFu) << 8u) | ((b & 0xFF00FF00u) >> 8u);
    return vec2<f32>(f32(i) / f32(n), f32(b) * 2.3283064365386963e-10);
}

fn tangent_frame(n: vec3<f32>) -> mat3x3<f32> {
    let up = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), abs(n.z) < 0.999);
    let t = normalize(cross(up, n));
    return mat3x3<f32>(t, cross(n, t), n);
}

// GGX-distributed half vector in tangent space (`a = roughness²`).
fn ggx_half(xi: vec2<f32>, a: f32) -> vec3<f32> {
    let phi = 2.0 * PI * xi.x;
    let ct = sqrt((1.0 - xi.y) / (1.0 + (a * a - 1.0) * xi.y));
    let st = sqrt(max(1.0 - ct * ct, 0.0));
    return vec3<f32>(st * cos(phi), st * sin(phi), ct);
}

// Slot `mip * 6 + face`; roughness `mip / (SPEC_MIPS - 1)`, with `N = V = R` (Karis 2013).
@fragment
fn fs_specular(in: BakeOut) -> @location(0) vec4<f32> {
    let mip = in.slot / 6u;
    let n = cube_dir(in.slot % 6u, in.pos.xy / (SPEC_SIZE / f32(1u << mip)));
    if (mip == 0u) {
        return vec4<f32>(studio_radiance(n), 1.0);
    }
    let rough = f32(mip) / f32(SPEC_MIPS - 1u);
    let tbn = tangent_frame(n);
    var sum = vec3<f32>(0.0);
    var w = 0.0;
    for (var i = 0u; i < 512u; i++) {
        let h = tbn * ggx_half(hammersley(i, 512u), rough * rough);
        let l = 2.0 * dot(n, h) * h - n;
        let ndl = dot(n, l);
        if (ndl > 0.0) {
            sum += studio_radiance(l) * ndl;
            w += ndl;
        }
    }
    return vec4<f32>(sum / max(w, 1.0e-4), 1.0);
}

// Cosine-weighted mean radiance, so diffuse radiance is `albedo * irradiance`.
@fragment
fn fs_irradiance(in: BakeOut) -> @location(0) vec4<f32> {
    let tbn = tangent_frame(cube_dir(in.slot, in.pos.xy / IRR_SIZE));
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < 1024u; i++) {
        let xi = hammersley(i, 1024u);
        let r = sqrt(xi.y);
        let phi = 2.0 * PI * xi.x;
        sum += studio_radiance(tbn * vec3<f32>(r * cos(phi), r * sin(phi), sqrt(1.0 - xi.y)));
    }
    return vec4<f32>(sum / 1024.0, 1.0);
}

// Split-sum scale and bias of `F0` over (`N·V`, roughness), Smith-GGX with `k = a / 2`.
@fragment
fn fs_brdf_lut(in: BakeOut) -> @location(0) vec4<f32> {
    let uv = in.pos.xy / LUT_SIZE;
    let ndv = max(uv.x, 1.0e-3);
    let a = uv.y * uv.y;
    let k = a * 0.5;
    let v = vec3<f32>(sqrt(1.0 - ndv * ndv), 0.0, ndv);
    var ab = vec2<f32>(0.0);
    for (var i = 0u; i < 256u; i++) {
        let h = ggx_half(hammersley(i, 256u), a);
        let l = 2.0 * dot(v, h) * h - v;
        let ndl = l.z;
        if (ndl > 0.0) {
            let vdh = max(dot(v, h), 0.0);
            let g = (ndv / (ndv * (1.0 - k) + k)) * (ndl / (ndl * (1.0 - k) + k));
            let g_vis = g * vdh / max(h.z * ndv, 1.0e-5);
            let fc = pow(1.0 - vdh, 5.0);
            ab += vec2<f32>((1.0 - fc) * g_vis, fc * g_vis);
        }
    }
    return vec4<f32>(ab / 256.0, 0.0, 1.0);
}

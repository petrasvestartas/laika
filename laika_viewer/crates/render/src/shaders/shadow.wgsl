// Realistic key light (`shadow.wgsl`), composed after `common.wgsl`: the `@group(1)` uniform and
// IBL/shadow bindings, reverse-Z shadow-map PCF, the depth-only caster pass and the ground catcher.

struct Realistic {
    light_view_proj: mat4x4<f32>,
    key: vec4<f32>,    // xyz = unit direction toward the key light, w = key irradiance
    shadow: vec4<f32>, // x = shadow texel (uv), y = normal offset (mm), z = receiver bias, w = catcher strength
    ground: vec4<f32>, // xy = catcher centre, z = catcher height (anchor-relative mm), w = radius (0 = off)
    env: vec4<f32>,    // x = exposure, y = last specular mip, z = IBL intensity, w = roughness
};

@group(1) @binding(0) var<uniform> real: Realistic;
@group(1) @binding(1) var spec_cube: texture_cube<f32>;
@group(1) @binding(2) var irr_cube: texture_cube<f32>;
@group(1) @binding(3) var brdf_lut: texture_2d<f32>;
@group(1) @binding(4) var env_samp: sampler;
@group(1) @binding(5) var shadow_map: texture_depth_2d;
@group(1) @binding(6) var shadow_samp: sampler_comparison;

// Fraction of the key light reaching `world_rel`. The map is reverse-Z like the main view: `1` at
// the light-side near plane, cleared to `0`, compared `GreaterEqual`, so a receiver at or nearer the
// light than the stored caster is lit. A receiver past the far plane clamps to `0` and is lit only
// where no caster was drawn. The normal offset grows at grazing light; 3x3 bilinear PCF taps.
fn key_visibility(world_rel: vec3<f32>, n: vec3<f32>) -> f32 {
    let ndl = clamp(dot(n, real.key.xyz), 0.0, 1.0);
    let p = world_rel + n * (real.shadow.y * (1.5 - ndl));
    let c = real.light_view_proj * vec4<f32>(p, 1.0);
    let uv = vec2<f32>(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5);
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) {
        return 1.0;
    }
    let ref_z = max(c.z + real.shadow.z, 0.0);
    var sum = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let at = uv + vec2<f32>(f32(x), f32(y)) * real.shadow.x;
            sum += textureSampleCompareLevel(shadow_map, shadow_samp, at, ref_z);
        }
    }
    return sum / 9.0;
}

struct CasterIn {
    @location(0) pos: vec3<f32>,
    @location(3) object_row: u32,
};

struct CasterOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_rel: vec3<f32>,
};

// Hidden, wireframe-only, clipping-plane and see-through rows cast nothing.
@vertex
fn vs_caster(v: CasterIn) -> CasterOut {
    return caster_vertex(v.pos, v.object_row);
}

@vertex
fn vs_caster_pull(@builtin(vertex_index) i: u32) -> CasterOut {
    let p = pulled(i);
    return caster_vertex(p.pos, p.object_row);
}

fn caster_vertex(pos: vec3<f32>, row: u32) -> CasterOut {
    let inst = instances[row];
    var out: CasterOut;
    let see_through = inst.tint_rgba.a < 0.999
        || ((inst.flags & FLAG_ALPHA_OVERRIDE) != 0u && inst.reserved.x < 0.999);
    if ((inst.flags & FLAG_CULLED_SOLID) != 0u || see_through) {
        out.clip_pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.world_rel = vec3<f32>(0.0);
        return out;
    }
    out.world_rel = (inst.model * vec4<f32>(pos, 1.0)).xyz + translations[row].xyz;
    out.clip_pos = real.light_view_proj * vec4<f32>(out.world_rel, 1.0);
    return out;
}

// Only bound while clip planes are active; otherwise the caster pipeline has no fragment stage.
@fragment
fn fs_caster(in: CasterOut) {
    if (!clip_planes_ok(in.world_rel)) {
        discard;
    }
}

struct GroundOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_rel: vec3<f32>,
};

@vertex
fn vs_catcher(@builtin(vertex_index) i: u32) -> GroundOut {
    let corner = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    var out: GroundOut;
    out.world_rel = vec3<f32>(real.ground.xy + corner[i] * real.ground.w, real.ground.z);
    out.clip_pos = frame.view_proj * vec4<f32>(out.world_rel, 1.0);
    return out;
}

// Shadow catcher: black at the key light's lost fraction, fading over the outer 45 % of its radius,
// discarded where lit, so the ground keeps the background and grid outside the shadow.
@fragment
fn fs_catcher(in: GroundOut) -> @location(0) vec4<f32> {
    let rim = length(in.world_rel.xy - real.ground.xy) / max(real.ground.w, 1.0e-3);
    if (rim >= 1.0 || frame.eye_rel.z <= real.ground.z) {
        discard;
    }
    let lost = 1.0 - key_visibility(in.world_rel, vec3<f32>(0.0, 0.0, 1.0));
    let shade = lost * real.shadow.w * (1.0 - smoothstep(0.55, 1.0, rim));
    if (shade < 0.002) {
        discard;
    }
    return vec4<f32>(0.0, 0.0, 0.0, shade);
}

// Realistic solid shading (`fs_pbr`), composed after `mesh.wgsl` and `shadow.wgsl`: a dielectric
// metallic-roughness BRDF (GGX, height-correlated Smith, Schlick) lit by the shadowed key light and
// split-sum image-based lighting, tone mapped with Khronos PBR Neutral into the display encoding.

const PBR_PI: f32 = 3.14159265;
const F0_DIELECTRIC: f32 = 0.04;

// Object colours are display (sRGB) values; lighting runs in linear light.
fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

// The viewport targets are `Rgba8Unorm`, so the shader encodes sRGB itself.
fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> {
    let k = max(c, vec3<f32>(0.0));
    return select(1.055 * pow(k, vec3<f32>(1.0 / 2.4)) - 0.055, k * 12.92, k <= vec3<f32>(0.0031308));
}

// Khronos PBR Neutral: identity below `0.76`, so CAD colours keep their hue and lightness.
fn pbr_neutral(color: vec3<f32>) -> vec3<f32> {
    let x = min(color.r, min(color.g, color.b));
    let offset = select(0.04, x - 6.25 * x * x, x < 0.08);
    var c = color - offset;
    let peak = max(c.r, max(c.g, c.b));
    if (peak < 0.76) {
        return c;
    }
    let new_peak = 1.0 - 0.0576 / (peak - 0.52);
    c *= new_peak / peak;
    return mix(c, vec3<f32>(new_peak), 1.0 - 1.0 / (0.15 * (peak - new_peak) + 1.0));
}

fn ggx_d(ndh: f32, a: f32) -> f32 {
    let a2 = a * a;
    let d = ndh * ndh * (a2 - 1.0) + 1.0;
    return a2 / (PBR_PI * d * d);
}

fn smith_vis(ndv: f32, ndl: f32, a: f32) -> f32 {
    let a2 = a * a;
    let gv = ndl * sqrt(ndv * ndv * (1.0 - a2) + a2);
    let gl = ndv * sqrt(ndl * ndl * (1.0 - a2) + a2);
    return 0.5 / max(gv + gl, 1.0e-5);
}

// Linear exitance of a dielectric at `world_rel` with unit normal `n` and view vector `v`.
fn shade_realistic(albedo: vec3<f32>, n: vec3<f32>, v: vec3<f32>, world_rel: vec3<f32>) -> vec3<f32> {
    let rough = real.env.w;
    let a = rough * rough;
    let f0 = vec3<f32>(F0_DIELECTRIC);
    let ndv = max(dot(n, v), 1.0e-4);
    let l = real.key.xyz;
    let ndl = max(dot(n, l), 0.0);
    var direct = vec3<f32>(0.0);
    if (ndl > 0.0) {
        let h = normalize(l + v);
        let f = f0 + (1.0 - f0) * pow(1.0 - max(dot(v, h), 0.0), 5.0);
        let spec = ggx_d(max(dot(n, h), 0.0), a) * smith_vis(ndv, ndl, a) * f;
        let lit = real.key.w * ndl * key_visibility(world_rel, n);
        direct = ((1.0 - f) * albedo / PBR_PI + spec) * lit;
    }
    let fr = f0 + (max(vec3<f32>(1.0 - rough), f0) - f0) * pow(1.0 - ndv, 5.0);
    let irr = textureSampleLevel(irr_cube, env_samp, n, 0.0).rgb;
    let pre = textureSampleLevel(spec_cube, env_samp, reflect(-v, n), rough * real.env.y).rgb;
    let ab = textureSampleLevel(brdf_lut, env_samp, vec2<f32>(ndv, rough), 0.0).rg;
    let ambient = (1.0 - fr) * albedo * irr + pre * (f0 * ab.x + ab.y);
    return (direct + ambient * real.env.z) * real.env.x;
}

@fragment
fn fs_pbr(in: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    if (!clip_planes_ok(in.world_rel)) {
        discard;
    }
    let clip_cnt = min(u32(round(frame.cplane_origin.w)), 6u);
    let eff_front = front != (in.mirrored != 0u);
    let alpha = select(in.color.a * frame.light_dir.w, in.obj_alpha, in.obj_alpha >= 0.0);
    if (!eff_front && (in.flags & FLAG_CLOSED_SOLID) != 0u && alpha < 0.999 && clip_cnt == 0u) {
        discard;
    }
    var n = normalize(in.world_nrm);
    if (!eff_front) {
        n = -n;
    }
    let ortho_fwd = vec3<f32>(frame.view_proj[0].z, frame.view_proj[1].z, frame.view_proj[2].z);
    let v = select(
        normalize(frame.eye_rel.xyz - in.world_rel),
        normalize(ortho_fwd),
        frame.clip_opts.z > 0.5,
    );
    let backface_red = !eff_front && frame.view_flags.y > 0.5;
    var base = select(in.color.rgb, BACKFACE_COLOR, backface_red);
    if (!eff_front && !backface_red && clip_cnt > 0u && frame.clip_opts.x > 0.5) {
        base = mix(base, vec3<f32>(0.76, 0.34, 0.28), 0.55);
    }
    let hdr = shade_realistic(srgb_to_linear(base), n, v, in.world_rel);
    var lit = linear_to_srgb(pbr_neutral(hdr));
    if ((in.flags & FLAG_SELECTED) != 0u) {
        lit = mix(lit, vec3<f32>(1.0, 0.95, 0.08), 0.70);
    } else if ((in.flags & FLAG_HOVERED) != 0u) {
        lit = mix(lit, vec3<f32>(0.15, 0.62, 0.78), 0.28);
    }
    return vec4<f32>(clamp(lit, vec3<f32>(0.0), vec3<f32>(1.0)), alpha);
}

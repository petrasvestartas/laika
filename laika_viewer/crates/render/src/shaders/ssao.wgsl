// Arctic & studio contact shadows (`ssao.wgsl`):
// 1. `fs_ao`: Jimenez GTAO horizon search on `Depth32Float` solids + 3D CPlane floor shadows.
// 2. `fs_blur_x` & `fs_composite_y`: separable 9-tap cross-bilateral filter preventing bleed.

struct SsaoUniform {
    eye_rel: vec4<f32>,   // xyz = eye - anchor, w = 1.0 (ortho) | 0.0 (persp)
    cam_right: vec4<f32>, // xyz = right, w = tan(fov_y/2)*aspect | ortho_hw
    cam_up: vec4<f32>,    // xyz = up,    w = tan(fov_y/2)        | ortho_hh
    cam_fwd: vec4<f32>,   // xyz = fwd,   w = z_near_mm           | z_far_mm
    cplane_o: vec4<f32>,  // xyz = cplane_origin - anchor, w = dist_mm | ortho_span_mm
    cplane_n: vec4<f32>,  // xyz = cplane_normal, w = ao_radius_mm
    params: vec4<f32>,    // [width_px, height_px, ground_radius_mm, strength]
    light_dir: vec4<f32>, // xyz = studio key light dir, w = ground_shadow_enabled
    outline: vec4<f32>,   // x = silhouette outline half width px (0 = none)
};

@group(0) @binding(0) var depth_tex: texture_depth_2d;
@group(0) @binding(1) var<uniform> ubo: SsaoUniform;
@group(0) @binding(2) var ao_src: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    return vec4<f32>(p[i], 0.0, 1.0);
}

fn dims_i32() -> vec2<i32> {
    return max(vec2<i32>(ubo.params.xy), vec2<i32>(1));
}

fn load_z(c: vec2<i32>) -> f32 {
    return textureLoad(depth_tex, clamp(c, vec2<i32>(0), dims_i32() - vec2<i32>(1)), 0);
}

fn along_from_z(z: f32) -> f32 {
    if (ubo.eye_rel.w < 0.5) {
        return ubo.cam_fwd.w / max(z, 1.0e-7);
    }
    return ubo.cam_fwd.w - z * ubo.cplane_o.w;
}

fn pixel_mm_at(along: f32) -> f32 {
    let scale = select(along, 1.0, ubo.eye_rel.w >= 0.5);
    return (2.0 * ubo.cam_up.w * max(scale, 1.0)) / max(ubo.params.y, 1.0);
}

fn solid_pos(px: vec2<f32>, z: f32) -> vec3<f32> {
    let ndc = vec2<f32>((px.x / ubo.params.x) * 2.0 - 1.0, 1.0 - (px.y / ubo.params.y) * 2.0);
    let along = along_from_z(z);
    let scale = select(along, 1.0, ubo.eye_rel.w >= 0.5);
    let vx = ndc.x * ubo.cam_right.w * scale;
    let vy = ndc.y * ubo.cam_up.w * scale;
    return ubo.eye_rel.xyz + vx * ubo.cam_right.xyz + vy * ubo.cam_up.xyz + along * ubo.cam_fwd.xyz;
}

fn ray_dir_at(px: vec2<f32>) -> vec3<f32> {
    if (ubo.eye_rel.w >= 0.5) {
        return ubo.cam_fwd.xyz;
    }
    let ndc = vec2<f32>((px.x / ubo.params.x) * 2.0 - 1.0, 1.0 - (px.y / ubo.params.y) * 2.0);
    return normalize(
        ubo.cam_fwd.xyz
        + (ndc.x * ubo.cam_right.w) * ubo.cam_right.xyz
        + (ndc.y * ubo.cam_up.w) * ubo.cam_up.xyz
    );
}

fn solid_normal(c: vec2<i32>, p: vec3<f32>, z: f32) -> vec3<f32> {
    let zr = load_z(c + vec2<i32>(1, 0));
    let zl = load_z(c - vec2<i32>(1, 0));
    let zd = load_z(c + vec2<i32>(0, 1));
    let zu = load_z(c - vec2<i32>(0, 1));
    let pr = solid_pos(vec2<f32>(c + vec2<i32>(1, 0)) + 0.5, max(zr, 1.0e-6));
    let pl = solid_pos(vec2<f32>(c - vec2<i32>(1, 0)) + 0.5, max(zl, 1.0e-6));
    let pd = solid_pos(vec2<f32>(c + vec2<i32>(0, 1)) + 0.5, max(zd, 1.0e-6));
    let pu = solid_pos(vec2<f32>(c - vec2<i32>(0, 1)) + 0.5, max(zu, 1.0e-6));
    let use_r = zr > 0.0 && (zl <= 0.0 || abs(zr - z) < abs(zl - z));
    let use_d = zd > 0.0 && (zu <= 0.0 || abs(zd - z) < abs(zu - z));
    let dx = select(p - pl, pr - p, use_r);
    let dy = select(p - pu, pd - p, use_d);
    let raw = cross(dy, dx);
    let n = raw / max(length(raw), 1.0e-8);
    let view_v = -ray_dir_at(vec2<f32>(c) + 0.5);
    return select(-n, n, dot(n, view_v) >= 0.0);
}

fn gtao_arc(h: f32, n: f32) -> f32 {
    return (cos(n) + 2.0 * h * sin(n) - cos(2.0 * h - n)) * 0.25;
}

@fragment
fn fs_ao(@builtin(position) pos: vec4<f32>) -> @location(0) f32 {
    let c = vec2<i32>(pos.xy);
    let px = vec2<f32>(c) + 0.5;
    let z = load_z(c);
    let ign = fract(52.9829189 * fract(dot(floor(pos.xy), vec2<f32>(0.06711056, 0.00583715))));

    if (z <= 0.0) {
        if (ubo.light_dir.w < 0.5) {
            return 0.0;
        }
        let ndc = vec2<f32>((px.x / ubo.params.x) * 2.0 - 1.0, 1.0 - (px.y / ubo.params.y) * 2.0);
        var r_orig = ubo.eye_rel.xyz;
        if (ubo.eye_rel.w >= 0.5) {
            r_orig += (ndc.x * ubo.cam_right.w) * ubo.cam_right.xyz + (ndc.y * ubo.cam_up.w) * ubo.cam_up.xyz;
        }
        let r_dir = ray_dir_at(px);
        let cam_h = dot(r_orig - ubo.cplane_o.xyz, ubo.cplane_n.xyz);
        if (abs(cam_h) < 1.0e-2) {
            return 0.0;
        }
        let n_up = ubo.cplane_n.xyz * sign(cam_h);
        let denom = dot(r_dir, n_up);
        if (denom >= -1.0e-4) {
            return 0.0;
        }
        let t_hit = dot(ubo.cplane_o.xyz - r_orig, n_up) / denom;
        let r_gnd = ubo.params.z;
        if (t_hit <= 0.0 || t_hit > r_gnd * 22.0) {
            return 0.0;
        }
        let p_flr = r_orig + t_hit * r_dir;
        let along_f = dot(p_flr - ubo.eye_rel.xyz, ubo.cam_fwd.xyz);
        let r_px = clamp(r_gnd / max(pixel_mm_at(along_f), 1.0e-4), 6.0, 96.0);
        let key_d = normalize(ubo.light_dir.xyz);
        var sum = 0.0;
        for (var d = 0u; d < 16u; d++) {
            let ang = (f32(d) + ign) * 0.392699082;
            let axis = vec2<f32>(cos(ang), sin(ang));
            var hor = 0.0;
            for (var s = 0u; s < 6u; s++) {
                let jit = fract(ign + f32(d) * 0.618034);
                let frac = (f32(s) + 0.4 + jit * 0.5) / 6.0;
                let span_px = max(1.5, r_px * frac * frac);
                let q = vec2<i32>(floor(px + axis * span_px));
                let zq = load_z(q);
                if (zq <= 0.0) { continue; }
                let delta = solid_pos(vec2<f32>(q) + 0.5, zq) - p_flr;
                let h = dot(delta, n_up);
                let d_xy = length(delta - h * n_up);
                if (h <= 0.8 || h > r_gnd * 1.5 || d_xy > r_gnd) { continue; }
                let dir3 = delta / max(length(delta), 1.0e-3);
                let key_w = 0.82 + 0.55 * max(dot(dir3, key_d), 0.0);
                let elev = max(dir3.z * 0.0 + h / max(length(delta), 1.0e-3) - 0.03, 0.0);
                let rad = 1.0 - smoothstep(r_gnd * 0.05, r_gnd, d_xy);
                let vert = 1.0 - smoothstep(0.0, r_gnd * 1.45, h);
                hor = max(hor, elev * rad * vert * key_w);
            }
            sum += hor;
        }
        return clamp((sum / 16.0) * 2.85 * ubo.params.w, 0.0, 0.62);
    }

    let p = solid_pos(px, z);
    let n = solid_normal(c, p, z);
    let view_v = -ray_dir_at(px);
    let r_ao = ubo.cplane_n.w;
    let r_px = clamp((r_ao * 1.35) / max(pixel_mm_at(along_from_z(z)), 1.0e-4), 4.0, 84.0);
    let step_x = solid_pos(px + vec2<f32>(1.0, 0.0), z) - p;
    let step_y = solid_pos(px + vec2<f32>(0.0, 1.0), z) - p;
    var occ = 0.0;
    for (var sl = 0u; sl < 6u; sl++) {
        let ang = (f32(sl) + ign) * 0.523598776;
        let axis = vec2<f32>(cos(ang), sin(ang));
        let tang = step_x * axis.x + step_y * axis.y;
        let side_v = normalize(tang - view_v * dot(tang, view_v));
        let pl_n = cross(side_v, view_v);
        let proj_n = n - pl_n * dot(n, pl_n);
        let n_len = length(proj_n);
        let n_ang = atan2(dot(proj_n, side_v), dot(proj_n, view_v));
        var sl_occ = 0.0;
        for (var sgn = -1; sgn <= 1; sgn += 2) {
            let sn = n_ang * f32(sgn);
            let low = cos(sn + 1.570796327);
            var hor = low;
            for (var s = 0u; s < 6u; s++) {
                let jit = fract(ign + f32(sl) * 0.618034 + f32(sgn) * 0.25);
                let frac = (f32(s) + 0.35 + jit * 0.65) / 6.0;
                let span_px = max(1.5, r_px * frac * frac);
                let q = vec2<i32>(floor(px + axis * (f32(sgn) * span_px)));
                let zq = load_z(q);
                if (zq <= 0.0) { continue; }
                let delta = solid_pos(vec2<f32>(q) + 0.5, zq) - p;
                let dist = length(delta);
                if (dist <= 1.0e-3 || dist > r_ao * 2.2) { continue; }
                if (dot(delta, n) <= dist * 0.07 + r_ao * 0.015) { continue; }
                let w = 1.0 - smoothstep(r_ao * 0.35, r_ao * 2.1, dist);
                hor = max(hor, mix(low, dot(delta / dist, view_v), w));
            }
            sl_occ += gtao_arc(sn + 1.570796327, sn) - gtao_arc(acos(clamp(hor, -1.0, 1.0)), sn);
        }
        occ += n_len * sl_occ;
    }
    return clamp((occ / 6.0) * 1.22 * ubo.params.w, 0.0, 0.68);
}

fn bilateral_blur(pos: vec2<f32>, axis: vec2<i32>) -> f32 {
    let c = vec2<i32>(pos);
    let zc = load_z(c);
    let is_solid = zc > 0.0;
    let ac = select(0.0, along_from_z(zc), is_solid);
    let offsets = array<i32, 9>(-6, -4, -2, -1, 0, 1, 2, 4, 6);
    var sum = 0.0;
    var wsum = 0.0;
    for (var i = 0; i < 9; i++) {
        let step_i = select(offsets[i], i - 4, is_solid);
        let q = clamp(c + axis * step_i, vec2<i32>(0), dims_i32() - vec2<i32>(1));
        let zq = load_z(q);
        if ((zq > 0.0) != is_solid) { continue; }
        var w = exp(-f32(step_i * step_i) * select(0.035, 0.11, is_solid));
        if (is_solid) {
            let aq = along_from_z(zq);
            let diff = abs(ac - aq) / max(ac * 0.022, 2.0);
            w *= exp(-diff * diff);
        }
        sum += textureLoad(ao_src, q, 0).x * w;
        wsum += w;
    }
    return sum / max(wsum, 1.0e-6);
}

@fragment
fn fs_blur_x(@builtin(position) pos: vec4<f32>) -> @location(0) f32 {
    return bilateral_blur(pos.xy, vec2<i32>(1, 0));
}

// Arctic silhouettes, as the Session Viewer drew them: a pixel goes black within `outline.x` px of a solid in front of where
// its own surface would be there (its depth carried along its slope), or of any solid when it is background; one side of each
// edge only, so crowded edges stay lines and surfaces seen edge-on stay grey.
fn along_or(c: vec2<i32>, fallback: f32) -> f32 {
    let z = load_z(c);
    return select(fallback, along_from_z(z), z > 0.0);
}

fn silhouette(c: vec2<i32>) -> f32 {
    let r = ubo.outline.x;
    if (r <= 0.0) { return 0.0; }
    let zc = load_z(c);
    let solid_c = zc > 0.0;
    let ac = select(0.0, along_from_z(zc), solid_c);
    let gx = 0.5 * (along_or(c + vec2<i32>(1, 0), ac) - along_or(c - vec2<i32>(1, 0), ac));
    let gy = 0.5 * (along_or(c + vec2<i32>(0, 1), ac) - along_or(c - vec2<i32>(0, 1), ac));
    let tol = max(pixel_mm_at(max(ac, 1.0)) * 2.0, 3.0);
    var hit = 0.0;
    for (var i = 0; i < 16; i++) {
        let d = vec2<f32>(cos(f32(i) * 0.392699), sin(f32(i) * 0.392699));
        for (var k = 1; k <= 2; k++) {
            let o = vec2<i32>(round(d * r * f32(k) * 0.5));
            let zq = load_z(c + o);
            if (zq <= 0.0) { continue; }
            let expected = ac + gx * f32(o.x) + gy * f32(o.y);
            if (!solid_c || along_from_z(zq) < expected - tol) { hit = 1.0; }
        }
    }
    return hit;
}

@fragment
fn fs_composite_y(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let ao = bilateral_blur(pos.xy, vec2<i32>(0, 1));
    let ink = silhouette(vec2<i32>(pos.xy));
    return vec4<f32>(0.05, 0.06, 0.08, max(ao, 0.92 * ink));
}

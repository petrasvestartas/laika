// Arctic & studio contact shadows (`ssao.wgsl`):
// 1. `fs_ao`: half/DPR-scaled Jimenez GTAO + scene-bounded floor contact shadows.
// 2. `fs_blur_x` & `fs_composite_y`: depth-aware bilateral filter/upsample + full-res silhouettes.

struct SsaoUniform {
    eye_rel: vec4<f32>,   // xyz = eye - anchor, w = 1.0 (ortho) | 0.0 (persp)
    cam_right: vec4<f32>, // xyz = right, w = tan(fov_y/2)*aspect | ortho_hw
    cam_up: vec4<f32>,    // xyz = up,    w = tan(fov_y/2)        | ortho_hh
    cam_fwd: vec4<f32>,   // xyz = fwd,   w = z_near_mm           | z_far_mm
    cplane_o: vec4<f32>,  // xy = [ao_width_px, ao_height_px], w = dist_mm | ortho_span_mm
    cplane_n: vec4<f32>,  // xyz = cplane_normal, w = ao_radius_mm
    params: vec4<f32>,    // [full_width_px, full_height_px, ground_radius_mm, strength]
    light_dir: vec4<f32>, // xy = footprint_center_rel, z = footprint_reach_mm, w = ground_enabled
    ambient: vec4<f32>,   // [outline_px, sample_reach_cap_px, ground_height_rel_mm, 0]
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

fn ao_dims_f32() -> vec2<f32> {
    return max(ubo.cplane_o.xy, vec2<f32>(1.0));
}

fn full_px(ao_pos: vec2<f32>) -> vec2<f32> {
    return floor(ao_pos / ao_dims_f32() * ubo.params.xy) + 0.5;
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

// Half/DPR-scaled Session Viewer ambient pass: IGN-jittered GTAO over 3 slices on solids and a
// footprint-culled 12-direction horizon search on the floor under the scene; each clamped at 0.65.
@fragment
fn fs_ao(@builtin(position) pos: vec4<f32>) -> @location(0) f32 {
    let px = full_px(pos.xy);
    let c = vec2<i32>(px);
    let z = load_z(c);
    let ign = fract(52.9829189 * fract(dot(floor(pos.xy), vec2<f32>(0.06711056, 0.00583715))));

    if (z <= 0.0) {
        let r_gnd = ubo.params.z;
        if (ubo.light_dir.w < 0.5 || r_gnd <= 0.0) {
            return 0.0;
        }
        let ndc = vec2<f32>((px.x / ubo.params.x) * 2.0 - 1.0, 1.0 - (px.y / ubo.params.y) * 2.0);
        var r_orig = ubo.eye_rel.xyz;
        if (ubo.eye_rel.w >= 0.5) {
            r_orig += (ndc.x * ubo.cam_right.w) * ubo.cam_right.xyz + (ndc.y * ubo.cam_up.w) * ubo.cam_up.xyz;
        }
        let r_dir = ray_dir_at(px);
        if (r_dir.z >= -1.0e-7 || r_orig.z < ubo.ambient.z) {
            return 0.0;
        }
        let p_flr = r_orig + r_dir * ((ubo.ambient.z - r_orig.z) / r_dir.z);
        if (ubo.light_dir.z > 0.0 && length(p_flr.xy - ubo.light_dir.xy) > ubo.light_dir.z) {
            return 0.0;
        }
        let along_f = dot(p_flr - ubo.eye_rel.xyz, ubo.cam_fwd.xyz);
        let r_px = min(r_gnd * 6.0 / max(pixel_mm_at(along_f), 1.0e-4), ubo.ambient.y * 0.5);
        let reach = r_gnd * 6.0;
        var sum = 0.0;
        for (var d = 0u; d < 12u; d++) {
            let ang = (f32(d) + ign) * 0.523598776;
            let axis = vec2<f32>(cos(ang), sin(ang));
            var hor = 0.0;
            for (var s = 0u; s < 4u; s++) {
                let frac = (f32(s) + 0.5 + fract(ign + f32(d) * 0.618034) * 0.5) / 4.0;
                let q = vec2<i32>(floor(px + axis * max(1.5, r_px * frac * frac)));
                let zq = load_z(q);
                if (zq <= 0.0) { continue; }
                let delta = solid_pos(vec2<f32>(q) + 0.5, zq) - p_flr;
                if (delta.z <= 0.0 || delta.z >= reach) { continue; }
                let elev = max(delta.z / max(length(delta), 1.0e-6) - 0.04, 0.0);
                let radial = 1.0 - smoothstep(reach * 0.1, reach, length(delta.xy));
                let vert = 1.0 - smoothstep(0.0, reach, delta.z);
                hor = max(hor, elev * radial * vert * vert);
            }
            sum += hor;
        }
        return clamp(sum * (2.6 / 12.0) * ubo.params.w, 0.0, 0.65);
    }

    let r_ao = ubo.cplane_n.w;
    if (r_ao <= 0.0) {
        return 0.0;
    }
    let p = solid_pos(px, z);
    let n = solid_normal(c, p, z);
    let view_v = -ray_dir_at(px);
    let r_px = min(r_ao * 8.0 / max(pixel_mm_at(along_from_z(z)), 1.0e-4), ubo.ambient.y);
    let step_x = solid_pos(px + vec2<f32>(1.0, 0.0), z) - p;
    let step_y = solid_pos(px + vec2<f32>(0.0, 1.0), z) - p;
    var occ = 0.0;
    for (var sl = 0u; sl < 3u; sl++) {
        let ang = (f32(sl) + ign) * 1.047197551;
        let axis = vec2<f32>(cos(ang), sin(ang));
        let tang = step_x * axis.x + step_y * axis.y;
        let side_v = normalize(tang - view_v * dot(tang, view_v));
        let pl_n = cross(side_v, view_v);
        let proj_n = n - pl_n * dot(n, pl_n);
        let n_ang = atan2(dot(proj_n, side_v), dot(proj_n, view_v));
        var sl_occ = 0.0;
        for (var sgn = -1; sgn <= 1; sgn += 2) {
            let sn = n_ang * f32(sgn);
            let low = cos(sn + 1.570796327);
            var hor = low;
            for (var s = 0u; s < 4u; s++) {
                let frac = (f32(s) + 0.5) / 4.0;
                let q = vec2<i32>(floor(px + axis * (f32(sgn) * max(1.5, r_px * frac * frac))));
                let zq = load_z(q);
                if (zq <= 0.0) { continue; }
                let delta = solid_pos(vec2<f32>(q) + 0.5, zq) - p;
                let dist = max(length(delta), 1.0e-6);
                if (dot(delta, n) <= dist * 0.07 + r_ao * 0.025) { continue; }
                let near_w = 1.0 - smoothstep(r_ao * 0.5, r_ao * 2.0, dist);
                let w = max(near_w, 0.75 * (1.0 - smoothstep(r_ao * 4.0, r_ao * 16.0, dist)));
                hor = max(hor, mix(low, dot(delta / dist, view_v), w));
            }
            sl_occ += gtao_arc(sn + 1.570796327, sn) - gtao_arc(acos(clamp(hor, -1.0, 1.0)), sn);
        }
        occ += length(proj_n) * sl_occ;
    }
    return clamp((occ / 3.0) * 1.08 * ubo.params.w, 0.0, 0.65);
}

@fragment
fn fs_blur_x(@builtin(position) pos: vec4<f32>) -> @location(0) f32 {
    let ao_max = max(vec2<i32>(ao_dims_f32()) - vec2<i32>(1), vec2<i32>(0));
    let c = vec2<i32>(pos.xy);
    let zc = load_z(vec2<i32>(full_px(pos.xy)));
    let is_solid = zc > 0.0;
    let ac = select(0.0, along_from_z(zc), is_solid);
    let offsets = array<i32, 7>(-4, -3, -1, 0, 1, 3, 4);
    var sum = 0.0;
    var wsum = 0.0;
    for (var i = 0; i < 7; i++) {
        let step_i = select(offsets[i], i - 3, is_solid);
        let q = clamp(c + vec2<i32>(step_i, 0), vec2<i32>(0), ao_max);
        let zq = load_z(vec2<i32>(full_px(vec2<f32>(q) + 0.5)));
        if ((zq > 0.0) != is_solid) { continue; }
        var w = exp(-f32(step_i * step_i) * select(0.06, 0.14, is_solid));
        if (is_solid) {
            let diff = abs(ac - along_from_z(zq)) / max(ac * 0.024, 2.0);
            w *= exp(-diff * diff);
        }
        sum += textureLoad(ao_src, q, 0).x * w;
        wsum += w;
    }
    return sum / max(wsum, 1.0e-6);
}

fn along_or(c: vec2<i32>, fallback: f32) -> f32 {
    let z = load_z(c);
    return select(fallback, along_from_z(z), z > 0.0);
}

fn silhouette(c: vec2<i32>, zc: f32) -> f32 {
    let r = ubo.ambient.x;
    if (r <= 0.0) { return 0.0; }
    let solid_c = zc > 0.0;
    let ac = select(0.0, along_from_z(zc), solid_c);
    let gx = 0.5 * (along_or(c + vec2<i32>(1, 0), ac) - along_or(c - vec2<i32>(1, 0), ac));
    let gy = 0.5 * (along_or(c + vec2<i32>(0, 1), ac) - along_or(c - vec2<i32>(0, 1), ac));
    let tol = max(pixel_mm_at(max(ac, 1.0)) * 2.0, 3.0);
    for (var i = 0; i < 8; i++) {
        let d = vec2<f32>(cos(f32(i) * 0.785398163), sin(f32(i) * 0.785398163));
        for (var k = 1; k <= 2; k++) {
            let o = vec2<i32>(round(d * r * f32(k) * 0.5));
            let zq = load_z(c + o);
            if (zq <= 0.0) { continue; }
            if (!solid_c || along_from_z(zq) < ac + gx * f32(o.x) + gy * f32(o.y) - tol) {
                return 1.0;
            }
        }
    }
    return 0.0;
}

@fragment
fn fs_composite_y(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let cf = vec2<i32>(pos.xy);
    let zc = load_z(cf);
    let ink = silhouette(cf, zc);
    let is_solid = zc > 0.0;
    let ac = select(0.0, along_from_z(zc), is_solid);
    let ao_max = max(vec2<i32>(ao_dims_f32()) - vec2<i32>(1), vec2<i32>(0));
    let uv_ao = pos.xy / max(ubo.params.xy, vec2<f32>(1.0)) * ao_dims_f32() - vec2<f32>(0.5);
    let base = vec2<i32>(floor(uv_ao));
    let fx = clamp(uv_ao.x - f32(base.x), 0.0, 1.0);
    let wy_off = array<i32, 5>(-2, -1, 0, 1, 2);
    var sum = 0.0;
    var wsum = 0.0;
    for (var ox = 0; ox < 2; ox++) {
        let wx = select(1.0 - fx, fx, ox == 1);
        for (var iy = 0; iy < 5; iy++) {
            let sy = select(wy_off[iy] * 2, wy_off[iy], is_solid);
            let q = clamp(base + vec2<i32>(ox, sy), vec2<i32>(0), ao_max);
            let val = textureLoad(ao_src, q, 0).x;
            let zq = load_z(vec2<i32>(full_px(vec2<f32>(q) + 0.5)));
            if ((zq > 0.0) != is_solid) { continue; }
            var w = wx * exp(-f32(wy_off[iy] * wy_off[iy]) * select(0.14, 0.22, is_solid));
            if (is_solid) {
                let diff = abs(ac - along_from_z(zq)) / max(ac * 0.024, 2.0);
                w *= exp(-diff * diff);
            }
            sum += val * w;
            wsum += w;
        }
    }
    let ao = sum / max(wsum, 1.0e-6);
    return vec4<f32>(0.0, 0.0, 0.0, max(ao, ink));
}

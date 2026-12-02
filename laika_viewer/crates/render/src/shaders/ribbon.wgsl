struct FrameUniform {
    view_proj: mat4x4<f32>,
    eye_rel: vec4<f32>,
    light_dir: vec4<f32>,
    viewport_px: vec4<f32>,
    section_plane: vec4<f32>,
    cplane_origin: vec4<f32>,
    cplane_x: vec4<f32>,
    cplane_y: vec4<f32>,
    clip_planes: array<vec4<f32>, 6>,
    view_flags: vec4<f32>,
    clip_opts: vec4<f32>,
};

struct InstanceRow {
    model: mat4x4<f32>,
    tint_rgba: vec4<f32>,
    flags: u32,
    entity_slot: u32,
    line_width_px: f32,
    point_size_px: f32,
    reserved: vec4<f32>,
};

@group(0) @binding(0) var<uniform> frame: FrameUniform;
@group(0) @binding(1) var<storage, read> instances: array<InstanceRow>;
@group(0) @binding(2) var<storage, read> translations: array<vec4<f32>>;
@group(1) @binding(0) var scene_depth: texture_depth_2d;

const NO_FACING: u32 = 0x80808080u;
const FILTER_REACH: f32 = 0.70711;

struct SegIn {
    @builtin(vertex_index) corner: u32,
    @location(0) p0: vec3<f32>,
    @location(1) width_px: f32,
    @location(2) p1: vec3<f32>,
    @location(3) object_row: u32,
    @location(4) color_rgba: u32,
    @location(5) head_kind: u32,
    @location(6) sub_id: u32,
    @location(7) facing_oct: u32,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_rel: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) seg_ab: vec4<f32>,
    @location(3) @interpolate(flat) flags: u32,
    @location(4) @interpolate(flat) head_tip_base: vec4<f32>,
    @location(5) @interpolate(flat) head_wing: vec2<f32>,
    @location(6) @interpolate(flat) hw_fade: vec2<f32>,
    @location(7) @interpolate(flat) end_z: vec2<f32>,
};

fn unpack_rgba8(c: u32) -> vec4<f32> {
    return vec4<f32>(f32(c & 0xffu), f32((c >> 8u) & 0xffu), f32((c >> 16u) & 0xffu), f32((c >> 24u) & 0xffu)) / 255.0;
}

fn oct16_decode(half_u32: u32) -> vec3<f32> {
    let qx = (i32(half_u32 << 24u)) >> 24; let qy = (i32((half_u32 >> 8u) << 24u)) >> 24;
    var x = clamp(f32(qx) / 127.0, -1.0, 1.0); var y = clamp(f32(qy) / 127.0, -1.0, 1.0);
    let z = 1.0 - abs(x) - abs(y);
    if (z < 0.0) { let t = -z; x += select(t, -t, x >= 0.0); y += select(t, -t, y >= 0.0); }
    return normalize(vec3<f32>(x, y, z));
}

fn face_normal(m: mat4x4<f32>, n: vec3<f32>) -> vec3<f32> {
    let c0 = m[0].xyz; let c1 = m[1].xyz; let c2 = m[2].xyz;
    let sgn = select(1.0, -1.0, dot(c0, cross(c1, c2)) < 0.0);
    let world = (cross(c1, c2) * n.x + cross(c2, c0) * n.y + cross(c0, c1) * n.z) * sgn;
    let len = length(world);
    return select(vec3<f32>(0.0, 0.0, 1.0), world / len, len > 1.0e-8);
}

fn biased_ndc_z(clip: vec4<f32>, scale: f32) -> f32 {
    if (abs(clip.w - 1.0) < 1.0e-4) { return min(clip.z + 5.0e-6 * scale, 1.0); }
    return min((clip.z / max(clip.w, 1.0e-5)) * (1.0 + 3.5e-5 * scale), 1.0);
}

// Exact unit-pixel-square projection CDF (`session_viewer` `ribbon.wgsl`: 0.00% subpixel ripple).
fn box_cdf(t: f32, hi: f32, lo: f32, m: f32, q: f32) -> f32 {
    let s = clamp(t, -hi, hi); let e = hi - abs(s);
    let tail = select(e * e / q, 1.0 - e * e / q, s > 0.0);
    return select(tail, 0.5 + s / m, abs(s) <= lo);
}

fn band_area(d: f32, hw: f32, g: vec2<f32>) -> f32 {
    let a = abs(g.x); let b = abs(g.y);
    let hi = 0.5 * (a + b); let lo = 0.5 * abs(a - b);
    let m = max(max(a, b), 1.0e-6); let q = max(2.0 * a * b, 1.0e-6);
    return box_cdf(hw - d, hi, lo, m, q) + box_cdf(hw + d, hi, lo, m, q) - 1.0;
}

fn dead_seg(flags: u32) -> VsOut {
    return VsOut(vec4<f32>(2.0, 2.0, 2.0, 1.0), vec3<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), flags, vec4<f32>(0.0), vec2<f32>(0.0), vec2<f32>(0.0), vec2<f32>(0.0));
}

@vertex
fn vs_main(s: SegIn) -> VsOut {
    let inst = instances[s.object_row];
    let style = frame.eye_rel.w;
    let surf_edge = (s.head_kind & 2u) != 0u;
    let hide_edges = surf_edge && (abs(style - 1.0) < 0.25 || frame.view_flags.z < 0.5) && abs(style - 2.0) > 0.25;
    if ((inst.flags & 4u) != 0u || hide_edges || (s.corner >= 6u && (s.head_kind & 1u) == 0u)) {
        return dead_seg(inst.flags);
    }

    let trans = translations[s.object_row].xyz;
    let w0 = (inst.model * vec4<f32>(s.p0, 1.0)).xyz + trans;
    let w1 = (inst.model * vec4<f32>(s.p1, 1.0)).xyz + trans;

    let trans_obj = ((inst.flags & 128u) != 0u && inst.reserved.x < 0.999) || frame.light_dir.w < 0.999;
    let solid_opaque = abs(style - 2.0) > 0.25 && abs(style - 4.0) > 0.25 && frame.cplane_origin.w < 0.5 && !trans_obj;
    if (solid_opaque && s.facing_oct != NO_FACING) {
        let mid_rel = 0.5 * (w0 + w1);
        let ortho_dir = vec3<f32>(frame.view_proj[0].z, frame.view_proj[1].z, frame.view_proj[2].z);
        let raw_eye = select(frame.eye_rel.xyz - mid_rel, ortho_dir, frame.clip_opts.z > 0.5);
        let to_eye = select(vec3<f32>(0.0, 0.0, 1.0), normalize(raw_eye), length(raw_eye) > 1.0e-6);
        let n0 = face_normal(inst.model, oct16_decode(s.facing_oct & 0xffffu));
        let n1 = face_normal(inst.model, oct16_decode((s.facing_oct >> 16u) & 0xffffu));
        if (dot(n0, to_eye) < -0.035 && dot(n1, to_eye) < -0.035) {
            return dead_seg(inst.flags);
        }
    }

    let c0 = frame.view_proj * vec4<f32>(w0, 1.0);
    let c1 = frame.view_proj * vec4<f32>(w1, 1.0);
    let f0 = c0.z - c0.w; let f1 = c1.z - c1.w;
    if (f0 > 0.0 && f1 > 0.0) { return dead_seg(inst.flags); }
    let t0 = select(0.0, f0 / max(f0 - f1, 1.0e-6), f0 > 0.0);
    let t1 = select(1.0, 1.0 - f1 / max(f1 - f0, 1.0e-6), f1 > 0.0);
    let e0 = mix(c0, c1, t0); let e1 = mix(c0, c1, t1);
    let cw0 = mix(w0, w1, t0); let cw1 = mix(w0, w1, t1);
    if (e0.w <= 1.0e-5 || e1.w <= 1.0e-5) { return dead_seg(inst.flags); }

    let vp = max(frame.viewport_px.xy, vec2<f32>(1.0, 1.0));
    let s0 = vec2<f32>((e0.x / e0.w * 0.5 + 0.5) * vp.x, (0.5 - e0.y / e0.w * 0.5) * vp.y);
    let s1 = vec2<f32>((e1.x / e1.w * 0.5 + 0.5) * vp.x, (0.5 - e1.y / e1.w * 0.5) * vp.y);
    let delta = s1 - s0; let seg_len = length(delta);
    let dir = select(vec2<f32>(1.0, 0.0), delta / seg_len, seg_len > 1.0e-4);
    let nrm = vec2<f32>(-dir.y, dir.x);
    let dpr = clamp(abs(frame.view_flags.z), 1.0, 4.0);
    let pen = max(s.width_px * max(inst.line_width_px, 0.5), 1.0) * dpr;
    let raw_hw = pen * 0.5; let hw = max(raw_hw, 0.5);
    let fade = select(1.0, max(raw_hw / 0.5, 0.55), raw_hw < 0.5);
    let has_head = (s.head_kind & 1u) != 0u && f1 <= 0.0 && seg_len > 2.0 * dpr;
    let head_len = select(0.0, min(max(12.0 * pen, (pen * 0.5) * 7.0), seg_len * 0.6), has_head);
    let head_half = head_len * 0.30;

    var clip: vec4<f32>; var world_p: vec3<f32>;
    var seg_ab = vec4<f32>(s0, s1);
    var tip_base = vec4<f32>(0.0); var wing_vec = vec2<f32>(0.0);
    var hw_fade = vec2<f32>(hw, fade);
    var end_z = vec2<f32>(biased_ndc_z(e0, 1.0), biased_ndc_z(e1, 1.0));
    if (s.corner < 6u) {
        let tuck = min(head_len * 0.25, 1.25 * dpr);
        let along_end = select(1.0, clamp((seg_len - head_len + tuck) / max(seg_len, 1.0e-3), 0.0, 1.0), has_head);
        let at_end1 = s.corner == 1u || s.corner == 2u || s.corner == 4u;
        let side = select(-1.0, 1.0, s.corner == 2u || s.corner == 4u || s.corner == 5u);
        let along = select(0.0, along_end, at_end1);
        let b_end = mix(s0, s1, along_end); let c_end = mix(e0, e1, along_end);
        seg_ab = vec4<f32>(s0, b_end);
        end_z = vec2<f32>(biased_ndc_z(e0, 1.0), biased_ndc_z(c_end, 1.0));
        let c_ax = select(e0, c_end, at_end1);
        world_p = mix(cw0, cw1, along);
        let end_sign = select(-1.0, 1.0, at_end1);
        let px_scr = select(s0, b_end, at_end1) + (nrm * side + dir * end_sign) * (hw + FILTER_REACH);
        let ndc = vec2<f32>(px_scr.x / vp.x * 2.0 - 1.0, 1.0 - px_scr.y / vp.y * 2.0);
        clip = vec4<f32>(ndc * c_ax.w, c_ax.z, c_ax.w);
    } else {
        if (!has_head) { return dead_seg(inst.flags); }
        hw_fade = vec2<f32>(-1.0, 1.0);
        end_z = vec2<f32>(biased_ndc_z(e1, 1.4), biased_ndc_z(e1, 1.4));
        let base_px = s1 - dir * head_len;
        tip_base = vec4<f32>(s1, base_px);
        wing_vec = nrm * head_half;
        var px_scr = s1 + dir * (3.2 * dpr);
        if (s.corner == 7u) { px_scr = base_px - dir * (1.2 * dpr) + nrm * (head_half + 1.8 * dpr); }
        else if (s.corner == 8u) { px_scr = base_px - dir * (1.2 * dpr) - nrm * (head_half + 1.8 * dpr); }
        let ndc = vec2<f32>(px_scr.x / vp.x * 2.0 - 1.0, 1.0 - px_scr.y / vp.y * 2.0);
        clip = vec4<f32>(ndc * e1.w, e1.z, e1.w);
        world_p = cw1;
    }

    var col = unpack_rgba8(s.color_rgba);
    if ((inst.flags & 512u) != 0u) { col = vec4<f32>(inst.reserved.yzw, 1.0); }
    if ((inst.flags & 1u) != 0u) { col = vec4<f32>(1.0, 1.0, 0.0, 1.0); }
    else if ((inst.flags & 2u) != 0u) { col = vec4<f32>(0.08, 0.54, 0.72, 1.0); }
    else if (abs(style - 3.0) < 0.25 && s.facing_oct != NO_FACING && (inst.flags & 512u) == 0u) {
        col = select(vec4<f32>(col.rgb, col.a * 0.28), vec4<f32>(0.0, 0.0, 0.0, 1.0), frame.clip_opts.w > 0.5);
    }
    return VsOut(clip, world_p, col, seg_ab, inst.flags, tip_base, wing_vec, hw_fade, end_z);
}

fn load_depth(q: vec2<i32>, dims: vec2<i32>) -> f32 {
    return textureLoad(scene_depth, clamp(q, vec2<i32>(0), max(dims - vec2<i32>(1), vec2<i32>(0))), 0);
}

fn axis_grad(z0: f32, z_out: f32, z_in: f32, s: i32, jump: f32) -> f32 {
    if (z_out <= 0.0 || abs(z_out - z0) >= jump) { return 0.0; }
    let df = z_out - z0;
    if (df >= 0.0) { return df * f32(s); }
    let db = z0 - z_in;
    if (z_in <= 0.0 || db >= 0.0 || abs(db) >= jump) { return 0.0; }
    return max(df, db) * f32(s);
}

fn plane_z(sample_p: vec2<f32>, centre: vec2<f32>, out_n: vec2<f32>, dims: vec2<i32>) -> f32 {
    let q = vec2<i32>(floor(sample_p));
    let z0 = load_depth(q, dims);
    if (z0 <= 0.0) { return 0.0; }
    let sx = select(-1, 1, out_n.x >= 0.0);
    let sy = select(-1, 1, out_n.y >= 0.0);
    let jump = max(z0 * 0.20, 2.0e-3);
    let gx = axis_grad(z0, load_depth(q + vec2<i32>(sx, 0), dims), load_depth(q - vec2<i32>(sx, 0), dims), sx, jump);
    let gy = axis_grad(z0, load_depth(q + vec2<i32>(0, sy), dims), load_depth(q - vec2<i32>(0, sy), dims), sy, jump);
    let d = centre - (vec2<f32>(q) + vec2<f32>(0.5));
    return z0 + gx * d.x + gy * d.y;
}

fn tri_dist_px(p: vec2<f32>, p0: vec2<f32>, p1: vec2<f32>, p2: vec2<f32>) -> f32 {
    let e0 = p1 - p0; let e1 = p2 - p1; let e2 = p0 - p2;
    let v0 = p - p0;  let v1 = p - p1;  let v2 = p - p2;
    let q0 = v0 - e0 * clamp(dot(v0, e0) / max(dot(e0, e0), 1.0e-6), 0.0, 1.0);
    let q1 = v1 - e1 * clamp(dot(v1, e1) / max(dot(e1, e1), 1.0e-6), 0.0, 1.0);
    let q2 = v2 - e2 * clamp(dot(v2, e2) / max(dot(e2, e2), 1.0e-6), 0.0, 1.0);
    let s = select(-1.0, 1.0, e0.x * e2.y - e0.y * e2.x >= 0.0);
    let d = min(min(
        vec2<f32>(dot(q0, q0), s * (v0.x * e0.y - v0.y * e0.x)),
        vec2<f32>(dot(q1, q1), s * (v1.x * e1.y - v1.y * e1.x))),
        vec2<f32>(dot(q2, q2), s * (v2.x * e2.y - v2.y * e2.x)));
    return -sqrt(d.x) * select(-1.0, 1.0, d.y >= 0.0);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if ((in.flags & 32u) == 0u) {
        let clip_cnt = min(u32(round(frame.cplane_origin.w)), 6u);
        for (var i = 0u; i < clip_cnt; i++) {
            let pl = frame.clip_planes[i];
            let rounding = 1.0e-5 * (abs(in.world_rel.x) + abs(in.world_rel.y) + abs(in.world_rel.z) + abs(pl.w));
            if (dot(pl.xyz, in.world_rel) + pl.w < -rounding) {
                discard;
            }
        }
    }
    let dims = vec2<i32>(textureDimensions(scene_depth));
    var aa = 0.0;
    if (in.hw_fade.x > 0.0) {
        let pa = in.clip_pos.xy - in.seg_ab.xy;
        let ba = in.seg_ab.zw - in.seg_ab.xy;
        let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1.0e-6), 0.0, 1.0);
        let v = pa - ba * h;
        let d = length(v);
        let g = select(vec2<f32>(1.0, 0.0), v / d, d > 1.0e-6);
        aa = clamp(band_area(d, in.hw_fade.x, g), 0.0, 1.0) * in.hw_fade.y;
        let centre = in.seg_ab.xy + ba * h;
        let z_ax = mix(in.end_z.x, in.end_z.y, h);
        let nrm = select(vec2<f32>(0.0, 1.0), normalize(vec2<f32>(-ba.y, ba.x)), dot(ba, ba) > 1.0e-6);
        let reach = 0.52 * (abs(nrm.x) + abs(nrm.y)) + 0.16;
        let z_straddle = min(plane_z(centre - nrm * reach, centre, -nrm, dims), plane_z(centre + nrm * reach, centre, nrm, dims));
        let s_off = dot(in.clip_pos.xy - centre, nrm);
        let z_wing = select(z_straddle, plane_z(in.clip_pos.xy, centre, select(-nrm, nrm, s_off >= 0.0), dims), abs(s_off) > 0.45);
        let fg_tol = max(z_ax * 2.5e-4, 2.5e-5);
        if (z_ax < z_straddle || z_wing > z_ax + fg_tol) { discard; }
    } else {
        let td = tri_dist_px(in.clip_pos.xy, in.head_tip_base.xy, in.head_tip_base.zw + in.head_wing, in.head_tip_base.zw - in.head_wing);
        aa = clamp(0.5 - td, 0.0, 1.0);
        if (in.end_z.y < load_depth(vec2<i32>(in.clip_pos.xy), dims)) { discard; }
    }
    if (aa <= 0.002) {
        discard;
    }
    return vec4<f32>(in.color.rgb, in.color.a * aa);
}

// GPU vertex-shader rational Cox-de Boor NURBS curve evaluator (`order <= 8`), composed
// after `common.wgsl` and `ribbon_aa.wgsl`.

struct GpuCurveSpan {
    prefix_segs: u32,
    seg_count: u32,
    cv_offset: u32,
    knot_offset: u32,
    t0: f32,
    t1: f32,
    width_px: f32,
    order: u32,
    object_row: u32,
    color_rgba: u32,
    head_kind: u32,
    sub_id: u32,
};

@group(1) @binding(0) var<storage, read> nurbs_cvs: array<vec4<f32>>;
@group(1) @binding(1) var<storage, read> nurbs_knots: array<f32>;
@group(1) @binding(2) var<storage, read> nurbs_curves: array<GpuCurveSpan>;
@group(2) @binding(0) var scene_depth: texture_depth_2d;
// The curve segment ids `overlay_cull.wgsl` kept, in draw order.
@group(3) @binding(8) var<storage, read> ov_visible: array<u32>;

const STROKE_ARROWHEAD: u32 = 1u;
const STROKE_SURFACE_EDGE: u32 = 2u;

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

fn dead_seg(flags: u32) -> VsOut {
    var out: VsOut;
    out.clip_pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    out.flags = flags;
    return out;
}

fn find_curve_span(seg_idx: u32) -> u32 {
    var lo = 0u;
    var hi = arrayLength(&nurbs_curves);
    while (lo + 1u < hi) {
        let mid = (lo + hi) >> 1u;
        if (seg_idx < nurbs_curves[mid - 1u].prefix_segs) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    return lo;
}

fn eval_curve_pt(sp: GpuCurveSpan, step: u32) -> vec3<f32> {
    let frac = f32(step) / f32(max(sp.seg_count, 1u));
    let t = sp.t0 + (sp.t1 - sp.t0) * frac;
    let ord = clamp(sp.order, 2u, 8u);
    let off = sp.knot_offset + ord - 2u;
    var b: array<f32, 8>;
    var left: array<f32, 8>;
    var right: array<f32, 8>;
    b[0] = 1.0;
    for (var j = 1u; j < ord; j++) {
        left[j] = t - nurbs_knots[off + 1u - j];
        right[j] = nurbs_knots[off + j] - t;
        var saved = 0.0;
        for (var r = 0u; r < j; r++) {
            let denom = right[r + 1u] + left[j - r];
            let temp = select(0.0, b[r] / denom, abs(denom) > 1.0e-20);
            b[r] = saved + right[r + 1u] * temp;
            saved = left[j - r] * temp;
        }
        b[j] = saved;
    }
    var h = vec4<f32>(0.0);
    for (var i = 0u; i < ord; i++) {
        h += b[i] * nurbs_cvs[sp.cv_offset + i];
    }
    return h.xyz / select(1.0, h.w, abs(h.w) > 1.0e-12);
}

@vertex
fn vs_main(@builtin(vertex_index) corner: u32, @builtin(instance_index) seg_idx: u32) -> VsOut {
    return curve_vertex(corner, seg_idx);
}

@vertex
fn vs_pull(@builtin(vertex_index) corner: u32, @builtin(instance_index) k: u32) -> VsOut {
    return curve_vertex(corner, ov_visible[k]);
}

fn curve_vertex(corner: u32, seg_idx: u32) -> VsOut {
    let sp_idx = find_curve_span(seg_idx);
    let sp = nurbs_curves[sp_idx];
    let inst = instances[sp.object_row];
    let style = frame.eye_rel.w;
    let surf_edge = (sp.head_kind & STROKE_SURFACE_EDGE) != 0u;
    let shaded_no_edges = abs(style - 1.0) < 0.25 || frame.view_flags.z < 0.5;
    let hide_edges = surf_edge && shaded_no_edges && abs(style - 2.0) > 0.25;
    let prev_s = select(0u, nurbs_curves[sp_idx - 1u].prefix_segs, sp_idx > 0u);
    let local_s = seg_idx - prev_s;
    let is_last_seg = (local_s + 1u == sp.seg_count) && ((sp.head_kind & STROKE_ARROWHEAD) != 0u);
    if ((inst.flags & FLAG_HIDDEN) != 0u || hide_edges || (corner >= 6u && !is_last_seg)) {
        return dead_seg(inst.flags);
    }

    let p0 = eval_curve_pt(sp, local_s);
    let p1 = eval_curve_pt(sp, local_s + 1u);
    let trans = translations[sp.object_row].xyz;
    let w0 = (inst.model * vec4<f32>(p0, 1.0)).xyz + trans;
    let w1 = (inst.model * vec4<f32>(p1, 1.0)).xyz + trans;
    let c0 = frame.view_proj * vec4<f32>(w0, 1.0);
    let c1 = frame.view_proj * vec4<f32>(w1, 1.0);
    let f0 = c0.z - c0.w;
    let f1 = c1.z - c1.w;
    if (f0 > 0.0 && f1 > 0.0) {
        return dead_seg(inst.flags);
    }
    let t0 = select(0.0, f0 / max(f0 - f1, 1.0e-6), f0 > 0.0);
    let t1 = select(1.0, 1.0 - f1 / max(f1 - f0, 1.0e-6), f1 > 0.0);
    let e0 = mix(c0, c1, t0);
    let e1 = mix(c0, c1, t1);
    let cw0 = mix(w0, w1, t0);
    let cw1 = mix(w0, w1, t1);
    if (e0.w <= 1.0e-5 || e1.w <= 1.0e-5) {
        return dead_seg(inst.flags);
    }

    let vp = max(frame.viewport_px.xy, vec2<f32>(1.0, 1.0));
    let s0 = vec2<f32>((e0.x / e0.w * 0.5 + 0.5) * vp.x, (0.5 - e0.y / e0.w * 0.5) * vp.y);
    let s1 = vec2<f32>((e1.x / e1.w * 0.5 + 0.5) * vp.x, (0.5 - e1.y / e1.w * 0.5) * vp.y);
    let delta = s1 - s0;
    let seg_len = length(delta);
    let dir = select(vec2<f32>(1.0, 0.0), delta / seg_len, seg_len > 1.0e-4);
    let nrm = vec2<f32>(-dir.y, dir.x);
    let dpr = clamp(abs(frame.view_flags.z), 1.0, 4.0);
    let pen = max(sp.width_px * max(inst.line_width_px, 0.5), 1.0) * dpr;
    let raw_hw = pen * 0.5;
    let hw = max(raw_hw, 0.5);
    let fade = select(1.0, max(raw_hw / 0.5, 0.55), raw_hw < 0.5);
    let has_head = is_last_seg && f1 <= 0.0 && seg_len > 2.0 * dpr;
    let head_len = select(0.0, min(max(12.0 * pen, raw_hw * 7.0), seg_len * 0.6), has_head);
    let head_half = head_len * 0.30;

    var clip: vec4<f32>;
    var world_p: vec3<f32>;
    var seg_ab = vec4<f32>(s0, s1);
    var tip_base = vec4<f32>(0.0);
    var wing_vec = vec2<f32>(0.0);
    var hw_fade = vec2<f32>(hw, fade);
    var end_z = vec2<f32>(biased_ndc_z(e0, 1.0), biased_ndc_z(e1, 1.0));
    if (corner < 6u) {
        let tuck = min(head_len * 0.25, 1.25 * dpr);
        let trimmed = clamp((seg_len - head_len + tuck) / max(seg_len, 1.0e-3), 0.0, 1.0);
        let along_end = select(1.0, trimmed, has_head);
        let at_end1 = corner == 1u || corner == 2u || corner == 4u;
        let side = select(-1.0, 1.0, corner == 2u || corner == 4u || corner == 5u);
        let along = select(0.0, along_end, at_end1);
        let b_end = mix(s0, s1, along_end);
        let c_end = mix(e0, e1, along_end);
        seg_ab = vec4<f32>(s0, b_end);
        end_z = vec2<f32>(biased_ndc_z(e0, 1.0), biased_ndc_z(c_end, 1.0));
        let c_ax = select(e0, c_end, at_end1);
        world_p = mix(cw0, cw1, along);
        let end_sign = select(-1.0, 1.0, at_end1);
        let px_scr = select(s0, b_end, at_end1) + (nrm * side + dir * end_sign) * (hw + FILTER_REACH);
        let ndc = vec2<f32>(px_scr.x / vp.x * 2.0 - 1.0, 1.0 - px_scr.y / vp.y * 2.0);
        clip = vec4<f32>(ndc * c_ax.w, c_ax.z, c_ax.w);
    } else {
        if (!has_head) {
            return dead_seg(inst.flags);
        }
        hw_fade = vec2<f32>(-1.0, 1.0);
        end_z = vec2<f32>(biased_ndc_z(e1, 1.4), biased_ndc_z(e1, 1.4));
        let base_px = s1 - dir * head_len;
        tip_base = vec4<f32>(s1, base_px);
        wing_vec = nrm * head_half;
        var px_scr = s1 + dir * (3.2 * dpr);
        if (corner == 7u) {
            px_scr = base_px - dir * (1.2 * dpr) + nrm * (head_half + 1.8 * dpr);
        } else if (corner == 8u) {
            px_scr = base_px - dir * (1.2 * dpr) - nrm * (head_half + 1.8 * dpr);
        }
        let ndc = vec2<f32>(px_scr.x / vp.x * 2.0 - 1.0, 1.0 - px_scr.y / vp.y * 2.0);
        clip = vec4<f32>(ndc * e1.w, e1.z, e1.w);
        world_p = cw1;
    }

    var col = unpack_rgba8(sp.color_rgba);
    if ((inst.flags & FLAG_EDGE_OVERRIDE) != 0u) {
        col = vec4<f32>(inst.reserved.yzw, 1.0);
    }
    if ((inst.flags & FLAG_SELECTED) != 0u) {
        col = vec4<f32>(1.0, 1.0, 0.0, 1.0);
    } else if ((inst.flags & FLAG_HOVERED) != 0u) {
        col = vec4<f32>(0.08, 0.54, 0.72, 1.0);
    }
    return VsOut(clip, world_p, col, seg_ab, inst.flags, tip_base, wing_vec, hw_fade, end_z);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if (!clip_planes_ok(in.world_rel)) {
        discard;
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
        let z_neg = plane_z(scene_depth, centre - nrm * reach, centre, -nrm, dims);
        let z_pos = plane_z(scene_depth, centre + nrm * reach, centre, nrm, dims);
        let z_straddle = min(z_neg, z_pos);
        let s_off = dot(in.clip_pos.xy - centre, nrm);
        let out_n = select(-nrm, nrm, s_off >= 0.0);
        let z_wing = select(z_straddle, plane_z(scene_depth, in.clip_pos.xy, centre, out_n, dims), abs(s_off) > 0.45);
        let fg_tol = max(z_ax * 2.5e-4, 2.5e-5);
        let covered = covered_beside(z_ax, z_neg, z_pos);
        if (z_ax < z_straddle || z_wing > z_ax + fg_tol || covered) {
            discard;
        }
    } else {
        let td = tri_dist_px(
            in.clip_pos.xy,
            in.head_tip_base.xy,
            in.head_tip_base.zw + in.head_wing,
            in.head_tip_base.zw - in.head_wing,
        );
        aa = clamp(0.5 - td, 0.0, 1.0);
        if (in.end_z.y < load_depth_px(scene_depth, vec2<i32>(in.clip_pos.xy), dims)) {
            discard;
        }
    }
    if (aa <= 0.002) {
        discard;
    }
    return vec4<f32>(in.color.rgb, in.color.a * aa);
}

// GPU ID picking (`Rg32Uint`) for shader-subdivided NURBS surfaces (`vs_pick_surf`)
// and NURBS curves (`vs_pick_curve`) rendered into the cropped `19x19` pick target.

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

struct GpuSurfaceSpan {
    prefix_quads: u32,
    steps_u: u32,
    steps_v: u32,
    cv_offset: u32,
    cv_stride_u: u32,
    knot_u_offset: u32,
    knot_v_offset: u32,
    orders: u32,
    u0: f32,
    u1: f32,
    v0: f32,
    v1: f32,
    object_row: u32,
    color_rgba: u32,
    sub_id: u32,
    flags: u32,
};

@group(0) @binding(0) var<uniform> frame: FrameUniform;
@group(0) @binding(1) var<storage, read> instances: array<InstanceRow>;
@group(0) @binding(2) var<storage, read> translations: array<vec4<f32>>;

@group(1) @binding(0) var<storage, read> nurbs_cvs: array<vec4<f32>>;
@group(1) @binding(1) var<storage, read> nurbs_knots: array<f32>;
@group(1) @binding(2) var<storage, read> nurbs_curves: array<GpuCurveSpan>;
@group(1) @binding(3) var<storage, read> nurbs_surfaces: array<GpuSurfaceSpan>;

@group(2) @binding(0) var<uniform> pick_crop: vec4<f32>;

const CLIP_SLACK: f32 = 7.62939453125e-6;

struct PickOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_rel: vec3<f32>,
    @location(1) @interpolate(flat) slot: u32,
    @location(2) @interpolate(flat) sub_id: u32,
    @location(3) @interpolate(flat) flags: u32,
};

fn culled_pick(flags: u32) -> PickOut {
    return PickOut(vec4<f32>(2.0, 2.0, 2.0, 1.0), vec3<f32>(0.0), 0u, 0u, flags);
}

fn crop_clip(c: vec4<f32>) -> vec4<f32> {
    let vp = max(frame.viewport_px.xy, vec2<f32>(1.0, 1.0));
    let w = max(pick_crop.z, 1.0);
    let h = max(pick_crop.w, 1.0);
    let cx = (vp.x / w) * c.x + ((vp.x - 2.0 * pick_crop.x - w) / w) * c.w;
    let cy = (vp.y / h) * c.y + ((2.0 * pick_crop.y + h - vp.y) / h) * c.w;
    return vec4<f32>(cx, cy, c.z, c.w);
}

fn cox_basis(knot_off: u32, order: u32, t: f32) -> array<f32, 8> {
    var b: array<f32, 8>;
    var left: array<f32, 8>;
    var right: array<f32, 8>;
    let ord = clamp(order, 2u, 8u);
    let off = knot_off + ord - 2u;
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
    return b;
}

@vertex
fn vs_pick_surf(@builtin(vertex_index) corner: u32, @builtin(instance_index) quad_idx: u32) -> PickOut {
    var lo = 0u;
    var hi = arrayLength(&nurbs_surfaces);
    while (lo + 1u < hi) {
        let mid = (lo + hi) >> 1u;
        if (quad_idx < nurbs_surfaces[mid - 1u].prefix_quads) { hi = mid; } else { lo = mid; }
    }
    let sp = nurbs_surfaces[lo];
    let inst = instances[sp.object_row];
    if ((inst.flags & 44u) != 0u || corner >= 6u) {
        return culled_pick(inst.flags);
    }
    let prev_q = select(0u, nurbs_surfaces[lo - 1u].prefix_quads, lo > 0u);
    let local_q = quad_idx - prev_q;
    let nv = max(sp.steps_v, 1u);
    let iu_b = local_q / nv;
    let iv_b = local_q - iu_b * nv;
    let du_c = array<u32, 6>(0u, 1u, 1u, 0u, 1u, 0u);
    let dv_c = array<u32, 6>(0u, 0u, 1u, 0u, 1u, 1u);
    let u = sp.u0 + (sp.u1 - sp.u0) * (f32(iu_b + du_c[corner]) / f32(max(sp.steps_u, 1u)));
    let v = sp.v0 + (sp.v1 - sp.v0) * (f32(iv_b + dv_c[corner]) / f32(nv));
    let ou = clamp(sp.orders & 0xffffu, 2u, 8u);
    let ov = clamp(sp.orders >> 16u, 2u, 8u);
    let bu = cox_basis(sp.knot_u_offset, ou, u);
    let bv = cox_basis(sp.knot_v_offset, ov, v);
    var s = vec4<f32>(0.0);
    for (var i = 0u; i < ou; i++) {
        let row = sp.cv_offset + i * sp.cv_stride_u;
        for (var j = 0u; j < ov; j++) {
            s += (bu[i] * bv[j]) * nurbs_cvs[row + j];
        }
    }
    let pos = s.xyz / select(1.0, s.w, abs(s.w) > 1.0e-12);
    let world_rel = (inst.model * vec4<f32>(pos, 1.0)).xyz + translations[sp.object_row].xyz;
    let clip = crop_clip(frame.view_proj * vec4<f32>(world_rel, 1.0));
    return PickOut(clip, world_rel, inst.entity_slot, sp.sub_id, inst.flags);
}

fn eval_curve_pt(sp: GpuCurveSpan, step: u32) -> vec3<f32> {
    let t = sp.t0 + (sp.t1 - sp.t0) * (f32(step) / f32(max(sp.seg_count, 1u)));
    let ord = clamp(sp.order, 2u, 8u);
    let b = cox_basis(sp.knot_offset, ord, t);
    var h = vec4<f32>(0.0);
    for (var i = 0u; i < ord; i++) {
        h += b[i] * nurbs_cvs[sp.cv_offset + i];
    }
    return h.xyz / select(1.0, h.w, abs(h.w) > 1.0e-12);
}

@vertex
fn vs_pick_curve(@builtin(vertex_index) corner: u32, @builtin(instance_index) seg_idx: u32) -> PickOut {
    var lo = 0u;
    var hi = arrayLength(&nurbs_curves);
    while (lo + 1u < hi) {
        let mid = (lo + hi) >> 1u;
        if (seg_idx < nurbs_curves[mid - 1u].prefix_segs) { hi = mid; } else { lo = mid; }
    }
    let sp = nurbs_curves[lo];
    let inst = instances[sp.object_row];
    if ((inst.flags & 4u) != 0u || corner >= 6u) {
        return culled_pick(inst.flags);
    }
    let prev_s = select(0u, nurbs_curves[lo - 1u].prefix_segs, lo > 0u);
    let local_s = seg_idx - prev_s;
    let trans = translations[sp.object_row].xyz;
    let w0 = (inst.model * vec4<f32>(eval_curve_pt(sp, local_s), 1.0)).xyz + trans;
    let w1 = (inst.model * vec4<f32>(eval_curve_pt(sp, local_s + 1u), 1.0)).xyz + trans;
    let c0 = frame.view_proj * vec4<f32>(w0, 1.0);
    let c1 = frame.view_proj * vec4<f32>(w1, 1.0);
    let vp = max(frame.viewport_px.xy, vec2<f32>(1.0, 1.0));
    let s0 = (c0.xy / max(c0.w, 1.0e-4)) * 0.5 * vp;
    let s1 = (c1.xy / max(c1.w, 1.0e-4)) * 0.5 * vp;
    let d = s1 - s0;
    let dir = select(vec2<f32>(1.0, 0.0), d / max(length(d), 1.0e-3), length(d) > 1.0e-3);
    let nrm = vec2<f32>(-dir.y, dir.x);
    let dpr = clamp(abs(frame.view_flags.z), 1.0, 4.0);
    let pick_half_w = max(sp.width_px, 4.0) * dpr;
    let along = select(0.0, 1.0, corner == 1u || corner == 2u || corner == 4u);
    let side = select(-1.0, 1.0, corner == 2u || corner == 4u || corner == 5u);
    let clip = mix(c0, c1, along);
    let px_off = nrm * (side * pick_half_w);
    let z_b = select(min(clip.z * 1.0008, clip.w), min(clip.z + 6.0e-5, 1.0), abs(clip.w - 1.0) < 1.0e-4);
    let full_clip = vec4<f32>(clip.xy + (px_off / (0.5 * vp)) * clip.w, z_b, clip.w);
    return PickOut(crop_clip(full_clip), mix(w0, w1, along), inst.entity_slot, sp.sub_id | 0x80000000u, inst.flags);
}

@fragment
fn fs_pick(in: PickOut) -> @location(0) vec2<u32> {
    if ((in.flags & 32u) == 0u) {
        let clip_cnt = min(u32(round(frame.cplane_origin.w)), 6u);
        for (var i = 0u; i < clip_cnt; i++) {
            let pl = frame.clip_planes[i];
            let slack = CLIP_SLACK * (abs(in.world_rel.x) + abs(in.world_rel.y) + abs(in.world_rel.z) + abs(pl.w));
            if (dot(pl.xyz, in.world_rel) + pl.w - slack < 0.0) { discard; }
        }
    }
    return vec2<u32>(in.slot, in.sub_id);
}

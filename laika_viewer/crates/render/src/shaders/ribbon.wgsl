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

const NO_FACING: u32 = 0x80808080u;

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
    @location(2) edge_dist: f32,
    @location(3) @interpolate(flat) flags: u32,
    @location(4) @interpolate(flat) head_tip_base: vec4<f32>,
    @location(5) @interpolate(flat) head_wing: vec2<f32>,
};

fn unpack_rgba8(c: u32) -> vec4<f32> {
    return vec4<f32>(
        f32(c & 0xffu) / 255.0,
        f32((c >> 8u) & 0xffu) / 255.0,
        f32((c >> 16u) & 0xffu) / 255.0,
        f32((c >> 24u) & 0xffu) / 255.0,
    );
}

fn oct16_decode(half_u32: u32) -> vec3<f32> {
    let qx = (i32(half_u32 << 24u)) >> 24;
    let qy = (i32((half_u32 >> 8u) << 24u)) >> 24;
    var x = clamp(f32(qx) / 127.0, -1.0, 1.0);
    var y = clamp(f32(qy) / 127.0, -1.0, 1.0);
    let z = 1.0 - abs(x) - abs(y);
    if (z < 0.0) {
        let t = -z;
        x = x + select(t, -t, x >= 0.0);
        y = y + select(t, -t, y >= 0.0);
    }
    return normalize(vec3<f32>(x, y, z));
}

fn cofactor_normal(m: mat4x4<f32>, n: vec3<f32>) -> vec3<f32> {
    let c0 = m[0].xyz;
    let c1 = m[1].xyz;
    let c2 = m[2].xyz;
    let world = cross(c1, c2) * n.x + cross(c2, c0) * n.y + cross(c0, c1) * n.z;
    let len = length(world);
    return select(vec3<f32>(0.0, 0.0, 1.0), world / len, len > 1.0e-8);
}

fn bias_reverse_z(clip: vec4<f32>, scale: f32) -> f32 {
    if (abs(clip.w - 1.0) < 1.0e-4) {
        return min(clip.z + 3.5e-5 * scale, 1.0);
    }
    return min(clip.z * (1.0 + 4.0e-4 * scale), clip.w);
}

fn dead_seg(flags: u32) -> VsOut {
    return VsOut(vec4<f32>(2.0, 2.0, 2.0, 1.0), vec3<f32>(0.0), vec4<f32>(0.0), 0.0, flags, vec4<f32>(0.0), vec2<f32>(0.0));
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
        let to_eye = frame.eye_rel.xyz - mid_rel;
        let n0 = cofactor_normal(inst.model, oct16_decode(s.facing_oct & 0xffffu));
        let n1 = cofactor_normal(inst.model, oct16_decode((s.facing_oct >> 16u) & 0xffffu));
        if (dot(n0, to_eye) <= 0.0 && dot(n1, to_eye) <= 0.0) {
            return dead_seg(inst.flags);
        }
    }

    let c0 = frame.view_proj * vec4<f32>(w0, 1.0);
    let c1 = frame.view_proj * vec4<f32>(w1, 1.0);
    if (c0.w <= 1.0e-5 || c1.w <= 1.0e-5) {
        return dead_seg(inst.flags);
    }

    let vp = max(frame.viewport_px.xy, vec2<f32>(1.0, 1.0));
    let s0 = vec2<f32>((c0.x / c0.w * 0.5 + 0.5) * vp.x, (0.5 - c0.y / c0.w * 0.5) * vp.y);
    let s1 = vec2<f32>((c1.x / c1.w * 0.5 + 0.5) * vp.x, (0.5 - c1.y / c1.w * 0.5) * vp.y);
    let delta = s1 - s0;
    let seg_len = length(delta);
    let dir = select(vec2<f32>(1.0, 0.0), delta / seg_len, seg_len > 1.0e-3);
    let nrm = vec2<f32>(-dir.y, dir.x);
    let pen = max(s.width_px * max(inst.line_width_px, 0.5), 1.0);
    let half_w = max(pen * 0.5 + 0.55, 0.85);
    let has_head = (s.head_kind & 1u) != 0u && seg_len > 2.0;
    let head_len = select(0.0, min(max(12.0 * pen, (pen * 0.5) * 7.0), seg_len * 0.6), has_head);
    let head_half = head_len * 0.30;

    var clip: vec4<f32>;
    var world_p: vec3<f32>;
    var dist = 0.0;
    var tip_base = vec4<f32>(0.0);
    var wing_vec = vec2<f32>(0.0);
    if (s.corner < 6u) {
        let tuck = min(head_len * 0.25, 1.25);
        let along_end = select(1.0, clamp((seg_len - head_len + tuck) / max(seg_len, 1.0e-3), 0.0, 1.0), has_head);
        var along = 0.0;
        var side = -1.0;
        switch (s.corner) {
            case 0u: { along = 0.0;       side = -1.0; }
            case 1u: { along = along_end; side = -1.0; }
            case 2u: { along = along_end; side =  1.0; }
            case 3u: { along = 0.0;       side = -1.0; }
            case 4u: { along = along_end; side =  1.0; }
            default: { along = 0.0;       side =  1.0; }
        }
        clip = mix(c0, c1, along);
        world_p = mix(w0, w1, along);
        let px_scr = mix(s0, s1, along) + nrm * (side * half_w);
        let ndc = vec2<f32>(px_scr.x / vp.x * 2.0 - 1.0, 1.0 - px_scr.y / vp.y * 2.0);
        clip = vec4<f32>(ndc * clip.w, bias_reverse_z(clip, 1.0), clip.w);
        dist = side;
    } else {
        if (!has_head) {
            return dead_seg(inst.flags);
        }
        let base_px = s1 - dir * head_len;
        tip_base = vec4<f32>(s1, base_px);
        wing_vec = nrm * head_half;
        var px_scr = s1 + dir * 3.2;
        if (s.corner == 7u) {
            px_scr = base_px - dir * 1.2 + nrm * (head_half + 1.8);
        } else if (s.corner == 8u) {
            px_scr = base_px - dir * 1.2 - nrm * (head_half + 1.8);
        }
        let ndc = vec2<f32>(px_scr.x / vp.x * 2.0 - 1.0, 1.0 - px_scr.y / vp.y * 2.0);
        clip = vec4<f32>(ndc * c1.w, bias_reverse_z(c1, 1.4), c1.w);
        world_p = w1;
    }

    var col = unpack_rgba8(s.color_rgba);
    if ((inst.flags & 512u) != 0u) {
        col = vec4<f32>(inst.reserved.yzw, 1.0);
    }
    if ((inst.flags & 1u) != 0u) {
        col = vec4<f32>(1.0, 1.0, 0.0, 1.0);
    } else if ((inst.flags & 2u) != 0u) {
        col = vec4<f32>(0.08, 0.54, 0.72, 1.0);
    } else if (abs(style - 3.0) < 0.25 && s.facing_oct != NO_FACING && (inst.flags & 512u) == 0u) {
        col = select(vec4<f32>(col.rgb, col.a * 0.28), vec4<f32>(0.0, 0.0, 0.0, 1.0), frame.clip_opts.w > 0.5);
    }
    return VsOut(clip, world_p, col, dist, inst.flags, tip_base, wing_vec);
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
    var aa = 1.0 - smoothstep(0.66, 1.0, abs(in.edge_dist));
    if (dot(in.head_wing, in.head_wing) > 1.0e-6) {
        let td = tri_dist_px(in.clip_pos.xy, in.head_tip_base.xy, in.head_tip_base.zw + in.head_wing, in.head_tip_base.zw - in.head_wing);
        aa = clamp(0.5 - td, 0.0, 1.0);
        if (aa <= 0.002) {
            discard;
        }
    }
    return vec4<f32>(in.color.rgb, in.color.a * aa);
}

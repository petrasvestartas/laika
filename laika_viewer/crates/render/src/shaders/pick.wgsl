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
@group(1) @binding(0) var<uniform> pick_crop: vec4<f32>;

const CLIP_SLACK: f32 = 7.62939453125e-6;

struct MeshPickIn {
    @builtin(vertex_index) vert_id: u32,
    @location(0) pos: vec3<f32>,
    @location(1) normal_oct: u32,
    @location(2) color_rgba: u32,
    @location(3) object_row: u32,
};

struct PickOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_rel: vec3<f32>,
    @location(1) @interpolate(flat) slot: u32,
    @location(2) @interpolate(flat) sub_id: u32,
    @location(3) @interpolate(flat) flags: u32,
    @location(4) uv: vec2<f32>,
    @location(5) @interpolate(flat) center: vec2<i32>,
    @location(6) @interpolate(flat) rr: f32,
};

fn culled_pick(flags: u32) -> PickOut {
    var out: PickOut;
    out.clip_pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    out.flags = flags;
    out.rr = -1.0;
    return out;
}

fn crop_clip(c: vec4<f32>) -> vec4<f32> {
    let vp = max(frame.viewport_px.xy, vec2<f32>(1.0, 1.0));
    let w = max(pick_crop.z, 1.0);
    let h = max(pick_crop.w, 1.0);
    let cx = (vp.x / w) * c.x + ((vp.x - 2.0 * pick_crop.x - w) / w) * c.w;
    let cy = (vp.y / h) * c.y + ((2.0 * pick_crop.y + h - vp.y) / h) * c.w;
    return vec4<f32>(cx, cy, c.z, c.w);
}

fn is_clipped(flags: u32, w: vec3<f32>) -> bool {
    if ((flags & 32u) != 0u) {
        return false;
    }
    let clip_cnt = min(u32(round(frame.cplane_origin.w)), 6u);
    for (var i = 0u; i < clip_cnt; i++) {
        let pl = frame.clip_planes[i];
        let slack = CLIP_SLACK * (abs(w.x) + abs(w.y) + abs(w.z) + abs(pl.w));
        if (dot(pl.xyz, w) + pl.w - slack < 0.0) {
            return true;
        }
    }
    return false;
}

@vertex
fn vs_mesh(v: MeshPickIn) -> PickOut {
    let inst = instances[v.object_row];
    if ((inst.flags & 44u) != 0u) {
        return culled_pick(inst.flags);
    }
    var out: PickOut;
    let world_rel = (inst.model * vec4<f32>(v.pos, 1.0)).xyz + translations[v.object_row].xyz;
    out.clip_pos = crop_clip(frame.view_proj * vec4<f32>(world_rel, 1.0));
    out.world_rel = world_rel;
    out.slot = inst.entity_slot;
    out.sub_id = v.vert_id / 3u;
    out.flags = inst.flags;
    out.uv = vec2<f32>(0.0);
    out.center = vec2<i32>(0);
    out.rr = -1.0;
    return out;
}

struct SegPickIn {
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

@vertex
fn vs_stroke(s: SegPickIn) -> PickOut {
    let inst = instances[s.object_row];
    if ((inst.flags & 4u) != 0u || s.corner >= 6u) {
        return culled_pick(inst.flags);
    }
    var out: PickOut;
    let trans = translations[s.object_row].xyz;
    let w0 = (inst.model * vec4<f32>(s.p0, 1.0)).xyz + trans;
    let w1 = (inst.model * vec4<f32>(s.p1, 1.0)).xyz + trans;
    let c0 = frame.view_proj * vec4<f32>(w0, 1.0);
    let c1 = frame.view_proj * vec4<f32>(w1, 1.0);
    let vp = max(frame.viewport_px.xy, vec2<f32>(1.0, 1.0));
    let s0 = (c0.xy / max(c0.w, 1.0e-4)) * 0.5 * vp;
    let s1 = (c1.xy / max(c1.w, 1.0e-4)) * 0.5 * vp;
    let d = s1 - s0;
    let dir = select(vec2<f32>(1.0, 0.0), d / max(length(d), 1.0e-3), length(d) > 1.0e-3);
    let nrm = vec2<f32>(-dir.y, dir.x);
    let dpr = clamp(abs(frame.view_flags.z), 1.0, 4.0);
    let pick_half_w = max(s.width_px, 4.0) * dpr;
    let along = select(0.0, 1.0, s.corner == 1u || s.corner == 2u || s.corner == 4u);
    let side = select(-1.0, 1.0, s.corner == 2u || s.corner == 4u || s.corner == 5u);
    let clip = mix(c0, c1, along);
    let px_off = nrm * (side * pick_half_w);
    let z_biased = select(min(clip.z * 1.0008, clip.w), min(clip.z + 6.0e-5, 1.0), abs(clip.w - 1.0) < 1.0e-4);
    out.clip_pos = crop_clip(vec4<f32>(clip.xy + (px_off / (0.5 * vp)) * clip.w, z_biased, clip.w));
    out.world_rel = mix(w0, w1, along);
    out.slot = inst.entity_slot;
    out.sub_id = s.sub_id | 0x80000000u;
    out.flags = inst.flags;
    out.uv = vec2<f32>(0.0);
    out.center = vec2<i32>(0);
    out.rr = -1.0;
    return out;
}

struct DotPickIn {
    @builtin(vertex_index) corner: u32,
    @location(0) pos: vec3<f32>,
    @location(1) radius_px: f32,
    @location(2) color_rgba: u32,
    @location(3) normal_oct: u32,
    @location(4) object_row: u32,
    @location(5) sub_id: u32,
};

@vertex
fn vs_point(d: DotPickIn) -> PickOut {
    let inst = instances[d.object_row];
    if ((inst.flags & 4u) != 0u || d.corner >= 4u) {
        return culled_pick(inst.flags);
    }
    let world_rel = (inst.model * vec4<f32>(d.pos, 1.0)).xyz + translations[d.object_row].xyz;
    if (is_clipped(inst.flags, world_rel)) {
        return culled_pick(inst.flags);
    }
    let c = frame.view_proj * vec4<f32>(world_rel, 1.0);
    if (c.w <= 1.0e-5) {
        return culled_pick(inst.flags);
    }
    let ndc = c.xyz / c.w;
    if (ndc.z <= 0.0 || ndc.z > 1.0) {
        return culled_pick(inst.flags);
    }
    let vp = max(frame.viewport_px.xy, vec2<f32>(1.0, 1.0));
    var out: PickOut;
    out.world_rel = world_rel;
    out.slot = inst.entity_slot;
    out.sub_id = d.sub_id;
    out.flags = inst.flags;

    if (d.radius_px < 0.0) {
        let base_px = select(max(inst.point_size_px, 0.25), 3.0, abs(inst.point_size_px - 1.0) < 1.0e-3);
        let eff_px = base_px * max(frame.view_flags.w, 0.25);
        let r_min = max(0.5 * eff_px, 0.5);
        let mscale = max(length(inst.model[0].xyz), 1.0e-5);
        let world_r = (-d.radius_px) * mscale * (eff_px / 6.0);
        let proj_y = length(vec3<f32>(frame.view_proj[0].y, frame.view_proj[1].y, frame.view_proj[2].y));
        let rad = clamp(world_r * proj_y * (0.5 * vp.y) / max(c.w, 1.0e-5), r_min, 8.0);
        let sx = (ndc.x * 0.5 + 0.5) * vp.x;
        let sy = (0.5 - ndc.y * 0.5) * vp.y;
        if (sx < -rad || sy < -rad || sx >= vp.x + rad || sy >= vp.y + rad) {
            return culled_pick(inst.flags);
        }
        let px_i = vec2<i32>(i32(sx), i32(sy));
        let ir = i32(ceil(rad - 0.5));
        let corner_rr = 2.0 * f32(ir * ir) - 0.001;
        let lo = vec2<f32>(f32(px_i.x - ir), f32(px_i.y - ir));
        let hi = vec2<f32>(f32(px_i.x + ir + 1), f32(px_i.y + ir + 1));
        let right = (d.corner & 1u) != 0u;
        let bottom = (d.corner & 2u) != 0u;
        let p = vec2<f32>(select(lo.x, hi.x, right), select(lo.y, hi.y, bottom));
        out.clip_pos = crop_clip(vec4<f32>(p.x / vp.x * 2.0 - 1.0, 1.0 - p.y / vp.y * 2.0, ndc.z, 1.0));
        out.uv = vec2<f32>(0.0);
        out.center = px_i;
        out.rr = select(rad * rad, min(rad * rad, corner_rr), ir >= 1);
    } else {
        let qx = select(-1.0, 1.0, (d.corner & 1u) != 0u);
        let qy = select(-1.0, 1.0, (d.corner & 2u) != 0u);
        let quad = vec2<f32>(qx, qy);
        let dpr = clamp(abs(frame.view_flags.z), 1.0, 4.0);
        let rad = max(d.radius_px * max(frame.view_flags.w, 0.25), 4.5) * dpr;
        let z_biased = select(min(c.z * 1.0008, c.w), min(c.z + 6.0e-5, 1.0), abs(c.w - 1.0) < 1.0e-4);
        out.clip_pos = crop_clip(vec4<f32>(c.xy + (quad * rad / (0.5 * vp)) * c.w, z_biased, c.w));
        out.uv = quad;
        out.center = vec2<i32>(0);
        out.rr = -1.0;
    }
    return out;
}

@fragment
fn fs_pick(in: PickOut) -> @location(0) vec2<u32> {
    if (in.rr >= 0.0) {
        let q = vec2<i32>(floor(in.clip_pos.xy + pick_crop.xy));
        let dd = q - in.center;
        if (f32(dd.x * dd.x + dd.y * dd.y) > in.rr) {
            discard;
        }
    } else if (length(in.uv) > 1.0) {
        discard;
    }
    if (is_clipped(in.flags, in.world_rel)) {
        discard;
    }
    return vec2<u32>(in.slot, in.sub_id);
}

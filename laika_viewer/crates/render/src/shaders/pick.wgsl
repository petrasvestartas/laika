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
};

@vertex
fn vs_mesh(v: MeshPickIn) -> PickOut {
    let inst = instances[v.object_row];
    var out: PickOut;
    if ((inst.flags & 44u) != 0u) {
        out.clip_pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.world_rel = vec3<f32>(0.0);
        out.slot = 0u;
        out.sub_id = 0u;
        out.flags = inst.flags;
        return out;
    }
    let world_rel = (inst.model * vec4<f32>(v.pos, 1.0)).xyz + translations[v.object_row].xyz;
    out.clip_pos = frame.view_proj * vec4<f32>(world_rel, 1.0);
    out.world_rel = world_rel;
    out.slot = inst.entity_slot;
    out.sub_id = v.vert_id / 3u;
    out.flags = inst.flags;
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
    var out: PickOut;
    if ((inst.flags & 4u) != 0u || s.corner >= 6u) {
        out.clip_pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.world_rel = vec3<f32>(0.0);
        out.slot = 0u;
        out.sub_id = 0u;
        out.flags = inst.flags;
        return out;
    }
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
    let pick_half_w = max(s.width_px, 4.0);
    var along = 0.0;
    var side = -1.0;
    switch (s.corner) {
        case 0u: { along = 0.0; side = -1.0; }
        case 1u: { along = 1.0; side = -1.0; }
        case 2u: { along = 1.0; side =  1.0; }
        case 3u: { along = 0.0; side = -1.0; }
        case 4u: { along = 1.0; side =  1.0; }
        default: { along = 0.0; side =  1.0; }
    }
    let clip = mix(c0, c1, along);
    let px_off = nrm * (side * pick_half_w);
    let z_biased = select(min(clip.z * 1.0008, clip.w), min(clip.z + 6.0e-5, 1.0), abs(clip.w - 1.0) < 1.0e-4);
    out.clip_pos = vec4<f32>(clip.xy + (px_off / (0.5 * vp)) * clip.w, z_biased, clip.w);
    out.world_rel = mix(w0, w1, along);
    out.slot = inst.entity_slot;
    out.sub_id = s.sub_id | 0x80000000u;
    out.flags = inst.flags;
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
    var out: PickOut;
    if ((inst.flags & 4u) != 0u || d.corner >= 6u) {
        out.clip_pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.world_rel = vec3<f32>(0.0);
        out.slot = 0u;
        out.sub_id = 0u;
        out.flags = inst.flags;
        return out;
    }
    let world_rel = (inst.model * vec4<f32>(d.pos, 1.0)).xyz + translations[d.object_row].xyz;
    let c = frame.view_proj * vec4<f32>(world_rel, 1.0);
    var quad = vec2<f32>(-1.0, -1.0);
    switch (d.corner) {
        case 0u: { quad = vec2<f32>(-1.0, -1.0); }
        case 1u: { quad = vec2<f32>( 1.0, -1.0); }
        case 2u: { quad = vec2<f32>( 1.0,  1.0); }
        case 3u: { quad = vec2<f32>(-1.0, -1.0); }
        case 4u: { quad = vec2<f32>( 1.0,  1.0); }
        default: { quad = vec2<f32>(-1.0,  1.0); }
    }
    let vp = max(frame.viewport_px.xy, vec2<f32>(1.0, 1.0));
    let rad = max(d.radius_px * max(frame.view_flags.w, 0.25), 5.0);
    let z_biased = select(min(c.z * 1.0008, c.w), min(c.z + 6.0e-5, 1.0), abs(c.w - 1.0) < 1.0e-4);
    out.clip_pos = vec4<f32>(c.xy + (quad * rad / (0.5 * vp)) * c.w, z_biased, c.w);
    out.world_rel = world_rel;
    out.slot = inst.entity_slot;
    out.sub_id = d.sub_id;
    out.flags = inst.flags;
    return out;
}

@fragment
fn fs_pick(in: PickOut) -> @location(0) vec2<u32> {
    if ((in.flags & 32u) == 0u) {
        let clip_cnt = min(u32(round(frame.cplane_origin.w)), 6u);
        for (var i = 0u; i < clip_cnt; i++) {
            if (dot(frame.clip_planes[i].xyz, in.world_rel) + frame.clip_planes[i].w < 0.0) {
                discard;
            }
        }
    }
    return vec2<u32>(in.slot, in.sub_id);
}

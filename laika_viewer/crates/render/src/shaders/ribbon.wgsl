struct FrameUniform {
    view_proj: mat4x4<f32>,
    eye_rel: vec4<f32>,
    light_dir: vec4<f32>,
    viewport_px: vec4<f32>,
    section_plane: vec4<f32>,
    cplane_origin: vec4<f32>,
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

struct SegIn {
    @builtin(vertex_index) corner: u32,
    @location(0) p0: vec3<f32>,
    @location(1) width_px: f32,
    @location(2) p1: vec3<f32>,
    @location(3) object_row: u32,
    @location(4) color_rgba: u32,
    @location(5) head_kind: u32,
    @location(6) sub_id: u32,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_rel: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) edge_dist: f32,
};

fn unpack_rgba8(c: u32) -> vec4<f32> {
    return vec4<f32>(
        f32(c & 0xffu) / 255.0,
        f32((c >> 8u) & 0xffu) / 255.0,
        f32((c >> 16u) & 0xffu) / 255.0,
        f32((c >> 24u) & 0xffu) / 255.0,
    );
}

@vertex
fn vs_main(s: SegIn) -> VsOut {
    let inst = instances[s.object_row];
    var out: VsOut;
    if ((inst.flags & 4u) != 0u || (s.corner >= 6u && s.head_kind == 0u)) {
        out.clip_pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.world_rel = vec3<f32>(0.0);
        out.color = vec4<f32>(0.0);
        out.edge_dist = 0.0;
        return out;
    }

    let trans = translations[s.object_row].xyz;
    let w0 = (inst.model * vec4<f32>(s.p0, 1.0)).xyz + trans;
    let w1 = (inst.model * vec4<f32>(s.p1, 1.0)).xyz + trans;
    let c0 = frame.view_proj * vec4<f32>(w0, 1.0);
    let c1 = frame.view_proj * vec4<f32>(w1, 1.0);
    if (c0.w <= 1.0e-5 || c1.w <= 1.0e-5) {
        out.clip_pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.world_rel = w0;
        out.color = vec4<f32>(0.0);
        out.edge_dist = 0.0;
        return out;
    }

    let vp = max(frame.viewport_px.xy, vec2<f32>(1.0, 1.0));
    let s0 = (c0.xy / c0.w) * 0.5 * vp;
    let s1 = (c1.xy / c1.w) * 0.5 * vp;
    let delta = s1 - s0;
    let seg_len = length(delta);
    let dir = select(vec2<f32>(1.0, 0.0), delta / seg_len, seg_len > 1.0e-3);
    let nrm = vec2<f32>(-dir.y, dir.x);
    let half_w = max(s.width_px * max(inst.line_width_px, 0.5) * 0.5 + 0.6, 0.9);

    var clip: vec4<f32>;
    var world_p: vec3<f32>;
    var dist = 0.0;
    if (s.corner < 6u) {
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
        clip = mix(c0, c1, along);
        world_p = mix(w0, w1, along);
        let px_off = nrm * (side * half_w);
        clip = vec4<f32>(clip.xy + (px_off / (0.5 * vp)) * clip.w, clip.z + 2.0e-5 * clip.w, clip.w);
        dist = side;
    } else {
        // Crisp arrowhead triangle at `p1` (`11 px` long, `4.5 px` half-wing).
        let head_len = 11.0;
        let head_wing = 4.5;
        var px_off = vec2<f32>(0.0);
        if (s.corner == 7u) {
            px_off = -dir * head_len + nrm * head_wing;
        } else if (s.corner == 8u) {
            px_off = -dir * head_len - nrm * head_wing;
        }
        clip = vec4<f32>(c1.xy + (px_off / (0.5 * vp)) * c1.w, c1.z + 2.5e-5 * c1.w, c1.w);
        world_p = w1;
        dist = 0.0;
    }

    var col = unpack_rgba8(s.color_rgba);
    if ((inst.flags & 1u) != 0u) {
        col = vec4<f32>(0.84, 0.50, 0.08, 1.0);
    } else if ((inst.flags & 2u) != 0u) {
        col = vec4<f32>(0.08, 0.54, 0.72, 1.0);
    }
    out.clip_pos = clip;
    out.world_rel = world_p;
    out.color = col;
    out.edge_dist = dist;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if (frame.cplane_origin.w > 0.5) {
        let sd = dot(frame.section_plane.xyz, in.world_rel) + frame.section_plane.w;
        if (sd < 0.0) {
            discard;
        }
    }
    let aa = 1.0 - smoothstep(0.68, 1.0, abs(in.edge_dist));
    return vec4<f32>(in.color.rgb, in.color.a * aa);
}

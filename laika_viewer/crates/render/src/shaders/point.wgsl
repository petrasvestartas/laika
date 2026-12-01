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

struct DotIn {
    @builtin(vertex_index) corner: u32,
    @location(0) pos: vec3<f32>,
    @location(1) radius_px: f32,
    @location(2) color_rgba: u32,
    @location(3) normal_oct: u32,
    @location(4) object_row: u32,
    @location(5) sub_id: u32,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) world_rel: vec3<f32>,
    @location(3) @interpolate(flat) normal_oct: u32,
};

struct FsOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

fn unpack_rgba8(c: u32) -> vec4<f32> {
    return vec4<f32>(
        f32(c & 0xffu) / 255.0,
        f32((c >> 8u) & 0xffu) / 255.0,
        f32((c >> 16u) & 0xffu) / 255.0,
        f32((c >> 24u) & 0xffu) / 255.0,
    );
}

fn oct32_decode(packed: u32) -> vec3<f32> {
    let lo = i32(packed << 16u) >> 16;
    let hi = i32(packed) >> 16;
    var x = clamp(f32(lo) / 32767.0, -1.0, 1.0);
    var y = clamp(f32(hi) / 32767.0, -1.0, 1.0);
    let z = 1.0 - abs(x) - abs(y);
    if (z < 0.0) {
        let t = -z;
        x = x + select(t, -t, x >= 0.0);
        y = y + select(t, -t, y >= 0.0);
    }
    return normalize(vec3<f32>(x, y, z));
}

@vertex
fn vs_main(d: DotIn) -> VsOut {
    let inst = instances[d.object_row];
    var out: VsOut;
    if ((inst.flags & 4u) != 0u) {
        out.clip_pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.uv = vec2<f32>(0.0);
        out.color = vec4<f32>(0.0);
        out.world_rel = vec3<f32>(0.0);
        out.normal_oct = d.normal_oct;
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
    let scale = max(frame.view_flags.w * max(inst.point_size_px, 0.25), 0.25);
    let rad = clamp(d.radius_px * scale, 1.2, 64.0);
    out.clip_pos = vec4<f32>(c.xy + (quad * rad / (0.5 * vp)) * c.w, c.z + 3.0e-5 * c.w, c.w);
    out.uv = quad;
    var col = select(unpack_rgba8(d.color_rgba), inst.tint_rgba, (inst.flags & 256u) != 0u);
    if ((inst.flags & 1u) != 0u) {
        col = vec4<f32>(0.90, 0.56, 0.12, 1.0);
    } else if ((inst.flags & 2u) != 0u) {
        col = vec4<f32>(0.12, 0.60, 0.78, 1.0);
    }
    out.color = col;
    out.world_rel = world_rel;
    out.normal_oct = d.normal_oct;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> FsOut {
    let clip_cnt = min(u32(round(frame.cplane_origin.w)), 6u);
    for (var i = 0u; i < clip_cnt; i++) {
        if (dot(frame.clip_planes[i].xyz, in.world_rel) + frame.clip_planes[i].w < 0.0) {
            discard;
        }
    }
    let r = length(in.uv);
    if (r > 1.0) {
        discard;
    }
    let z = sqrt(max(1.0 - r * r, 0.0));
    let depth = clamp(in.clip_pos.z + 1.5e-5 * z, 1.0e-6, 1.0);
    if (in.normal_oct == 0x80008000u) {
        // Standalone CAD point marker (`alpha = 0.5` tag bypasses EDL darkening).
        let ring = smoothstep(0.58, 0.74, r);
        let rgb = mix(in.color.rgb, vec3<f32>(0.10, 0.11, 0.13), ring);
        return FsOut(vec4<f32>(rgb, 0.5), depth);
    }
    if (in.normal_oct == 0x80008001u) {
        // Unlit PointCloud splat: subtle spherical dome + full screen-space EDL (`alpha = 1.0`).
        return FsOut(vec4<f32>(in.color.rgb * (0.86 + 0.14 * z), 1.0), depth);
    }
    let n = oct32_decode(in.normal_oct);
    let lit = 0.55 + 0.45 * max(dot(n, normalize(frame.light_dir.xyz)), 0.0);
    return FsOut(vec4<f32>(in.color.rgb * lit * (0.82 + 0.18 * z), 1.0), depth);
}

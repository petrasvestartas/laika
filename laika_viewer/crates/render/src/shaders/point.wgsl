struct FrameUniform {
    view_proj: mat4x4<f32>,
    eye_rel: vec4<f32>,
    light_dir: vec4<f32>,
    viewport_px: vec4<f32>,
    section_plane: vec4<f32>,
    cplane_origin: vec4<f32>,
    cplane_x: vec4<f32>,
    cplane_y: vec4<f32>,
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
    @location(2) @interpolate(flat) normal_oct: u32,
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
fn vs_main(d: DotIn) -> VsOut {
    let inst = instances[d.object_row];
    var out: VsOut;
    if ((inst.flags & 4u) != 0u) {
        out.clip_pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.uv = vec2<f32>(0.0);
        out.color = vec4<f32>(0.0);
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
    let rad = max(d.radius_px, 2.5);
    out.clip_pos = vec4<f32>(c.xy + (quad * rad / (0.5 * vp)) * c.w, c.z + 3.0e-5 * c.w, c.w);
    out.uv = quad;
    var col = unpack_rgba8(d.color_rgba);
    if ((inst.flags & 1u) != 0u) {
        col = vec4<f32>(0.90, 0.56, 0.12, 1.0);
    } else if ((inst.flags & 2u) != 0u) {
        col = vec4<f32>(0.12, 0.60, 0.78, 1.0);
    }
    out.color = col;
    out.normal_oct = d.normal_oct;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let r = length(in.uv);
    if (r > 1.0) {
        discard;
    }
    let aa = 1.0 - smoothstep(0.80, 1.0, r);
    if (in.normal_oct == 0x80008000u) {
        // Crisp CAD point glyph: bright core with dark 1 px drafting ring.
        let ring = smoothstep(0.58, 0.72, r);
        let rgb = mix(in.color.rgb, vec3<f32>(0.10, 0.11, 0.13), ring);
        return vec4<f32>(rgb, aa);
    }
    // Spherical impostor shading for dense point-cloud splats.
    let z = sqrt(max(1.0 - r * r, 0.0));
    let shade = 0.45 + 0.55 * z;
    return vec4<f32>(in.color.rgb * shade, aa);
}

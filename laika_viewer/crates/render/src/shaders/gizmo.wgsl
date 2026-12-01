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

struct GizmoUniform {
    origin_rel_scale: vec4<f32>,
    axis_x: vec4<f32>,
    axis_y: vec4<f32>,
    axis_z: vec4<f32>,
    tile_xform: vec4<f32>,
    canvas_rect: vec4<f32>,
    uv_scale: vec4<f32>,
};

@group(0) @binding(0) var<uniform> frame: FrameUniform;
@group(1) @binding(0) var<uniform> gizmo: GizmoUniform;
@group(2) @binding(0) var tile_tex: texture_2d<f32>;
@group(2) @binding(1) var tile_smp: sampler;

struct GizmoVertexIn {
    @location(0) pos_px: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color_rgba: u32,
    @location(3) handle_id: u32,
};

struct MeshVarying {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_rel: vec3<f32>,
    @location(1) world_nrm: vec3<f32>,
    @location(2) base_rgb: vec3<f32>,
};

@vertex
fn vs_main(v: GizmoVertexIn) -> MeshVarying {
    var out: MeshVarying;
    let s = gizmo.origin_rel_scale.w;
    let local_mm = (gizmo.axis_x.xyz * v.pos_px.x
        + gizmo.axis_y.xyz * v.pos_px.y
        + gizmo.axis_z.xyz * v.pos_px.z) * s;
    let world_rel = gizmo.origin_rel_scale.xyz + local_mm;
    let nrm = gizmo.axis_x.xyz * v.normal.x
        + gizmo.axis_y.xyz * v.normal.y
        + gizmo.axis_z.xyz * v.normal.z;
    let c = frame.view_proj * vec4<f32>(world_rel, 1.0);
    out.clip_pos = vec4<f32>(c.xy * gizmo.tile_xform.xy + c.w * gizmo.tile_xform.zw, c.z, c.w);
    out.world_rel = world_rel;
    out.world_nrm = nrm;
    var rgb = unpack4x8unorm(v.color_rgba).rgb;
    if (f32(v.handle_id) == gizmo.axis_x.w) {
        rgb = vec3<f32>(0.96, 0.68, 0.08);
    }
    out.base_rgb = rgb;
    return out;
}

@fragment
fn fs_main(in: MeshVarying) -> @location(0) vec4<f32> {
    let n = select(vec3<f32>(0.0, 0.0, 1.0), normalize(in.world_nrm), length(in.world_nrm) > 1.0e-5);
    let to_eye = frame.eye_rel.xyz - in.world_rel;
    let v = select(vec3<f32>(0.0, 0.0, 1.0), normalize(to_eye), length(to_eye) > 1.0e-4);
    let key = normalize(v * 0.72 + frame.light_dir.xyz * 0.42 + vec3<f32>(0.0, 0.0, 0.22));
    let wrap = clamp(0.5 + 0.5 * abs(dot(n, key)), 0.0, 1.0);
    let rim = abs(dot(n, v));
    let shade = 0.80 + 0.16 * wrap + 0.07 * rim;
    let spec = pow(max(abs(dot(n, normalize(v + key))), 0.0), 28.0) * 0.09;
    let rgb = clamp(in.base_rgb * shade + vec3<f32>(spec), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(rgb, 1.0);
}

struct CompositeOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_composite(@builtin(vertex_index) idx: u32) -> CompositeOut {
    let corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0),
    );
    let c = corners[idx];
    var out: CompositeOut;
    out.clip_pos = vec4<f32>(gizmo.canvas_rect.xy + c * gizmo.canvas_rect.zw, 0.0, 1.0);
    out.uv = c * gizmo.uv_scale.xy;
    return out;
}

@fragment
fn fs_composite(in: CompositeOut) -> @location(0) vec4<f32> {
    return textureSample(tile_tex, tile_smp, in.uv);
}

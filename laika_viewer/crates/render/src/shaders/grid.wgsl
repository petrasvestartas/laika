struct FrameUniform {
    view_proj: mat4x4<f32>,
    eye_rel: vec4<f32>,
    light_dir: vec4<f32>,
    viewport_px: vec4<f32>,
    section_plane: vec4<f32>,
    cplane_origin: vec4<f32>,
};

@group(0) @binding(0) var<uniform> frame: FrameUniform;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) grid_xy_mm: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    let step = max(frame.viewport_px.z, 10.0);
    let half_span = step * 45.0;
    var corner = vec2<f32>(-1.0, -1.0);
    switch (idx) {
        case 0u: { corner = vec2<f32>(-1.0, -1.0); }
        case 1u: { corner = vec2<f32>( 1.0, -1.0); }
        case 2u: { corner = vec2<f32>( 1.0,  1.0); }
        case 3u: { corner = vec2<f32>(-1.0, -1.0); }
        case 4u: { corner = vec2<f32>( 1.0,  1.0); }
        default: { corner = vec2<f32>(-1.0,  1.0); }
    }
    let local_xy = corner * half_span;
    let world_rel = frame.cplane_origin.xyz + vec3<f32>(local_xy, 0.0);
    var out: VsOut;
    out.clip_pos = frame.view_proj * vec4<f32>(world_rel, 1.0);
    out.grid_xy_mm = local_xy;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let minor_step = max(frame.viewport_px.z, 10.0);
    let major_step = minor_step * max(frame.viewport_px.w, 5.0);
    let max_span = minor_step * 42.0;
    let dist_mm = length(in.grid_xy_mm);

    // Compute screen-space derivatives in uniform control flow before any `discard`!
    let d_minor = fwidth(in.grid_xy_mm / minor_step);
    let d_major = fwidth(in.grid_xy_mm / major_step);
    let axis_w = max(fwidth(in.grid_xy_mm), vec2<f32>(0.75));

    let fade = 1.0 - smoothstep(max_span * 0.45, max_span, dist_mm);
    if (fade <= 0.01) {
        discard;
    }

    let g_minor = abs(fract(in.grid_xy_mm / minor_step - 0.5) - 0.5) / max(d_minor, vec2<f32>(1.0e-4));
    let line_minor = 1.0 - min(min(g_minor.x, g_minor.y), 1.0);

    let g_major = abs(fract(in.grid_xy_mm / major_step - 0.5) - 0.5) / max(d_major, vec2<f32>(1.0e-4));
    let line_major = 1.0 - min(min(g_major.x, g_major.y), 1.0);

    let on_x = 1.0 - smoothstep(0.0, axis_w.y * 1.8, abs(in.grid_xy_mm.y));
    let on_y = 1.0 - smoothstep(0.0, axis_w.x * 1.8, abs(in.grid_xy_mm.x));

    var color = vec3<f32>(0.76, 0.76, 0.74);
    var alpha = line_minor * 0.45;
    if (line_major > 0.01) {
        color = vec3<f32>(0.54, 0.55, 0.53);
        alpha = max(alpha, line_major * 0.78);
    }
    if (on_x > 0.05) {
        color = vec3<f32>(0.80, 0.21, 0.19);
        alpha = max(alpha, on_x * 0.92);
    }
    if (on_y > 0.05) {
        color = vec3<f32>(0.0, 0.49, 0.33);
        alpha = max(alpha, on_y * 0.92);
    }
    if (alpha * fade < 0.02) {
        discard;
    }
    return vec4<f32>(color, alpha * fade);
}

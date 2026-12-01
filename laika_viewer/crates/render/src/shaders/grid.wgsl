// McNeel Rhino3D-style finite CPlane construction grid: instanced screen-space anti-aliased
// physical hairlines with minor/major intervals, crisp outer border, RGB CPlane axes,
// homogeneous near-plane clipping, and zero radial distance fade.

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

@group(0) @binding(0) var<uniform> frame: FrameUniform;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) edge_dist: f32,
};

@vertex
fn vs_main(@builtin(vertex_index) corner: u32, @builtin(instance_index) inst: u32) -> VsOut {
    let step = max(frame.viewport_px.z, 1.0);
    let major_every = max(i32(round(frame.viewport_px.w)), 1);
    let half_n = max(i32(round(frame.cplane_x.w)), 5);
    let half_span = f32(half_n) * step;
    let non_zero_per_axis = u32(half_n * 2);

    let o = frame.cplane_origin.xyz;
    let ux = normalize(frame.cplane_x.xyz);
    let uy = normalize(frame.cplane_y.xyz);
    let uz = normalize(cross(ux, uy));

    var w0 = o;
    var w1 = o;
    var col = vec4<f32>(0.78, 0.79, 0.81, 0.72);
    var half_w = 0.85;

    if (inst < non_zero_per_axis * 2u) {
        let along_y = inst >= non_zero_per_axis;
        let idx = select(inst, inst - non_zero_per_axis, along_y);
        let k = select(i32(idx) - half_n, i32(idx) - half_n + 1, i32(idx) >= half_n);
        let offset = f32(k) * step;
        if (!along_y) {
            w0 = o - ux * half_span + uy * offset;
            w1 = o + ux * half_span + uy * offset;
        } else {
            w0 = o + ux * offset - uy * half_span;
            w1 = o + ux * offset + uy * half_span;
        }
        if ((abs(k) % major_every) == 0 || abs(k) == half_n) {
            col = vec4<f32>(0.58, 0.60, 0.63, 0.90);
            half_w = 1.02;
        }
    } else if (inst == non_zero_per_axis * 2u) {
        // Rhino3D CPlane X-axis (crisp drafting red across full finite extent).
        w0 = o - ux * half_span;
        w1 = o + ux * half_span;
        col = vec4<f32>(0.78, 0.21, 0.19, 0.94);
        half_w = 1.22;
    } else if (inst == non_zero_per_axis * 2u + 1u) {
        // Rhino3D CPlane Y-axis (crisp drafting green across full finite extent).
        w0 = o - uy * half_span;
        w1 = o + uy * half_span;
        col = vec4<f32>(0.16, 0.58, 0.26, 0.94);
        half_w = 1.22;
    } else {
        // CPlane +Z normal indicator rising one major grid unit from CPlane origin.
        w0 = o;
        w1 = o + uz * max(frame.cplane_y.w, step * 5.0);
        col = vec4<f32>(0.18, 0.45, 0.82, 0.86);
        half_w = 1.10;
    }

    var c0 = frame.view_proj * vec4<f32>(w0, 1.0);
    var c1 = frame.view_proj * vec4<f32>(w1, 1.0);

    // Exact homogeneous near-plane clip (`c.w - c.z >= 0` in Reverse-Z persp & ortho).
    let d0 = c0.w - c0.z;
    let d1 = c1.w - c1.z;
    var out: VsOut;
    if ((d0 < 0.0 && d1 < 0.0) || (c0.w <= 1.0e-5 && c1.w <= 1.0e-5)) {
        out.clip_pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.color = vec4<f32>(0.0);
        out.edge_dist = 0.0;
        return out;
    }
    if (d0 < 0.0) {
        c0 = mix(c0, c1, clamp(d0 / (d0 - d1), 0.0, 1.0));
    } else if (d1 < 0.0) {
        c1 = mix(c1, c0, clamp(d1 / (d1 - d0), 0.0, 1.0));
    }

    let vp = max(frame.viewport_px.xy, vec2<f32>(1.0, 1.0));
    let s0 = (c0.xy / max(c0.w, 1.0e-5)) * 0.5 * vp;
    let s1 = (c1.xy / max(c1.w, 1.0e-5)) * 0.5 * vp;
    let delta = s1 - s0;
    let seg_len = length(delta);
    let dir = select(vec2<f32>(1.0, 0.0), delta / seg_len, seg_len > 1.0e-3);
    let nrm = vec2<f32>(-dir.y, dir.x);

    var along = 0.0;
    var side = -1.0;
    switch (corner) {
        case 0u: { along = 0.0; side = -1.0; }
        case 1u: { along = 1.0; side = -1.0; }
        case 2u: { along = 1.0; side =  1.0; }
        case 3u: { along = 0.0; side = -1.0; }
        case 4u: { along = 1.0; side =  1.0; }
        default: { along = 0.0; side =  1.0; }
    }
    let clip = mix(c0, c1, along);
    let px_off = nrm * (side * half_w);
    out.clip_pos = vec4<f32>(clip.xy + (px_off / (0.5 * vp)) * clip.w, clip.z, clip.w);
    out.color = col;
    out.edge_dist = side;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let aa = 1.0 - smoothstep(0.45, 1.0, abs(in.edge_dist));
    return vec4<f32>(in.color.rgb, in.color.a * aa);
}

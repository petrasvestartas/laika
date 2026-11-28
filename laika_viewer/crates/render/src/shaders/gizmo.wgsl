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

@group(0) @binding(0) var<uniform> frame: FrameUniform;

struct GizmoIn {
    @builtin(vertex_index) corner: u32,
    @location(0) p0: vec3<f32>,
    @location(1) width_px: f32,
    @location(2) p1: vec3<f32>,
    @location(3) handle_id: u32,
    @location(4) color_rgba: u32,
    @location(5) head_kind: u32,
    @location(6) active_flag: u32,
    @location(7) facing_oct: u32,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec4<f32>,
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
fn vs_main(g: GizmoIn) -> VsOut {
    var out: VsOut;
    if (g.corner >= 6u && g.head_kind == 0u) {
        out.clip_pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.color = vec4<f32>(0.0);
        return out;
    }
    let c0 = frame.view_proj * vec4<f32>(g.p0, 1.0);
    let c1 = frame.view_proj * vec4<f32>(g.p1, 1.0);
    let vp = max(frame.viewport_px.xy, vec2<f32>(1.0, 1.0));
    let s0 = (c0.xy / max(c0.w, 1.0e-4)) * 0.5 * vp;
    let s1 = (c1.xy / max(c1.w, 1.0e-4)) * 0.5 * vp;
    let d = s1 - s0;
    let dir = select(vec2<f32>(1.0, 0.0), d / max(length(d), 1.0e-3), length(d) > 1.0e-3);
    let nrm = vec2<f32>(-dir.y, dir.x);
    let half_w = g.width_px * select(0.5, 0.85, g.active_flag != 0u);

    var clip: vec4<f32>;
    if (g.corner < 6u) {
        var along = 0.0;
        var side = -1.0;
        switch (g.corner) {
            case 0u: { along = 0.0; side = -1.0; }
            case 1u: { along = 1.0; side = -1.0; }
            case 2u: { along = 1.0; side =  1.0; }
            case 3u: { along = 0.0; side = -1.0; }
            case 4u: { along = 1.0; side =  1.0; }
            default: { along = 0.0; side =  1.0; }
        }
        clip = mix(c0, c1, along);
        let px_off = nrm * (side * half_w);
        clip = vec4<f32>(clip.xy + (px_off / (0.5 * vp)) * clip.w, 0.999 * clip.w, clip.w);
    } else {
        var px_off = vec2<f32>(0.0);
        if (g.corner == 7u) {
            px_off = -dir * 13.0 + nrm * 5.5;
        } else if (g.corner == 8u) {
            px_off = -dir * 13.0 - nrm * 5.5;
        }
        clip = vec4<f32>(c1.xy + (px_off / (0.5 * vp)) * c1.w, 0.9995 * c1.w, c1.w);
    }
    var col = unpack_rgba8(g.color_rgba);
    if (g.active_flag != 0u) {
        col = vec4<f32>(0.98, 0.72, 0.12, 1.0);
    }
    out.clip_pos = clip;
    out.color = col;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return in.color;
}

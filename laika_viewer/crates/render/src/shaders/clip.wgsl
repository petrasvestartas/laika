// Multi-plane closed-solid section caps (`vs_count`/`fs_count`, `vs_cap`/`fs_cap`)
// and PointCloud Eye-Dome Lighting resolve (`vs_edl`/`fs_edl`).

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

struct CapUniform {
    eye_rel: vec4<f32>,   // xyz = eye - anchor, w = ortho (1.0 | 0.0)
    cam_right: vec4<f32>, // xyz = right, w = sx
    cam_up: vec4<f32>,    // xyz = up,    w = sy
    cam_fwd: vec4<f32>,   // xyz = fwd,   w = unused
    params: vec4<f32>,    // [width_px, height_px, plane_idx, edl_strength]
};

@group(0) @binding(0) var<uniform> frame: FrameUniform;
@group(0) @binding(1) var<storage, read> instances: array<InstanceRow>;
@group(0) @binding(2) var<storage, read> translations: array<vec4<f32>>;

@group(1) @binding(0) var<uniform> cap: CapUniform;
@group(1) @binding(1) var src_tex: texture_2d<f32>;
@group(1) @binding(2) var cloud_depth: texture_depth_2d;

const CLIP_SLACK: f32 = 7.62939453125e-6;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal_oct: u32,
    @location(2) color_rgba: u32,
    @location(3) object_row: u32,
};

struct CountOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_rel: vec3<f32>,
    @location(1) @interpolate(flat) mirrored: u32,
    @location(2) @interpolate(flat) selected: u32,
};

@vertex
fn vs_count(v: VsIn) -> CountOut {
    let inst = instances[v.object_row];
    var out: CountOut;
    let is_opaque_obj = (inst.flags & 128u) == 0u || inst.reserved.x >= 0.999;
    if ((inst.flags & 64u) == 0u || (inst.flags & 44u) != 0u || !is_opaque_obj) {
        out.clip_pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.world_rel = vec3<f32>(0.0);
        out.mirrored = 0u;
        out.selected = 0u;
        return out;
    }
    let world_rel = (inst.model * vec4<f32>(v.pos, 1.0)).xyz + translations[v.object_row].xyz;
    let det = dot(inst.model[0].xyz, cross(inst.model[1].xyz, inst.model[2].xyz));
    out.clip_pos = frame.view_proj * vec4<f32>(world_rel, 1.0);
    out.world_rel = world_rel;
    out.mirrored = select(0u, 1u, det < 0.0);
    out.selected = inst.flags & 1u;
    return out;
}

@fragment
fn fs_count(in: CountOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let idx = u32(round(cap.params.z));
    let pl = frame.clip_planes[idx];
    let slack = CLIP_SLACK * (abs(in.world_rel.x) + abs(in.world_rel.y) + abs(in.world_rel.z) + abs(pl.w));
    if (dot(pl.xyz, in.world_rel) + pl.w - slack < 0.0) {
        discard;
    }
    let leaves = front == (in.mirrored != 0u);
    let sgn = select(-1.0, 1.0, leaves);
    let w = select(1.0, 64.0, in.selected != 0u);
    return vec4<f32>(sgn * w, 0.0, 0.0, 0.0);
}

@vertex
fn vs_fs(@builtin(vertex_index) vid: u32) -> @builtin(position) vec4<f32> {
    let p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    return vec4<f32>(p[vid], 0.0, 1.0);
}

struct CapOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

fn count_inside(c: vec2<i32>) -> f32 {
    let dims = max(vec2<i32>(cap.params.xy), vec2<i32>(1));
    if (any(c < vec2<i32>(0)) || any(c >= dims)) {
        return 1.0;
    }
    return select(0.0, 1.0, textureLoad(src_tex, c, 0).x > 0.5);
}

@fragment
fn fs_cap(@builtin(position) pos: vec4<f32>) -> CapOut {
    let idx = u32(round(cap.params.z));
    let pix = vec2<i32>(pos.xy);
    let count_val = textureLoad(src_tex, pix, 0).x;
    if (count_val <= 0.5) {
        discard;
    }

    let ndc = vec2<f32>((pos.x / cap.params.x) * 2.0 - 1.0, 1.0 - (pos.y / cap.params.y) * 2.0);
    var r_orig = cap.eye_rel.xyz;
    var r_dir = cap.cam_fwd.xyz;
    if (cap.eye_rel.w >= 0.5) {
        r_orig += (ndc.x * cap.cam_right.w) * cap.cam_right.xyz + (ndc.y * cap.cam_up.w) * cap.cam_up.xyz;
    } else {
        r_dir = normalize(cap.cam_fwd.xyz + (ndc.x * cap.cam_right.w) * cap.cam_right.xyz + (ndc.y * cap.cam_up.w) * cap.cam_up.xyz);
    }

    let pl = frame.clip_planes[idx];
    let denom = dot(pl.xyz, r_dir);
    if (denom <= 1.0e-5) {
        discard;
    }
    let t_hit = -(dot(pl.xyz, r_orig) + pl.w) / denom;
    if (cap.eye_rel.w < 0.5 && t_hit <= 0.0) {
        discard;
    }
    let w_pos = r_orig + t_hit * r_dir;

    let px_mm = (2.0 * cap.cam_up.w * select(max(t_hit, 1.0), 1.0, cap.eye_rel.w >= 0.5)) / max(cap.params.y, 1.0);
    let clip_cnt = min(u32(round(frame.cplane_origin.w)), 6u);
    var plane_edge = 0.0;
    for (var j = 0u; j < clip_cnt; j++) {
        if (j != idx) {
            let d_other = dot(frame.clip_planes[j].xyz, w_pos) + frame.clip_planes[j].w;
            if (d_other < 0.0) {
                discard;
            }
            let sin_ij = max(length(cross(pl.xyz, frame.clip_planes[j].xyz)), 0.05);
            plane_edge = max(plane_edge, 1.0 - smoothstep(0.8, 1.8, d_other / max(px_mm * sin_ij, 1.0e-4)));
        }
    }

    let clip = frame.view_proj * vec4<f32>(w_pos, 1.0);
    if (clip.w <= 1.0e-5) {
        discard;
    }
    let z_ndc = clip.z / clip.w;
    if (!(z_ndc > 0.0 && z_ndc <= 1.0)) {
        discard;
    }

    let taps = array<vec2<i32>, 8>(
        vec2<i32>(1, 0), vec2<i32>(-1, 0), vec2<i32>(0, 1), vec2<i32>(0, -1),
        vec2<i32>(1, 1), vec2<i32>(-1, 1), vec2<i32>(1, -1), vec2<i32>(-1, -1),
    );
    var border = plane_edge;
    for (var k = 0u; k < 8u; k++) {
        border = max(border, 1.0 - count_inside(pix + taps[k]));
    }

    let style = frame.eye_rel.w;
    let selected = count_val > 63.5;
    let hatch_phase = abs(fract((pos.x + pos.y) / 9.0) - 0.5);
    let hatch = 1.0 - smoothstep(0.06, 0.14, hatch_phase);
    let n_cap = -pl.xyz;
    var fill_col: vec3<f32>;
    if (abs(style - 3.0) < 0.25) {
        let dome = 0.72 + 0.16 * (0.5 + 0.5 * n_cap.z);
        fill_col = vec3<f32>(0.83, 0.83, 0.82) * dome * (1.0 - 0.09 * hatch);
    } else {
        let base_cap = vec3<f32>(0.80, 0.62, 0.56);
        let ndl = 0.62 + 0.38 * max(dot(n_cap, normalize(frame.light_dir.xyz)), 0.0);
        let lit_cap = select(base_cap, base_cap * ndl, frame.view_flags.x > 0.5);
        fill_col = lit_cap * (1.0 - 0.12 * hatch);
    }
    if (selected) {
        fill_col = mix(fill_col, vec3<f32>(0.92, 0.58, 0.14), 0.45);
    }
    let rgb = mix(fill_col, vec3<f32>(0.08, 0.09, 0.11), border * 0.90);
    return CapOut(vec4<f32>(rgb, 1.0), z_ndc);
}

fn log_d(d: f32) -> f32 {
    return -log2(max(d, 1.0e-7));
}

@fragment
fn fs_edl(@builtin(position) pos: vec4<f32>) -> CapOut {
    let pix = vec2<i32>(pos.xy);
    let d = textureLoad(cloud_depth, pix, 0);
    if (d <= 0.0) {
        discard;
    }
    let col = textureLoad(src_tex, pix, 0);
    var rgb = col.rgb;
    let edl = cap.params.w;
    if (col.a > 0.75 && edl > 0.0) {
        let dims = max(vec2<i32>(cap.params.xy), vec2<i32>(1));
        let me = log_d(d);
        let taps = array<vec2<i32>, 4>(vec2<i32>(-1, 0), vec2<i32>(1, 0), vec2<i32>(0, -1), vec2<i32>(0, 1));
        var sum = 0.0;
        for (var k = 0u; k < 4u; k++) {
            let q = pix + taps[k];
            if (any(q < vec2<i32>(0)) || any(q >= dims)) {
                continue;
            }
            let nd = textureLoad(cloud_depth, q, 0);
            if (nd <= 0.0 || textureLoad(src_tex, q, 0).a <= 0.75) {
                continue;
            }
            sum += max(0.0, me - log_d(nd));
        }
        rgb *= max(exp(-sum * 75.0 * edl), 0.25);
    }
    return CapOut(vec4<f32>(rgb, 1.0), d);
}

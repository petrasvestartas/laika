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

const CLIP_SLACK: f32 = 7.62939453125e-6;
const BACKFACE_COLOR: vec3<f32> = vec3<f32>(0.80, 0.05, 0.05);

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal_oct: u32,
    @location(2) color_rgba: u32,
    @location(3) object_row: u32,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_rel: vec3<f32>,
    @location(1) world_nrm: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) @interpolate(flat) flags: u32,
    @location(4) @interpolate(flat) mirrored: u32,
    @location(5) @interpolate(flat) obj_alpha: f32,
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
    if (packed == 0x80008000u) {
        return vec3<f32>(0.0, 0.0, 1.0);
    }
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

fn cofactor_normal(m: mat4x4<f32>, n: vec3<f32>) -> vec3<f32> {
    let c0 = m[0].xyz;
    let c1 = m[1].xyz;
    let c2 = m[2].xyz;
    let world = cross(c1, c2) * n.x + cross(c2, c0) * n.y + cross(c0, c1) * n.z;
    let len = length(world);
    return select(vec3<f32>(0.0, 0.0, 1.0), world / len, len > 1.0e-8);
}

@vertex
fn vs_main(v: VsIn) -> VsOut {
    let inst = instances[v.object_row];
    var out: VsOut;
    if ((inst.flags & 44u) != 0u) {
        // Hidden (4), wireframe-only (8), or clipping-plane widget (32): collapse offscreen.
        out.clip_pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.world_rel = vec3<f32>(0.0);
        out.world_nrm = vec3<f32>(0.0, 0.0, 1.0);
        out.color = vec4<f32>(0.0);
        out.flags = inst.flags;
        out.mirrored = 0u;
        out.obj_alpha = -1.0;
        return out;
    }
    let rot_pos = (inst.model * vec4<f32>(v.pos, 1.0)).xyz;
    let world_rel = rot_pos + translations[v.object_row].xyz;
    let det = dot(inst.model[0].xyz, cross(inst.model[1].xyz, inst.model[2].xyz));
    out.clip_pos = frame.view_proj * vec4<f32>(world_rel, 1.0);
    out.world_rel = world_rel;
    out.world_nrm = cofactor_normal(inst.model, oct32_decode(v.normal_oct));
    let v_col = unpack_rgba8(v.color_rgba) * inst.tint_rgba;
    out.color = select(v_col, inst.tint_rgba, (inst.flags & 256u) != 0u);
    out.flags = inst.flags;
    out.mirrored = select(0u, 1u, det < 0.0);
    out.obj_alpha = select(-1.0, inst.reserved.x, (inst.flags & 128u) != 0u);
    return out;
}

@fragment
fn fs_main(in: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let clip_cnt = min(u32(round(frame.cplane_origin.w)), 6u);
    for (var i = 0u; i < clip_cnt; i++) {
        let pl = frame.clip_planes[i];
        let slack = CLIP_SLACK * (abs(in.world_rel.x) + abs(in.world_rel.y) + abs(in.world_rel.z) + abs(pl.w));
        if (dot(pl.xyz, in.world_rel) + pl.w - slack < 0.0) {
            discard;
        }
    }

    let eff_front = front != (in.mirrored != 0u);
    let style = frame.eye_rel.w;
    var alpha = select(in.color.a * frame.light_dir.w, in.obj_alpha, in.obj_alpha >= 0.0);
    if (!eff_front && (in.flags & 64u) != 0u && alpha < 0.999 && abs(style - 4.0) > 0.25 && clip_cnt == 0u) {
        discard;
    }

    var n = normalize(in.world_nrm);
    if (!eff_front) {
        n = -n;
    }
    let view_dir = select(
        normalize(frame.eye_rel.xyz - in.world_rel),
        normalize(vec3<f32>(frame.view_proj[0].z, frame.view_proj[1].z, frame.view_proj[2].z)),
        frame.clip_opts.z > 0.5,
    );
    let key_dir = normalize(frame.light_dir.xyz);

    let backface_red = !eff_front && frame.view_flags.y > 0.5;
    var base = select(in.color.rgb, BACKFACE_COLOR, backface_red);
    if (!eff_front && !backface_red && clip_cnt > 0u && frame.clip_opts.x > 0.5) {
        base = mix(base, vec3<f32>(0.76, 0.34, 0.28), 0.55);
    }

    var lit: vec3<f32>;
    if (abs(style - 3.0) < 0.25) {
        // McNeel Rhino3D Arctic mode: grey plaster sculpted by sky dome + GTAO pass, the Session Viewer's solids (about 0.8).
        let chalk = select(vec3<f32>(0.865, 0.865, 0.858), base, (in.flags & 256u) != 0u || backface_red);
        let sky = 0.5 + 0.5 * n.z;
        let key = max(dot(n, key_dir), 0.0);
        let fill = max(dot(n, normalize(vec3<f32>(-key_dir.x, -key_dir.y, 0.35))), 0.0);
        let dome = 0.68 + 0.18 * sky + 0.11 * key + 0.05 * fill;
        lit = chalk * min(dome, 1.0);
    } else if (frame.view_flags.x < 0.5) {
        lit = base;
    } else {
        let ndl = max(dot(n, key_dir), 0.0);
        let fill_dir = normalize(vec3<f32>(-key_dir.x, -key_dir.y, 0.45));
        let fill = max(dot(n, fill_dir), 0.0) * 0.22;
        let hemi = mix(0.30, 0.50, 0.5 + 0.5 * n.z);
        let half_v = normalize(key_dir + view_dir);
        let spec = pow(max(dot(n, half_v), 0.0), 28.0) * 0.09;
        lit = base * (hemi + 0.52 * ndl + fill) + vec3<f32>(spec);
    }

    if ((in.flags & 1u) != 0u) {
        lit = mix(lit, vec3<f32>(0.92, 0.58, 0.14), 0.42);
    } else if ((in.flags & 2u) != 0u) {
        lit = mix(lit, vec3<f32>(0.15, 0.62, 0.78), 0.28);
    }

    if (abs(style - 4.0) < 0.25) {
        let fresnel = pow(1.0 - clamp(dot(n, view_dir), 0.0, 1.0), 2.0);
        alpha = clamp(0.32 + 0.35 * fresnel, 0.25, 0.78);
    }
    return vec4<f32>(clamp(lit, vec3<f32>(0.0), vec3<f32>(1.0)), alpha);
}

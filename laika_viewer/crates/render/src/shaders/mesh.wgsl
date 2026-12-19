// Studio & Arctic solid triangle shading (`mesh.wgsl`), composed after `common.wgsl`.

const BACKFACE_COLOR: vec3<f32> = vec3<f32>(0.80, 0.05, 0.05);
const OCT_NO_NORMAL: u32 = 0x80008000u;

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

fn oct32_decode(packed: u32) -> vec3<f32> {
    if (packed == OCT_NO_NORMAL) {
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

@vertex
fn vs_main(v: VsIn) -> VsOut {
    return mesh_vertex(v);
}

// The same vertex pulled from the GPU scene v2 pool (`pull.wgsl`).
@vertex
fn vs_pull(@builtin(vertex_index) i: u32) -> VsOut {
    let p = pulled(i);
    return mesh_vertex(VsIn(p.pos, p.normal_oct, p.color_rgba, p.object_row));
}

fn mesh_vertex(v: VsIn) -> VsOut {
    let inst = instances[v.object_row];
    var out: VsOut;
    if ((inst.flags & FLAG_CULLED_SOLID) != 0u) {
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
    out.color = select(v_col, inst.tint_rgba, (inst.flags & FLAG_FACE_OVERRIDE) != 0u);
    out.flags = inst.flags;
    out.mirrored = select(0u, 1u, det < 0.0);
    out.obj_alpha = select(-1.0, inst.reserved.x, (inst.flags & FLAG_ALPHA_OVERRIDE) != 0u);
    return out;
}

@fragment
fn fs_main(in: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    if (!clip_planes_ok(in.world_rel)) {
        discard;
    }
    let clip_cnt = min(u32(round(frame.cplane_origin.w)), 6u);
    let eff_front = front != (in.mirrored != 0u);
    let style = frame.eye_rel.w;
    var alpha = select(in.color.a * frame.light_dir.w, in.obj_alpha, in.obj_alpha >= 0.0);
    let cull_closed_back = !eff_front && (in.flags & FLAG_CLOSED_SOLID) != 0u;
    if (cull_closed_back && alpha < 0.999 && abs(style - 4.0) > 0.25 && clip_cnt == 0u) {
        discard;
    }

    var n = normalize(in.world_nrm);
    if (!eff_front) {
        n = -n;
    }
    let ortho_fwd = vec3<f32>(frame.view_proj[0].z, frame.view_proj[1].z, frame.view_proj[2].z);
    let view_dir = select(
        normalize(frame.eye_rel.xyz - in.world_rel),
        normalize(ortho_fwd),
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
        let keep_color = (in.flags & FLAG_AUTHORED_COLOR) != 0u || backface_red;
        let chalk = select(vec3<f32>(0.865, 0.865, 0.858), base, keep_color);
        lit = chalk * mix(0.72, 1.0, 0.5 + 0.5 * n.z);
    } else if (frame.view_flags.x < 0.5) {
        lit = base;
    } else {
        let ndl = max(dot(n, key_dir), 0.0);
        let fill_dir = normalize(vec3<f32>(-key_dir.x, -key_dir.y, 0.45));
        let fill = max(dot(n, fill_dir), 0.0) * 0.22;
        let hemi = mix(0.30, 0.50, 0.5 + 0.5 * n.z);
        let spec = pow(max(dot(n, normalize(key_dir + view_dir)), 0.0), 28.0) * 0.09;
        lit = base * (hemi + 0.52 * ndl + fill) + vec3<f32>(spec);
    }

    if ((in.flags & FLAG_SELECTED) != 0u) {
        lit = mix(lit, vec3<f32>(1.0, 0.95, 0.08), 0.70);
    } else if ((in.flags & FLAG_HOVERED) != 0u) {
        lit = mix(lit, vec3<f32>(0.15, 0.62, 0.78), 0.28);
    }
    if (abs(style - 4.0) < 0.25) {
        let fresnel = pow(1.0 - clamp(dot(n, view_dir), 0.0, 1.0), 2.0);
        alpha = clamp(0.32 + 0.35 * fresnel, 0.25, 0.78);
    }
    return vec4<f32>(clamp(lit, vec3<f32>(0.0), vec3<f32>(1.0)), alpha);
}

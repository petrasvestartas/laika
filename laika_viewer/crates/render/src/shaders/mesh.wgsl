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
    @location(4) @interpolate(flat) own_color: f32,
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
    let adj0 = cross(c1, c2);
    let adj1 = cross(c2, c0);
    let adj2 = cross(c0, c1);
    let world = adj0 * n.x + adj1 * n.y + adj2 * n.z;
    let len = length(world);
    return select(vec3<f32>(0.0, 0.0, 1.0), world / len, len > 1.0e-8);
}

@vertex
fn vs_main(v: VsIn) -> VsOut {
    let inst = instances[v.object_row];
    var out: VsOut;
    if ((inst.flags & 12u) != 0u) {
        // Hidden (4) or wireframe-only (8): collapse triangle offscreen.
        out.clip_pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.world_rel = vec3<f32>(0.0);
        out.world_nrm = vec3<f32>(0.0, 0.0, 1.0);
        out.color = vec4<f32>(0.0);
        out.flags = inst.flags;
        out.own_color = 0.0;
        return out;
    }
    let rot_pos = (inst.model * vec4<f32>(v.pos, 1.0)).xyz;
    let world_rel = rot_pos + translations[v.object_row].xyz;
    out.clip_pos = frame.view_proj * vec4<f32>(world_rel, 1.0);
    out.world_rel = world_rel;
    out.world_nrm = cofactor_normal(inst.model, oct32_decode(v.normal_oct));
    out.color = unpack_rgba8(v.color_rgba) * inst.tint_rgba;
    out.flags = inst.flags;
    out.own_color = inst.reserved.y;
    return out;
}

@fragment
fn fs_main(in: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    if (frame.cplane_origin.w > 0.5) {
        let sd = dot(frame.section_plane.xyz, in.world_rel) + frame.section_plane.w;
        if (sd < 0.0) {
            discard;
        }
    }

    var n = normalize(in.world_nrm);
    if (!front) {
        n = -n;
    }
    let view_dir = normalize(frame.eye_rel.xyz - in.world_rel);
    let key_dir = normalize(frame.light_dir.xyz);
    let style = frame.eye_rel.w;

    var base = in.color.rgb;
    if (!front && frame.cplane_origin.w > 0.5) {
        // Cool architectural cut-backface tone when sliced by a section plane.
        base = mix(base, vec3<f32>(0.76, 0.34, 0.28), 0.55);
    }

    var lit: vec3<f32>;
    if (abs(style - 3.0) < 0.25) {
        // Arctic: light-grey chalk (or the object's own colour) under a soft sky dome only;
        // `pow(sky, 1 / 2.2)` applies the linear `0.72..1.0` sky to display-encoded colour.
        let chalk = mix(vec3<f32>(0.916), base, in.own_color);
        let sky = mix(0.72, 1.0, 0.5 + 0.5 * n.z);
        lit = chalk * pow(sky, 0.454545);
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

    var alpha = in.color.a * frame.light_dir.w;
    if (abs(style - 4.0) < 0.25) {
        let fresnel = pow(1.0 - clamp(dot(n, view_dir), 0.0, 1.0), 2.0);
        alpha = clamp(0.32 + 0.35 * fresnel, 0.25, 0.78);
    }
    return vec4<f32>(clamp(lit, vec3<f32>(0.0), vec3<f32>(1.0)), alpha);
}

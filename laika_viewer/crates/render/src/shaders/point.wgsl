// Potree world-spaced PointCloud splats (pixel-snapped discs + two-sided Lambert)
// and standalone CAD Point markers (smooth ringed billboards, alpha = 0.5 EDL bypass).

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
    @location(1) @interpolate(flat) color: vec4<f32>,
    @location(2) @interpolate(flat) center: vec2<i32>,
    @location(3) @interpolate(flat) rr: f32,
    @location(4) @interpolate(flat) is_cloud: u32,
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

fn cofactor_normal(m: mat4x4<f32>, n: vec3<f32>) -> vec3<f32> {
    let c0 = m[0].xyz;
    let c1 = m[1].xyz;
    let c2 = m[2].xyz;
    let world = cross(c1, c2) * n.x + cross(c2, c0) * n.y + cross(c0, c1) * n.z;
    let len = length(world);
    return select(vec3<f32>(0.0, 0.0, 1.0), world / len, len > 1.0e-8);
}

fn culled_dot() -> VsOut {
    var out: VsOut;
    out.clip_pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    return out;
}

@vertex
fn vs_main(d: DotIn) -> VsOut {
    let inst = instances[d.object_row];
    if ((inst.flags & 4u) != 0u || d.corner >= 6u) {
        return culled_dot();
    }
    let world_rel = (inst.model * vec4<f32>(d.pos, 1.0)).xyz + translations[d.object_row].xyz;
    if ((inst.flags & 32u) == 0u) {
        let clip_cnt = min(u32(round(frame.cplane_origin.w)), 6u);
        for (var i = 0u; i < clip_cnt; i++) {
            let pl = frame.clip_planes[i];
            let slack = CLIP_SLACK * (abs(world_rel.x) + abs(world_rel.y) + abs(world_rel.z) + abs(pl.w));
            if (dot(pl.xyz, world_rel) + pl.w - slack < 0.0) {
                return culled_dot();
            }
        }
    }
    let c = frame.view_proj * vec4<f32>(world_rel, 1.0);
    if (c.w <= 1.0e-5) {
        return culled_dot();
    }
    let ndc = c.xyz / c.w;
    if (ndc.z <= 0.0 || ndc.z > 1.0) {
        return culled_dot();
    }
    let vp = max(frame.viewport_px.xy, vec2<f32>(1.0, 1.0));
    var out: VsOut;
    var col = select(unpack_rgba8(d.color_rgba), inst.tint_rgba, (inst.flags & 256u) != 0u);

    if (d.radius_px < 0.0) {
        let base_px = select(max(inst.point_size_px, 0.25), 3.0, abs(inst.point_size_px - 1.0) < 1.0e-3);
        let eff_px = base_px * max(frame.view_flags.w, 0.25);
        let r_min = max(0.5 * eff_px, 0.5);
        let mscale = max(length(inst.model[0].xyz), 1.0e-5);
        let world_r = (-d.radius_px) * mscale * (eff_px / 6.0);
        let proj_y = length(vec3<f32>(frame.view_proj[0].y, frame.view_proj[1].y, frame.view_proj[2].y));
        let rad = clamp(world_r * proj_y * (0.5 * vp.y) / max(c.w, 1.0e-5), r_min, 8.0);
        let sx = (ndc.x * 0.5 + 0.5) * vp.x;
        let sy = (0.5 - ndc.y * 0.5) * vp.y;
        if (sx < -rad || sy < -rad || sx >= vp.x + rad || sy >= vp.y + rad) {
            return culled_dot();
        }
        let px_i = vec2<i32>(i32(sx), i32(sy));
        let ir = i32(ceil(rad - 0.5));
        let corner_rr = 2.0 * f32(ir * ir) - 0.001;
        let lo = vec2<f32>(f32(px_i.x - ir), f32(px_i.y - ir));
        let hi = vec2<f32>(f32(px_i.x + ir + 1), f32(px_i.y + ir + 1));
        let right = d.corner == 1u || d.corner == 4u || d.corner == 5u;
        let bottom = d.corner == 2u || d.corner == 3u || d.corner == 5u;
        let p = vec2<f32>(select(lo.x, hi.x, right), select(lo.y, hi.y, bottom));
        out.clip_pos = vec4<f32>(p.x / vp.x * 2.0 - 1.0, 1.0 - p.y / vp.y * 2.0, ndc.z, 1.0);
        out.uv = vec2<f32>(0.0);
        out.center = px_i;
        out.rr = select(rad * rad, min(rad * rad, corner_rr), ir >= 1);
        out.is_cloud = 1u;
        if (d.normal_oct != 0x80008001u && d.normal_oct != 0x80008000u && frame.view_flags.x > 0.5) {
            let nw = cofactor_normal(inst.model, oct32_decode(d.normal_oct));
            let lambert = 0.25 + 0.75 * abs(dot(nw, normalize(frame.light_dir.xyz)));
            col = vec4<f32>(col.rgb * lambert, 1.0);
        } else {
            col = vec4<f32>(col.rgb, 1.0);
        }
    } else {
        let qx = select(-1.0, 1.0, d.corner == 1u || d.corner == 2u || d.corner == 4u);
        let qy = select(-1.0, 1.0, d.corner == 2u || d.corner == 4u || d.corner == 5u);
        let quad = vec2<f32>(qx, qy);
        let dpr = clamp(abs(frame.view_flags.z), 1.0, 4.0);
        let rad = clamp(d.radius_px * max(frame.view_flags.w, 0.25), 2.5, 32.0) * dpr;
        out.clip_pos = vec4<f32>(ndc.xy + quad * rad / (0.5 * vp), min(ndc.z + 3.0e-5, 1.0), 1.0);
        out.uv = quad;
        out.center = vec2<i32>(0);
        out.rr = 0.0;
        out.is_cloud = 0u;
    }

    if ((inst.flags & 1u) != 0u) {
        col = vec4<f32>(1.0, 1.0, 0.0, 1.0);
    } else if ((inst.flags & 2u) != 0u) {
        col = vec4<f32>(mix(col.rgb, vec3<f32>(0.25, 0.72, 1.0), 0.65), 1.0);
    }
    out.color = col;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if (in.is_cloud != 0u) {
        let q = vec2<i32>(floor(in.clip_pos.xy));
        let dd = q - in.center;
        if (f32(dd.x * dd.x + dd.y * dd.y) > in.rr) {
            discard;
        }
        return in.color;
    }
    let r = length(in.uv);
    if (r > 1.0) {
        discard;
    }
    let ring = smoothstep(0.58, 0.74, r);
    let rgb = mix(in.color.rgb, vec3<f32>(0.10, 0.11, 0.13), ring);
    return vec4<f32>(rgb, 0.5);
}

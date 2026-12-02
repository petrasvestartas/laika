// GPU vertex-shader rational Cox-de Boor NURBS surface evaluator (`order <= 8`),
// computing exact analytical positions S(u,v) and normals normalize(Su x Sv) per quad corner
// with zero VBO/IBO memory expansion.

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

struct GpuSurfaceSpan {
    prefix_quads: u32,
    steps_u: u32,
    steps_v: u32,
    cv_offset: u32,
    cv_stride_u: u32,
    knot_u_offset: u32,
    knot_v_offset: u32,
    orders: u32,
    u0: f32,
    u1: f32,
    v0: f32,
    v1: f32,
    object_row: u32,
    color_rgba: u32,
    sub_id: u32,
    flags: u32,
};

@group(0) @binding(0) var<uniform> frame: FrameUniform;
@group(0) @binding(1) var<storage, read> instances: array<InstanceRow>;
@group(0) @binding(2) var<storage, read> translations: array<vec4<f32>>;

@group(1) @binding(0) var<storage, read> nurbs_cvs: array<vec4<f32>>;
@group(1) @binding(1) var<storage, read> nurbs_knots: array<f32>;
@group(1) @binding(3) var<storage, read> nurbs_surfaces: array<GpuSurfaceSpan>;

const CLIP_SLACK: f32 = 7.62939453125e-6;
const BACKFACE_COLOR: vec3<f32> = vec3<f32>(0.80, 0.05, 0.05);

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_rel: vec3<f32>,
    @location(1) world_nrm: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) @interpolate(flat) flags: u32,
    @location(4) @interpolate(flat) mirrored: u32,
    @location(5) @interpolate(flat) obj_alpha: f32,
};

struct Basis8 {
    b: array<f32, 8>,
    db: array<f32, 8>,
};

fn unpack_rgba8(c: u32) -> vec4<f32> {
    return vec4<f32>(f32(c & 0xffu), f32((c >> 8u) & 0xffu), f32((c >> 16u) & 0xffu), f32((c >> 24u) & 0xffu)) / 255.0;
}

fn cofactor_normal(m: mat4x4<f32>, n: vec3<f32>) -> vec3<f32> {
    let c0 = m[0].xyz; let c1 = m[1].xyz; let c2 = m[2].xyz;
    let world = cross(c1, c2) * n.x + cross(c2, c0) * n.y + cross(c0, c1) * n.z;
    let len = length(world);
    return select(vec3<f32>(0.0, 0.0, 1.0), world / len, len > 1.0e-8);
}

fn find_surface_span(quad_idx: u32) -> u32 {
    var lo = 0u;
    var hi = arrayLength(&nurbs_surfaces);
    while (lo + 1u < hi) {
        let mid = (lo + hi) >> 1u;
        if (quad_idx < nurbs_surfaces[mid - 1u].prefix_quads) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    return lo;
}

fn cox_de_boor(knot_off: u32, order: u32, t: f32) -> Basis8 {
    var out: Basis8;
    var left: array<f32, 8>;
    var right: array<f32, 8>;
    let ord = clamp(order, 2u, 8u);
    let deg = ord - 1u;
    let off = knot_off + ord - 2u;
    out.b[0] = 1.0;
    for (var j = 1u; j < ord; j++) {
        left[j] = t - nurbs_knots[off + 1u - j];
        right[j] = nurbs_knots[off + j] - t;
        var saved = 0.0;
        var dsaved = 0.0;
        for (var r = 0u; r < j; r++) {
            let denom = right[r + 1u] + left[j - r];
            let temp = select(0.0, out.b[r] / denom, abs(denom) > 1.0e-20);
            if (j == deg) {
                let term = f32(deg) * temp;
                out.db[r] = dsaved - term;
                dsaved = term;
            }
            out.b[r] = saved + right[r + 1u] * temp;
            saved = left[j - r] * temp;
        }
        if (j == deg) {
            out.db[deg] = dsaved;
        }
        out.b[j] = saved;
    }
    return out;
}

struct SurfSample {
    pos: vec3<f32>,
    raw_nrm: vec3<f32>,
};

fn eval_srf_uv(sp: GpuSurfaceSpan, u: f32, v: f32) -> SurfSample {
    let ou = clamp(sp.orders & 0xffffu, 2u, 8u);
    let ov = clamp(sp.orders >> 16u, 2u, 8u);
    let bu = cox_de_boor(sp.knot_u_offset, ou, u);
    let bv = cox_de_boor(sp.knot_v_offset, ov, v);
    var s = vec4<f32>(0.0);
    var su = vec4<f32>(0.0);
    var sv = vec4<f32>(0.0);
    for (var i = 0u; i < ou; i++) {
        let row = sp.cv_offset + i * sp.cv_stride_u;
        for (var j = 0u; j < ov; j++) {
            let cv = nurbs_cvs[row + j];
            s += (bu.b[i] * bv.b[j]) * cv;
            su += (bu.db[i] * bv.b[j]) * cv;
            sv += (bu.b[i] * bv.db[j]) * cv;
        }
    }
    let w = select(1.0, s.w, abs(s.w) > 1.0e-12);
    let iw = 1.0 / w;
    let iw2 = iw * iw;
    let du = (su.xyz * w - s.xyz * su.w) * iw2;
    let dv = (sv.xyz * w - s.xyz * sv.w) * iw2;
    return SurfSample(s.xyz * iw, cross(du, dv));
}

@vertex
fn vs_main(@builtin(vertex_index) corner: u32, @builtin(instance_index) quad_idx: u32) -> VsOut {
    let sp_idx = find_surface_span(quad_idx);
    let sp = nurbs_surfaces[sp_idx];
    let inst = instances[sp.object_row];
    var out: VsOut;
    if ((inst.flags & 44u) != 0u || corner >= 6u) {
        out.clip_pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.flags = inst.flags;
        out.obj_alpha = -1.0;
        return out;
    }
    let prev_q = select(0u, nurbs_surfaces[sp_idx - 1u].prefix_quads, sp_idx > 0u);
    let local_q = quad_idx - prev_q;
    let nv = max(sp.steps_v, 1u);
    let iu_base = local_q / nv;
    let iv_base = local_q - iu_base * nv;
    let du_c = array<u32, 6>(0u, 1u, 1u, 0u, 1u, 0u);
    let dv_c = array<u32, 6>(0u, 0u, 1u, 0u, 1u, 1u);
    let fu = f32(iu_base + du_c[corner]) / f32(max(sp.steps_u, 1u));
    let fv = f32(iv_base + dv_c[corner]) / f32(nv);
    let u = sp.u0 + (sp.u1 - sp.u0) * fu;
    let v = sp.v0 + (sp.v1 - sp.v0) * fv;

    let smp = eval_srf_uv(sp, u, v);
    var ln = smp.raw_nrm;
    var nlen = length(ln);
    if (nlen <= 1.0e-8) {
        let un = u + (0.5 * (sp.u0 + sp.u1) - u) * 1.0e-3;
        let vn = v + (0.5 * (sp.v0 + sp.v1) - v) * 1.0e-3;
        ln = eval_srf_uv(sp, un, vn).raw_nrm;
        nlen = length(ln);
    }
    let local_n = select(vec3<f32>(0.0, 0.0, 1.0), ln / nlen, nlen > 1.0e-8);

    let world_rel = (inst.model * vec4<f32>(smp.pos, 1.0)).xyz + translations[sp.object_row].xyz;
    let det = dot(inst.model[0].xyz, cross(inst.model[1].xyz, inst.model[2].xyz));
    out.clip_pos = frame.view_proj * vec4<f32>(world_rel, 1.0);
    out.world_rel = world_rel;
    out.world_nrm = cofactor_normal(inst.model, local_n);
    let v_col = unpack_rgba8(sp.color_rgba) * inst.tint_rgba;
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
        if (dot(pl.xyz, in.world_rel) + pl.w - slack < 0.0) { discard; }
    }
    let eff_front = front != (in.mirrored != 0u);
    let style = frame.eye_rel.w;
    var alpha = select(in.color.a * frame.light_dir.w, in.obj_alpha, in.obj_alpha >= 0.0);
    var n = normalize(in.world_nrm);
    if (!eff_front) { n = -n; }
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
        let chalk = select(vec3<f32>(0.865, 0.865, 0.858), base, (in.flags & 2304u) != 0u || backface_red);
        lit = chalk * mix(0.72, 1.0, 0.5 + 0.5 * n.z);
    } else if (frame.view_flags.x < 0.5) {
        lit = base;
    } else {
        let ndl = max(dot(n, key_dir), 0.0);
        let fill = max(dot(n, normalize(vec3<f32>(-key_dir.x, -key_dir.y, 0.45))), 0.0) * 0.22;
        let hemi = mix(0.30, 0.50, 0.5 + 0.5 * n.z);
        let spec = pow(max(dot(n, normalize(key_dir + view_dir)), 0.0), 28.0) * 0.09;
        lit = base * (hemi + 0.52 * ndl + fill) + vec3<f32>(spec);
    }
    if ((in.flags & 1u) != 0u) { lit = mix(lit, vec3<f32>(1.0, 0.95, 0.08), 0.70); }
    else if ((in.flags & 2u) != 0u) { lit = mix(lit, vec3<f32>(0.15, 0.62, 0.78), 0.28); }
    if (abs(style - 4.0) < 0.25) {
        let fresnel = pow(1.0 - clamp(dot(n, view_dir), 0.0, 1.0), 2.0);
        alpha = clamp(0.32 + 0.35 * fresnel, 0.25, 0.78);
    }
    return vec4<f32>(clamp(lit, vec3<f32>(0.0), vec3<f32>(1.0)), alpha);
}

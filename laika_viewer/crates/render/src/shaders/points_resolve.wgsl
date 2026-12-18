// Full-screen resolve of the compute point buffer, composed after `common.wgsl` and `point.wgsl`.
// Each pixel holds `(id, depth bits)`; the winning marker is read from one of four bound marker
// chunks and shaded with `dot_color`, and its depth goes to `frag_depth` so EDL, section caps and
// ribbons see the points exactly as they see splats.

struct ResolveParams {
    width: u32,
    first_id: u32,
    chunk_len: u32,
    end_id: u32,
};

// `MarkerDot` (`32 B`): position, radius, colour, normal, object row, sub id.
struct Dot {
    pos: vec3<f32>,
    radius_px: f32,
    color_rgba: u32,
    normal_oct: u32,
    object_row: u32,
    sub_id: u32,
};

@group(1) @binding(0) var<uniform> rv: ResolveParams;
@group(1) @binding(1) var<storage, read> pix: array<vec2<u32>>;
@group(1) @binding(2) var<storage, read> dots0: array<Dot>;
@group(1) @binding(3) var<storage, read> dots1: array<Dot>;
@group(1) @binding(4) var<storage, read> dots2: array<Dot>;
@group(1) @binding(5) var<storage, read> dots3: array<Dot>;

struct ResolveOut {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

@vertex
fn vs_resolve(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

fn chunk_dot(slot: u32, i: u32) -> Dot {
    switch slot {
        case 0u: { return dots0[i]; }
        case 1u: { return dots1[i]; }
        case 2u: { return dots2[i]; }
        default: { return dots3[i]; }
    }
}

@fragment
fn fs_resolve(@builtin(position) frag: vec4<f32>) -> ResolveOut {
    let q = vec2<u32>(frag.xy);
    let v = pix[q.y * rv.width + q.x];
    if (v.y == 0u || v.x < rv.first_id || v.x >= rv.end_id) {
        discard;
    }
    let k = v.x - rv.first_id;
    let d = chunk_dot(k / rv.chunk_len, k % rv.chunk_len);
    let inst = instances[d.object_row];
    return ResolveOut(dot_color(inst, d.color_rgba, d.normal_oct, true), bitcast<f32>(v.y));
}

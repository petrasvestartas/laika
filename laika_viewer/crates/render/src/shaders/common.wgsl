// Shared per-frame uniform, instance row, bitmask flags, normal cofactor, and clip-plane helpers.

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

const FLAG_SELECTED: u32 = 1u;
const FLAG_HOVERED: u32 = 2u;
const FLAG_HIDDEN: u32 = 4u;
const FLAG_WIREFRAME_ONLY: u32 = 8u;
const FLAG_CONTACT: u32 = 16u;
const FLAG_CLIPPING_PLANE: u32 = 32u;
const FLAG_CLOSED_SOLID: u32 = 64u;
const FLAG_ALPHA_OVERRIDE: u32 = 128u;
const FLAG_FACE_OVERRIDE: u32 = 256u;
const FLAG_EDGE_OVERRIDE: u32 = 512u;
const FLAG_POINT_CLOUD: u32 = 1024u;
const FLAG_NODE_COLOR: u32 = 2048u;
const FLAG_CULLED_SOLID: u32 = 44u;
const FLAG_AUTHORED_COLOR: u32 = 2304u;

const CLIP_SLACK: f32 = 7.62939453125e-6;

fn unpack_rgba8(c: u32) -> vec4<f32> {
    return vec4<f32>(
        f32(c & 0xffu),
        f32((c >> 8u) & 0xffu),
        f32((c >> 16u) & 0xffu),
        f32((c >> 24u) & 0xffu),
    ) / 255.0;
}

fn cofactor_normal(m: mat4x4<f32>, n: vec3<f32>) -> vec3<f32> {
    let c0 = m[0].xyz;
    let c1 = m[1].xyz;
    let c2 = m[2].xyz;
    let world = cross(c1, c2) * n.x + cross(c2, c0) * n.y + cross(c0, c1) * n.z;
    let len = length(world);
    return select(vec3<f32>(0.0, 0.0, 1.0), world / len, len > 1.0e-8);
}

// Brightness of a surface with unit normal `n`: 0.55 edge-on to the light, 1.0 facing it. `abs`
// lights both sides alike, so a flipped face is never dark.
fn soft_light(n: vec3<f32>) -> f32 {
    return 0.55 + 0.45 * abs(dot(n, frame.light_dir.xyz));
}

fn clip_planes_ok(world_rel: vec3<f32>) -> bool {
    let clip_cnt = min(u32(round(frame.cplane_origin.w)), 6u);
    for (var i = 0u; i < clip_cnt; i++) {
        let pl = frame.clip_planes[i];
        let mag = abs(world_rel.x) + abs(world_rel.y) + abs(world_rel.z) + abs(pl.w);
        if (dot(pl.xyz, world_rel) + pl.w - CLIP_SLACK * mag < 0.0) {
            return false;
        }
    }
    return true;
}

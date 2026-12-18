// Point batches and octree nodes: Arvo world boxes, reverse-Z frustum planes and projected
// node spacing for the compute rasterizer and the GPU LOD, composed after `common.wgsl`.

// `128` consecutive points of one node: local box, first point of its chunk, `node | (count - 1) << 24`.
struct PointBatch {
    lo: vec3<f32>,
    first: u32,
    hi: vec3<f32>,
    node_count: u32,
};

// Level-ordered octree node: local box, object row, parent index, LOD spacing (mm), point count,
// the negative world spacing `point.wgsl` sizes splats with, and its depth.
struct CloudNode {
    lo: vec3<f32>,
    row: u32,
    hi: vec3<f32>,
    parent: u32,
    spacing: f32,
    count: u32,
    radius: f32,
    level: u32,
};

// Per-chunk uniform of the compaction and raster passes.
struct RasterParams {
    size: vec2<u32>,
    batch_count: u32,
    base: u32,
    flags: u32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
};

const RASTER_DEPTH_TEST: u32 = 1u;
const RASTER_STATS: u32 = 2u;

struct WorldBox {
    lo: vec3<f32>,
    hi: vec3<f32>,
};

const NO_PARENT: u32 = 0xffffffffu;
// `cloud_splat` clamps splats to `8 px`; one more pixel covers its integer snap.
const SPLAT_MARGIN_PX: f32 = 9.0;

// Arvo: each world axis takes the smaller and larger of every column times the box extent.
fn world_box(lo: vec3<f32>, hi: vec3<f32>, row: u32) -> WorldBox {
    var m = instances[row].model;
    var a = translations[row].xyz;
    var b = a;
    for (var k = 0; k < 3; k++) {
        let e0 = m[k].xyz * lo[k];
        let e1 = m[k].xyz * hi[k];
        a += min(e0, e1);
        b += max(e0, e1);
    }
    return WorldBox(a, b);
}

fn vp_row(r: u32) -> vec4<f32> {
    let m = frame.view_proj;
    return vec4<f32>(m[0][r], m[1][r], m[2][r], m[3][r]);
}

// Gribb-Hartmann planes: four sides widened by the splat margin, and the reverse-Z near plane
// `z <= w`. The infinite far plane culls nothing. A box is out when its corner farthest along
// some plane normal is still behind it.
fn box_outside(w: WorldBox) -> bool {
    let vp = max(frame.viewport_px.xy, vec2<f32>(1.0, 1.0));
    let grow = vec2<f32>(1.0) + 2.0 * SPLAT_MARGIN_PX / vp;
    let r0 = vp_row(0u);
    let r1 = vp_row(1u);
    let r3 = vp_row(3u);
    var planes = array<vec4<f32>, 5>(
        r3 * grow.x + r0,
        r3 * grow.x - r0,
        r3 * grow.y + r1,
        r3 * grow.y - r1,
        r3 - vp_row(2u),
    );
    for (var i = 0; i < 5; i++) {
        let p = planes[i];
        let v = select(w.lo, w.hi, p.xyz >= vec3<f32>(0.0));
        if (dot(p.xyz, v) + p.w < 0.0) {
            return true;
        }
    }
    return false;
}

// Hi-Z occlusion hook: return `true` when a depth pyramid proves the box hidden. No pyramid is
// bound yet, so every box passes.
fn box_occluded(w: WorldBox) -> bool {
    return false;
}

// Node spacing in pixels at its nearest corner: the same `world · proj_y · h/2 / w` scale that
// `cloud_splat` applies to a splat radius. A box reaching behind the eye counts as infinite.
fn spacing_px(n: CloudNode) -> f32 {
    let inst = instances[n.row];
    let t = translations[n.row].xyz;
    var min_w = 3.0e38;
    for (var k = 0u; k < 8u; k++) {
        let pick = vec3<bool>((k & 1u) != 0u, (k & 2u) != 0u, (k & 4u) != 0u);
        let wp = (inst.model * vec4<f32>(select(n.lo, n.hi, pick), 1.0)).xyz + t;
        min_w = min(min_w, (frame.view_proj * vec4<f32>(wp, 1.0)).w);
    }
    if (min_w <= 1.0e-5) {
        return 3.0e38;
    }
    let m = frame.view_proj;
    let proj_y = length(vec3<f32>(m[0].y, m[1].y, m[2].y));
    let mscale = max(length(inst.model[0].xyz), 1.0e-5);
    return n.spacing * mscale * proj_y * 0.5 * frame.viewport_px.y / min_w;
}

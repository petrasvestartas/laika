// Screen-space silhouette outline (`outline.wgsl`), an exact separable distance transform:
// 1. `fs_rows`: per pixel, the horizontal distance `|dx|` to the nearest covered (`z > 0`) pixel.
// 2. `fs_outline`: the Euclidean minimum over `dy` of `dx(y + dy)^2 + dy^2`, inked black outside
//    the solids with a one-pixel `smoothstep` rim (`1 - smoothstep(r - 0.5, r + 0.5, d)`), plus
//    the solids' own boundary pixels.

struct OutlineUniform {
    params: vec4<f32>, // [radius_px, width_px, height_px, reach_px]
};

@group(0) @binding(0) var depth_tex: texture_depth_2d;
@group(0) @binding(1) var<uniform> ubo: OutlineUniform;
@group(0) @binding(2) var rows_tex: texture_2d<f32>;

// Rows store `|dx| / 255`; `1.0` marks "no solid within reach" (`reach <= 13 px`).
const FAR: f32 = 255.0;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    return vec4<f32>(p[i], 0.0, 1.0);
}

fn dims() -> vec2<i32> {
    return max(vec2<i32>(ubo.params.yz), vec2<i32>(1));
}

fn covered(c: vec2<i32>) -> bool {
    if (any(c < vec2<i32>(0)) || any(c >= dims())) {
        return false;
    }
    return textureLoad(depth_tex, c, 0) > 0.0;
}

@fragment
fn fs_rows(@builtin(position) pos: vec4<f32>) -> @location(0) f32 {
    let c = vec2<i32>(pos.xy);
    let reach = i32(ubo.params.w);
    var best = FAR;
    for (var dx = 0; dx <= reach; dx++) {
        if (covered(c + vec2<i32>(dx, 0)) || covered(c - vec2<i32>(dx, 0))) {
            best = f32(dx);
            break;
        }
    }
    return best / 255.0;
}

@fragment
fn fs_outline(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = vec2<i32>(pos.xy);
    if (covered(c)) {
        // The silhouette pixel itself is inked too, so the line straddles the true edge.
        let o = vec2<i32>(1, 0);
        let inside = covered(c + o) && covered(c - o) && covered(c + o.yx) && covered(c - o.yx);
        if (inside) {
            discard;
        }
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    let reach = i32(ubo.params.w);
    var d2 = FAR * FAR;
    for (var dy = -reach; dy <= reach; dy++) {
        let q = c + vec2<i32>(0, dy);
        if (q.y < 0 || q.y >= dims().y) {
            continue;
        }
        let dx = textureLoad(rows_tex, q, 0).x * 255.0;
        d2 = min(d2, dx * dx + f32(dy * dy));
    }
    let r = ubo.params.x;
    let alpha = 1.0 - smoothstep(r - 0.5, r + 0.5, sqrt(d2));
    if (alpha <= 0.0) {
        discard;
    }
    return vec4<f32>(0.0, 0.0, 0.0, alpha);
}

// Analytical unit-pixel-square `box_cdf` / `band_area` AA coverage, Reverse-Z `plane_z`
// tangent-plane depth straddle, and signed triangle distance for strokes and NURBS curves.

const FILTER_REACH: f32 = 0.70711;

fn biased_ndc_z(clip: vec4<f32>, scale: f32) -> f32 {
    if (abs(clip.w - 1.0) < 1.0e-4) {
        return min(clip.z + 5.0e-6 * scale, 1.0);
    }
    return min((clip.z / max(clip.w, 1.0e-5)) * (1.0 + 3.5e-5 * scale), 1.0);
}

fn box_cdf(t: f32, hi: f32, lo: f32, m: f32, q: f32) -> f32 {
    let s = clamp(t, -hi, hi);
    let e = hi - abs(s);
    let tail = select(e * e / q, 1.0 - e * e / q, s > 0.0);
    return select(tail, 0.5 + s / m, abs(s) <= lo);
}

fn band_area(d: f32, hw: f32, g: vec2<f32>) -> f32 {
    let a = abs(g.x);
    let b = abs(g.y);
    let hi = 0.5 * (a + b);
    let lo = 0.5 * abs(a - b);
    let m = max(max(a, b), 1.0e-6);
    let q = max(2.0 * a * b, 1.0e-6);
    return box_cdf(hw - d, hi, lo, m, q) + box_cdf(hw + d, hi, lo, m, q) - 1.0;
}

fn load_depth_px(tex: texture_depth_2d, q: vec2<i32>, dims: vec2<i32>) -> f32 {
    let clamped = clamp(q, vec2<i32>(0), max(dims - vec2<i32>(1), vec2<i32>(0)));
    return textureLoad(tex, clamped, 0);
}

fn axis_grad(z0: f32, z_out: f32, z_in: f32, s: i32, jump: f32) -> f32 {
    if (z_out <= 0.0 || abs(z_out - z0) >= jump) {
        return 0.0;
    }
    let df = z_out - z0;
    if (df >= 0.0) {
        return df * f32(s);
    }
    let db = z0 - z_in;
    if (z_in <= 0.0 || db >= 0.0 || abs(db) >= jump) {
        return 0.0;
    }
    return max(df, db) * f32(s);
}

fn plane_z(
    tex: texture_depth_2d,
    sample_p: vec2<f32>,
    centre: vec2<f32>,
    out_n: vec2<f32>,
    dims: vec2<i32>,
) -> f32 {
    let q = vec2<i32>(floor(sample_p));
    let z0 = load_depth_px(tex, q, dims);
    if (z0 <= 0.0) {
        return 0.0;
    }
    let sx = select(-1, 1, out_n.x >= 0.0);
    let sy = select(-1, 1, out_n.y >= 0.0);
    let jump = max(z0 * 0.20, 2.0e-3);
    let zx_out = load_depth_px(tex, q + vec2<i32>(sx, 0), dims);
    let zx_in = load_depth_px(tex, q - vec2<i32>(sx, 0), dims);
    let zy_out = load_depth_px(tex, q + vec2<i32>(0, sy), dims);
    let zy_in = load_depth_px(tex, q - vec2<i32>(0, sy), dims);
    let gx = axis_grad(z0, zx_out, zx_in, sx, jump);
    let gy = axis_grad(z0, zy_out, zy_in, sy, jump);
    let d = centre - (vec2<f32>(q) + vec2<f32>(0.5));
    return z0 + gx * d.x + gy * d.y;
}

// Whether a line at depth `z_ax` lies just behind the outline of a nearer shape, which covers one
// side of it only. Without this test, pixel steps along that outline let the line show as dashes.
// A line whose own face shows on the other side needs a larger gap, so close steps keep theirs.
fn covered_beside(z_ax: f32, z_neg: f32, z_pos: f32) -> bool {
    // Depth change for one percent of the viewing distance; the parallel view spans 16 distances.
    let percent = select(z_ax * 0.01, 0.01 / 16.0, frame.clip_opts.z > 0.5);
    let nearer = max(z_neg, z_pos) - z_ax;
    let farther = z_ax - min(z_neg, z_pos);
    return nearer > 3.0 * percent || (nearer > 0.5 * percent && farther > 0.5 * percent);
}

fn tri_dist_px(p: vec2<f32>, p0: vec2<f32>, p1: vec2<f32>, p2: vec2<f32>) -> f32 {
    let e0 = p1 - p0;
    let e1 = p2 - p1;
    let e2 = p0 - p2;
    let v0 = p - p0;
    let v1 = p - p1;
    let v2 = p - p2;
    let q0 = v0 - e0 * clamp(dot(v0, e0) / max(dot(e0, e0), 1.0e-6), 0.0, 1.0);
    let q1 = v1 - e1 * clamp(dot(v1, e1) / max(dot(e1, e1), 1.0e-6), 0.0, 1.0);
    let q2 = v2 - e2 * clamp(dot(v2, e2) / max(dot(e2, e2), 1.0e-6), 0.0, 1.0);
    let s = select(-1.0, 1.0, e0.x * e2.y - e0.y * e2.x >= 0.0);
    let d0 = vec2<f32>(dot(q0, q0), s * (v0.x * e0.y - v0.y * e0.x));
    let d1 = vec2<f32>(dot(q1, q1), s * (v1.x * e1.y - v1.y * e1.x));
    let d2 = vec2<f32>(dot(q2, q2), s * (v2.x * e2.y - v2.y * e2.x));
    let best = min(min(d0, d1), d2);
    return -sqrt(best.x) * select(-1.0, 1.0, best.y >= 0.0);
}

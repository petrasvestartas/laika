//! 3D polyline trimming, colour-over-ground blending, and world-space dash subdivision.

use crate::tex::Rgba;
use laika_rs::{Color, Line};
use laika_viewer_doc::Document;
use laika_viewer_model::MM_PER_METRE;

pub(crate) fn over(c: Rgba, bg: Rgba) -> Color {
    let a = c[3].clamp(0.0, 1.0);
    Color::new(
        bg[0] + (c[0] - bg[0]) * a,
        bg[1] + (c[1] - bg[1]) * a,
        bg[2] + (c[2] - bg[2]) * a,
        1.0,
    )
}

pub(crate) fn dist3(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt()
}

pub(crate) fn lerp3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

pub(crate) fn trim_polyline(pts: &[[f64; 3]], reveal: f64) -> Vec<[f64; 3]> {
    if reveal >= 0.999 || pts.len() < 2 {
        return pts.to_vec();
    }
    let total: f64 = pts.windows(2).map(|w| dist3(w[0], w[1])).sum();
    if total <= 1e-12 {
        return pts.to_vec();
    }
    let mut rem = total * reveal.clamp(0.0, 1.0);
    let mut out = vec![pts[0]];
    for seg in pts.windows(2) {
        let l = dist3(seg[0], seg[1]);
        if l <= 1e-12 {
            continue;
        }
        if rem >= l {
            out.push(seg[1]);
            rem -= l;
        } else {
            out.push(lerp3(seg[0], seg[1], rem / l));
            break;
        }
    }
    out
}

pub(crate) fn push_dashed_segment(
    doc: &mut Document,
    a: [f64; 3],
    b: [f64; 3],
    dash_m: f64,
    gap_m: f64,
    width_px: f64,
    color: &Color,
) {
    let total = dist3(a, b);
    if total <= 1e-9 {
        return;
    }
    let step = (dash_m + gap_m).max(1e-4);
    let mut s = 0.0;
    let mut guard = 0_usize;
    while s < total && guard < 512 {
        let e = (s + dash_m).min(total);
        if e - s > 1e-6 {
            let p0 = lerp3(a, b, s / total);
            let p1 = lerp3(a, b, e / total);
            let mut ln = Line::new(
                p0[0] * MM_PER_METRE,
                p0[1] * MM_PER_METRE,
                p0[2] * MM_PER_METRE,
                p1[0] * MM_PER_METRE,
                p1[1] * MM_PER_METRE,
                p1[2] * MM_PER_METRE,
            );
            ln.width = width_px;
            ln.linecolor = color.clone();
            doc.add_line(ln, "dash");
        }
        s += step;
        guard += 1;
    }
}

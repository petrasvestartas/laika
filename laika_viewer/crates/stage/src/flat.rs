//! 2D orthographic construction drawings (`drawing:`) with paper-filled open nodes and
//! elongated `24 × 14.4` solid triangle arrowheads.

use crate::deck::{Content, FlatKind};
use crate::run_types::{Draw, Stage};
use crate::tex::Rgba;
use crate::tween::with_alpha;
use core::f32::consts::TAU;

pub const ARROWHEAD_LENGTH: f32 = 24.0;
pub const ARROWHEAD_ASPECT: f32 = 0.60;

fn path(pts: Vec<[f32; 2]>, color: Rgba, width: f32, dash: bool) -> Draw {
    Draw::Path {
        pts,
        closed: false,
        width,
        color,
        dash,
        fill: None,
    }
}

pub(crate) fn circle(at: [f32; 2], radius: f32) -> Vec<[f32; 2]> {
    (0..32)
        .map(|i| {
            let a = i as f32 * TAU / 32.0;
            [at[0] + radius * a.cos(), at[1] + radius * a.sin()]
        })
        .collect()
}

fn grow(points: &[[f64; 2]], t: f32) -> Vec<[f32; 2]> {
    if points.is_empty() {
        return Vec::new();
    }
    let last = points.len() - 1;
    let n = (last as f32 * t).clamp(0.0, last as f32);
    let whole = n.floor() as usize;
    let mut out: Vec<[f32; 2]> = points[..=whole]
        .iter()
        .map(|p| [p[0] as f32, p[1] as f32])
        .collect();
    if whole + 1 < points.len() {
        let f = f64::from(n.fract());
        let (a, b) = (points[whole], points[whole + 1]);
        out.push([
            (a[0] + (b[0] - a[0]) * f) as f32,
            (a[1] + (b[1] - a[1]) * f) as f32,
        ]);
    }
    out
}

pub(crate) fn arrow(a: [f32; 2], b: [f32; 2], color: Rgba, width: f32, dash: bool) -> Vec<Draw> {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len = d[0].hypot(d[1]);
    if len < 1e-4 {
        return Vec::new();
    }
    let u = [d[0] / len, d[1] / len];
    let head = ARROWHEAD_LENGTH.min(len * 0.45);
    let base = [b[0] - head * u[0], b[1] - head * u[1]];
    let tuck = (head * 0.12).min(1.0);
    let shaft_end = [base[0] + tuck * u[0], base[1] + tuck * u[1]];
    let half = head * ARROWHEAD_ASPECT / 2.0;
    let n = [-u[1] * half, u[0] * half];
    vec![
        path(vec![a, shaft_end], color, width, dash),
        Draw::Path {
            pts: vec![
                b,
                [base[0] + n[0], base[1] + n[1]],
                [base[0] - n[0], base[1] - n[1]],
            ],
            closed: true,
            width: 0.0,
            color,
            dash: false,
            fill: Some(color),
        },
    ]
}

pub(crate) fn trim_arrow_endpoints(
    mut a: [f32; 2],
    mut b: [f32; 2],
    discs: &[([f32; 2], f32)],
) -> Option<([f32; 2], [f32; 2])> {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len = d[0].hypot(d[1]);
    if len < 0.5 {
        return None;
    }
    let u = [d[0] / len, d[1] / len];
    let mut t0 = 0.0_f32;
    let mut t1 = 0.0_f32;
    for &(c, r) in discs {
        if (a[0] - c[0]).hypot(a[1] - c[1]) <= r.max(2.0) {
            t0 = t0.max(r);
        }
        if (b[0] - c[0]).hypot(b[1] - c[1]) <= r.max(2.0) {
            t1 = t1.max(r);
        }
    }
    if t0 + t1 + 2.0 >= len {
        return None;
    }
    a = [a[0] + u[0] * t0, a[1] + u[1] * t0];
    b = [b[0] - u[0] * t1, b[1] - u[1] * t1];
    Some((a, b))
}

impl Stage {
    pub(crate) fn flat_draws(&self, i: usize, now: f64, t: f32, alpha: f32) -> Vec<Draw> {
        let o = &self.objs[i];
        let Content::Drawing(shapes) = &o.content else {
            return Vec::new();
        };
        let origin = o.pos.at(now);
        let dim = alpha * o.opacity * (1.0 - 0.7 * o.dim.at(now));
        let global = o.colors.get(&usize::MAX).map(|c| c.at(now));
        let mut discs: Vec<([f32; 2], f32)> = Vec::new();
        for shape in shapes {
            if shape.kind == FlatKind::Point
                && shape.opacity.unwrap_or(1.0) > 0.02
                && let Some(&pt0) = grow(&shape.points, t).first()
            {
                let w = shape.width.map_or(o.width, |w| w as f32);
                let r = shape.size.map_or(5.5, |s| s as f32) * t.sqrt() + 0.5 * w;
                discs.push(([pt0[0] + origin[0], pt0[1] + origin[1]], r));
            }
        }
        let mut out = Vec::new();
        for (j, shape) in shapes.iter().enumerate() {
            let mut color = self.color(shape.color.as_deref(), "ink");
            color = o
                .colors
                .get(&j)
                .map(|c| c.at(now))
                .or(global)
                .unwrap_or(color);
            let alpha = dim * shape.opacity.unwrap_or(1.0) as f32;
            color = with_alpha(color, alpha);
            let mut points = grow(&shape.points, t);
            for p in &mut points {
                p[0] += origin[0];
                p[1] += origin[1];
            }
            let width = shape.width.map_or(o.width, |w| w as f32);
            let fill = shape
                .fill
                .as_deref()
                .map(|name| with_alpha(self.color(Some(name), "ink"), alpha));
            match shape.kind {
                FlatKind::Point => {
                    if let Some(&pt0) = points.first() {
                        let radius = shape.size.map_or(5.5, |s| s as f32) * t.sqrt();
                        out.push(Draw::Path {
                            pts: circle(pt0, radius),
                            closed: true,
                            width,
                            color,
                            dash: false,
                            fill: Some(with_alpha(self.palette("bg"), alpha)),
                        });
                    }
                }
                FlatKind::Line | FlatKind::Polyline => {
                    out.push(path(points, color, width, shape.dash));
                }
                FlatKind::Arrow => {
                    if let [p0, p1, ..] = points.as_slice()
                        && let Some((ta, tb)) = trim_arrow_endpoints(*p0, *p1, &discs)
                    {
                        out.extend(arrow(ta, tb, color, width, shape.dash));
                    }
                }
                FlatKind::Polygon => out.push(Draw::Path {
                    pts: points,
                    closed: true,
                    width,
                    color,
                    dash: shape.dash,
                    fill,
                }),
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_arrowheads_are_elongated_and_end_at_the_vector_tip() {
        let draws = arrow([0.0, 0.0], [200.0, 0.0], [1.0; 4], 3.2, false);
        let Draw::Path { pts, .. } = &draws[1] else {
            panic!("arrowhead polygon")
        };
        let length = pts[0][0] - (pts[1][0] + pts[2][0]) / 2.0;
        let width = (pts[1][1] - pts[2][1]).abs();
        assert_eq!(length, ARROWHEAD_LENGTH);
        assert_eq!(width / length, ARROWHEAD_ASPECT);
        assert_eq!(pts[0], [200.0, 0.0]);
    }
}

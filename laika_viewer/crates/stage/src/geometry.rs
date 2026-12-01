//! 3D spatial descriptor (`Spatial`, `SpatialKind`), `laika_rs` kernel morphing (`Point::lerp`,
//! `Line::lerp`, `Polyline::morph`), and Liang–Barsky segment-box intersection length.

use crate::deck::{Content, Pos};
use crate::eval;
use crate::object::Obj;
use crate::run_types::Stage;
use crate::tex::Rgba;
use crate::tween::{smooth, with_alpha};
use laika_rs::{Line, Point, Polyline};

/// One 3D scene primitive emitted by `Stage::frame` for synchronization into the 3D viewport.
#[derive(Clone, Debug, PartialEq)]
pub struct Spatial {
    pub id: String,
    pub kind: SpatialKind,
    pub pts: Vec<[f64; 3]>,
    pub color: Rgba,
    pub width: f32,
    pub size: f32,
    pub dash: bool,
    pub reveal: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpatialKind {
    Point,
    Line,
    Arrow,
    Polyline,
}

fn cuboid_edges(a: [f64; 3], b: [f64; 3]) -> Vec<([f64; 3], [f64; 3])> {
    let corner = |i: usize| {
        [
            if i & 1 == 0 { a[0] } else { b[0] },
            if i & 2 == 0 { a[1] } else { b[1] },
            if i & 4 == 0 { a[2] } else { b[2] },
        ]
    };
    let mut edges = Vec::with_capacity(12);
    for i in 0..8_usize {
        for bit in [1_usize, 2, 4] {
            if i & bit == 0 {
                edges.push((corner(i), corner(i | bit)));
            }
        }
    }
    edges
}

/// Length of the portion of 2D segment `p..q` clipped inside axis-aligned rectangle `b`.
pub fn clip_len(p: [f32; 2], q: [f32; 2], b: [f32; 4]) -> f32 {
    let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
    let (mut t0, mut t1) = (0.0_f32, 1.0_f32);
    let sides = [
        (-dx, p[0] - b[0]),
        (dx, b[2] - p[0]),
        (-dy, p[1] - b[1]),
        (dy, b[3] - p[1]),
    ];
    for (pk, qk) in sides {
        if pk.abs() < 1e-9 {
            if qk < 0.0 {
                return 0.0;
            }
        } else {
            let r = qk / pk;
            if pk < 0.0 {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
        }
    }
    if t1 > t0 {
        (t1 - t0) * dx.hypot(dy)
    } else {
        0.0
    }
}

impl Stage {
    pub(crate) fn ctrl(&self, o: &Obj, now: f64) -> Vec<[f64; 3]> {
        let ps = self.points_at(now);
        let p = |pos: &Pos| eval::position(pos, &ps).unwrap_or([0.0; 3]);
        match &o.content {
            Content::Point(a) => vec![p(a)],
            Content::Line { a, b, .. } | Content::Cuboid { a, b } => vec![p(a), p(b)],
            Content::Polyline { pts, .. } => pts.iter().map(p).collect(),
            Content::Label { at, .. } => match &o.attach {
                Some(id) => self.find(id).map(|i| {
                    let c = self.ctrl(&self.objs[i], now);
                    let n = c.len().max(1) as f64;
                    let mut m = [0.0; 3];
                    for q in &c {
                        for k in 0..3 {
                            m[k] += q[k] / n;
                        }
                    }
                    vec![m]
                }),
                None => None,
            }
            .unwrap_or_else(|| vec![p(at)]),
            _ => Vec::new(),
        }
    }

    pub fn geo_points(&self, o: &Obj, now: f64) -> Vec<[f64; 3]> {
        let live = self.ctrl(o, now);
        let Some((from, t0, dur)) = &o.geo_from else {
            return live;
        };
        let t = smooth(((now - t0) / dur).clamp(0.0, 1.0));
        let pt = |p: &[f64; 3]| Point::new(p[0], p[1], p[2]);
        let xyz = |p: Point| [p[0], p[1], p[2]];
        match (from.as_slice(), live.as_slice()) {
            ([a], [b]) => vec![xyz(Point::lerp(&pt(a), &pt(b), t))],
            ([a0, a1], [b0, b1]) => {
                let from = Line::from_points(&pt(a0), &pt(a1));
                let to = Line::from_points(&pt(b0), &pt(b1));
                let line = Line::lerp(&from, &to, t);
                vec![xyz(line.start()), xyz(line.end())]
            }
            (a, b) if a.len() >= 2 && b.len() >= 2 => {
                let from = Polyline::new(a.iter().map(pt).collect());
                let to = Polyline::new(b.iter().map(pt).collect());
                let morph = Polyline::morph(&from, &to, t);
                morph.get_points().into_iter().map(xyz).collect()
            }
            _ => live,
        }
    }

    pub(crate) fn geo_spatial(&self, o: &Obj, now: f64, grow: f32, alpha: f32) -> Vec<Spatial> {
        let pts = self.geo_points(o, now);
        let base = o.colors.get(&usize::MAX).map_or(o.color, |c| c.at(now));
        let color = with_alpha(base, alpha * o.opacity * (1.0 - 0.7 * o.dim.at(now)));
        let pt_scale = if matches!(o.content, Content::Point(_)) && o.size < 4.0 {
            o.size.clamp(0.4, 2.0)
        } else {
            1.0
        };
        let one = |kind, pts: Vec<[f64; 3]>, id: String, dash: bool| Spatial {
            id,
            kind,
            pts,
            color,
            width: o.width,
            size: pt_scale,
            dash,
            reveal: grow.clamp(0.0, 1.0),
        };
        match &o.content {
            Content::Point(_) => vec![one(SpatialKind::Point, pts, o.id.clone(), false)],
            Content::Line { arrow, .. } => {
                let kind = if *arrow {
                    SpatialKind::Arrow
                } else {
                    SpatialKind::Line
                };
                vec![one(kind, pts, o.id.clone(), o.dash)]
            }
            Content::Polyline { closed, .. } => {
                let mut pts = pts;
                if *closed && let Some(&first) = pts.first() {
                    pts.push(first);
                }
                vec![one(SpatialKind::Polyline, pts, o.id.clone(), o.dash)]
            }
            Content::Cuboid { .. } => {
                let mut out = Vec::new();
                if let [p0, p1, ..] = pts.as_slice() {
                    for (k, (p, q)) in cuboid_edges(*p0, *p1).into_iter().enumerate() {
                        out.push(one(
                            SpatialKind::Line,
                            vec![p, q],
                            format!("{}#{k}", o.id),
                            true,
                        ));
                    }
                }
                out
            }
            _ => Vec::new(),
        }
    }
}

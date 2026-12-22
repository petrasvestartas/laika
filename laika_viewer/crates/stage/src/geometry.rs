//! 3D spatial descriptor (`Spatial`, `SpatialKind`), register-based `[f64; 3]` point/line
//! morphing (`Polyline::morph` for differing vertex counts), and Liang–Barsky clipping.

use crate::deck::{Content, Pos};
use crate::eval;
use crate::object::Obj;
use crate::run_types::Stage;
use crate::spatial_geom::lerp3;
use crate::tex::Rgba;
use crate::tween::{smooth, with_alpha};
use laika_rs::Polyline;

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
            Content::Label { at, .. } => {
                // An attached label sits at the average of its object's points.
                if let Some(id) = &o.attach
                    && let Some(i) = self.find(id)
                {
                    let owner_pts = self.ctrl(&self.objs[i], now);
                    let n = owner_pts.len().max(1) as f64;
                    let mut mean = [0.0; 3];
                    for q in &owner_pts {
                        for k in 0..3 {
                            mean[k] += q[k] / n;
                        }
                    }
                    return vec![mean];
                }
                vec![p(at)]
            }
            _ => Vec::new(),
        }
    }

    pub fn geo_points(&self, o: &Obj, now: f64) -> Vec<[f64; 3]> {
        let live = self.ctrl(o, now);
        let Some((from, t0, dur)) = &o.geo_from else {
            return live;
        };
        let t = smooth(((now - t0) / dur).clamp(0.0, 1.0));
        match (from.as_slice(), live.as_slice()) {
            ([a], [b]) => vec![lerp3(*a, *b, t)],
            ([a0, a1], [b0, b1]) => vec![lerp3(*a0, *b0, t), lerp3(*a1, *b1, t)],
            (a, b) if a.len() >= 2 && a.len() == b.len() => {
                let mut pts = Vec::with_capacity(a.len());
                for (p, q) in a.iter().zip(b) {
                    pts.push(lerp3(*p, *q, t));
                }
                pts
            }
            (a, b) if a.len() >= 2 && b.len() >= 2 => {
                // `Polyline` stores a flat `x, y, z, x, y, z, ...` list.
                let pa = Polyline::from_coords(a.as_flattened().to_vec());
                let pb = Polyline::from_coords(b.as_flattened().to_vec());
                let morphed = Polyline::morph(&pa, &pb, t);
                let (pts, _) = morphed.coords.as_chunks::<3>();
                pts.to_vec()
            }
            _ => live,
        }
    }

    pub(crate) fn geo_spatial(&self, o: &Obj, now: f64, grow: f32, alpha: f32) -> Vec<Spatial> {
        let pts = self.geo_points(o, now);
        let base = o.object_tint.as_ref().map_or(o.color, |c| c.at(now));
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

//! Slide primitive materialization (`prims_of`), rectangle perimeter contours (`rounded`),
//! vanish snapshots, and animated `box:` outlines.

use crate::deck::Content;
use crate::morph::scaled;
use crate::run_types::{DPrim, Draw, Stage, TOP};
use crate::tex::Shape;
use crate::tween::with_alpha;
use std::collections::HashMap;

pub(crate) fn fade(mut d: Draw, a: f32) -> Draw {
    match &mut d {
        Draw::Prim(p) => p.color[3] *= a,
        Draw::Label(ps) => {
            for p in ps {
                p.color[3] *= a;
            }
        }
        Draw::Path { color, fill, .. } => {
            color[3] *= a;
            if let Some(fill) = fill {
                fill[3] *= a;
            }
        }
    }
    d
}

/// 28-vertex rectangle perimeter (`r == 0.0` subdivides straight sides; `r > 0.0` arcs corners).
pub fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Vec<[f32; 2]> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    if r <= 1.0e-5 {
        let corners = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        let mut pts = Vec::with_capacity(28);
        for side in 0..4 {
            let (a, b) = (corners[side], corners[(side + 1) % 4]);
            for i in 0..7 {
                let t = i as f32 / 7.0;
                pts.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            }
        }
        return pts;
    }
    let mut pts = Vec::with_capacity(28);
    let corners = [
        (x + w - r, y + r, -90.0_f32),
        (x + w - r, y + h - r, 0.0),
        (x + r, y + h - r, 90.0),
        (x + r, y + r, 180.0),
    ];
    for (cx, cy, a0) in corners {
        for i in 0..=6 {
            let a = (a0 + 15.0 * i as f32).to_radians();
            pts.push([cx + r * a.cos(), cy + r * a.sin()]);
        }
    }
    pts
}

/// True for the group key of one matrix cell: `row,column`, possibly after an `item/` prefix.
fn is_cell_key(key: &str) -> bool {
    let last = key.rsplit('/').next().unwrap_or(key);
    let Some((row, column)) = last.split_once(',') else {
        return false;
    };
    let is_index = |s: &str| s.parse::<usize>().is_ok();
    is_index(row) && is_index(column)
}

/// Every matrix cell as `(fill rectangle, entry glyphs)`, all given as primitive indices.
fn cells_of(groups: &HashMap<String, Vec<usize>>) -> Vec<(usize, Vec<usize>)> {
    let mut cells = Vec::new();
    for (key, prims) in groups {
        if !is_cell_key(key) {
            continue;
        }
        if let Some((rect, entry)) = prims.split_first() {
            cells.push((*rect, entry.to_vec()));
        }
    }
    cells
}

impl Stage {
    pub(crate) fn prims_of(&self, i: usize, now: f64) -> Vec<DPrim> {
        let o = &self.objs[i];
        let (ox, oy, k) = if o.label() {
            match self.labels.get(&o.id) {
                Some(p) => (p[0], p[1], o.size),
                None => return Vec::new(),
            }
        } else {
            let p = o.pos.at(now);
            (p[0], p[1] + o.expr.h * o.scale(), o.scale())
        };
        let mut alpha = o.opacity * (1.0 - 0.65 * o.dim.at(now));
        if o.block() {
            let top = o.pos.at(now)[1];
            let bottom = top + (o.expr.h + o.expr.d) * k;
            if bottom < TOP + 4.0 {
                alpha *= ((bottom - (TOP - 60.0)) / 64.0).clamp(0.0, 1.0);
            }
        }
        let mut out: Vec<DPrim> = Vec::with_capacity(o.expr.prims.len());
        for (j, p) in o.expr.prims.iter().enumerate() {
            let base = match o.colors.get(&j) {
                Some(tween) => tween.at(now),
                None => p.color.unwrap_or(o.color),
            };
            let a = if o.hidden.contains(&j) { 0.0 } else { alpha };
            out.push(scaled(p, k, ox, oy, with_alpha(base, a)));
        }
        if !o.hidden.is_empty() {
            let faint = with_alpha(self.color(Some("faint"), "faint"), alpha);
            for (rect, entries) in cells_of(&o.groups) {
                if !entries.is_empty() && entries.iter().all(|e| o.hidden.contains(e)) {
                    let shape = o.expr.prims.get(rect).map(|p| p.shape);
                    if let (
                        Some(q),
                        Some(Shape::Rect {
                            w,
                            h,
                            radius,
                            stroke,
                            ..
                        }),
                    ) = (out.get_mut(rect), shape)
                    {
                        q.color = faint;
                        q.shape = Shape::Rect {
                            w: w * k,
                            h: h * k,
                            radius: radius * k,
                            fill: 0.5,
                            stroke: stroke * k,
                        };
                    }
                }
            }
        }
        out
    }

    pub(crate) fn snapshot(&self, i: usize, now: f64) -> Vec<Draw> {
        if self.objs[i].boxed.is_some() {
            return self.box_draws(i, now, 1.0);
        }
        if self.objs[i].drawing() {
            return self.flat_draws(i, now, 1.0, 1.0);
        }
        let prims = self.prims_of(i, now);
        let o = &self.objs[i];
        let diagram_text =
            o.at.is_some() && matches!(o.content, Content::Tex(_) | Content::Text(_));
        if o.label() || diagram_text {
            vec![Draw::Label(prims)]
        } else {
            prims.into_iter().map(Draw::Prim).collect()
        }
    }

    pub(crate) fn box_draws(&self, i: usize, now: f64, grow: f32) -> Vec<Draw> {
        let o = &self.objs[i];
        let Some((target, pad)) = &o.boxed else {
            return Vec::new();
        };
        let Some((ti, subset)) = self.resolve(target) else {
            return Vec::new();
        };
        let prims = self.prims_of(ti, now);
        let Some(b) = self.bbox(&prims, subset.as_deref()) else {
            return Vec::new();
        };
        let mut pts = rounded(
            b[0] - pad,
            b[1] - pad,
            b[2] - b[0] + 2.0 * pad,
            b[3] - b[1] + 2.0 * pad,
            0.0,
        );
        if let Some(&first) = pts.first() {
            pts.push(first);
        }
        let n = ((pts.len() as f32) * grow.clamp(0.0, 1.0)).ceil() as usize;
        pts.truncate(n.max(2));
        let color = with_alpha(o.color, o.opacity * (1.0 - 0.7 * o.dim.at(now)));
        vec![Draw::Path {
            pts,
            closed: false,
            width: o.width,
            color,
            dash: false,
            fill: None,
        }]
    }
}

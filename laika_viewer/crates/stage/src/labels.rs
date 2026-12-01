//! Collision-avoiding 3D label placement (`16` directions × `2` distance rings) steering
//! labels clear of projected cables, nodes, slide margins, and earlier labels.

use crate::deck::Content;
use crate::geometry::clip_len;
use crate::run_types::{H, Stage, TOP, W};
use crate::view::View;
use core::f32::consts::{FRAC_PI_4, TAU};
use std::collections::HashMap;

impl Stage {
    pub(crate) fn place_labels(&mut self, view: &View, now: f64) {
        let mut segs: Vec<([f32; 2], [f32; 2])> = Vec::new();
        let mut discs: Vec<[f32; 2]> = Vec::new();
        for o in &self.objs {
            if !o.geo() || o.opacity <= 0.01 {
                continue;
            }
            let world = self.geo_points(o, now);
            let pts: Vec<[f32; 2]> = world.iter().map(|&p| view.project(p)).collect();
            match &o.content {
                Content::Point(_) => {
                    if let Some(&p0) = pts.first() {
                        discs.push(p0);
                    }
                }
                Content::Line { .. } => {
                    if let [p0, p1, ..] = pts.as_slice() {
                        segs.push((*p0, *p1));
                    }
                }
                Content::Polyline { .. } => segs.extend(pts.windows(2).map(|w| (w[0], w[1]))),
                _ => {}
            }
        }
        let right = self.split * W - 12.0;
        let mut boxes: Vec<[f32; 4]> = Vec::new();
        let mut placed = HashMap::new();
        let ids: Vec<usize> = (0..self.objs.len())
            .filter(|&i| self.objs[i].label())
            .collect();
        for i in ids {
            let o = &self.objs[i];
            let anchor3 = self.ctrl(o, now).first().copied().unwrap_or([0.0; 3]);
            let a = view.project(anchor3);
            let (w, h) = (o.expr.w * o.size, (o.expr.h + o.expr.d) * o.size);
            let line_seg = o
                .attach
                .as_deref()
                .and_then(|id| self.find(id))
                .and_then(|li| {
                    let lo = &self.objs[li];
                    if matches!(lo.content, Content::Line { .. }) {
                        let pts = self.geo_points(lo, now);
                        match pts.as_slice() {
                            [p0, p1, ..] => Some((view.project(*p0), view.project(*p1))),
                            _ => None,
                        }
                    } else {
                        None
                    }
                });
            let place = |ang: f32, gap: f32| -> [f32; 4] {
                let (dx, dy) = (ang.cos(), -ang.sin());
                let reach = (w / 2.0 / dx.abs().max(1e-3)).min(h / 2.0 / dy.abs().max(1e-3));
                let mut dist = gap + reach;
                if gap > 0.0
                    && let Some((p0, p1)) = line_seg
                {
                    let (lx, ly) = (p1[0] - p0[0], p1[1] - p0[1]);
                    let llen = lx.hypot(ly);
                    if llen > 1.0 {
                        let (nx, ny) = (-ly / llen, lx / llen);
                        let un = (dx * nx + dy * ny).abs();
                        if un >= 0.45 {
                            let clear = (nx.abs() * w / 2.0 + ny.abs() * h / 2.0 + gap) / un;
                            dist = dist.max(clear);
                        }
                    }
                }
                let (cx, cy) = (a[0] + dx * dist, a[1] + dy * dist);
                [cx - w / 2.0, cy - h / 2.0, cx + w / 2.0, cy + h / 2.0]
            };
            let score = |b: [f32; 4]| -> f32 {
                let mut s = 0.0;
                for q in &boxes {
                    let ix = (b[2].min(q[2]) - b[0].max(q[0]) + 6.0).max(0.0);
                    let iy = (b[3].min(q[3]) - b[1].max(q[1]) + 6.0).max(0.0);
                    if ix > 0.0 && iy > 0.0 {
                        s += 300.0 + ix * iy * 4.0;
                    }
                }
                let e = [b[0] - 4.0, b[1] - 4.0, b[2] + 4.0, b[3] + 4.0];
                for (p, q) in &segs {
                    let l = clip_len(*p, *q, e);
                    if l > 0.0 {
                        s += 120.0 + l * 6.0;
                    }
                }
                for d in &discs {
                    if (d[0] - a[0]).abs() < 0.5 && (d[1] - a[1]).abs() < 0.5 {
                        continue;
                    }
                    let inside_x = d[0] > b[0] - 9.0 && d[0] < b[2] + 9.0;
                    if inside_x && d[1] > b[1] - 9.0 && d[1] < b[3] + 9.0 {
                        s += 500.0;
                    }
                }
                if b[0] < 8.0 || b[2] > right || b[1] < TOP - 40.0 || b[3] > H - 50.0 {
                    s += 800.0;
                }
                s
            };
            let n = 16_usize;
            let angle = |k: usize| FRAC_PI_4 - k as f32 * TAU / n as f32;
            let chosen = if let Some(d) = o.dir {
                if d[0] == 0.0 && d[1] == 0.0 {
                    place(0.0, -w.max(h))
                } else {
                    place(d[1].atan2(d[0]), 10.0)
                }
            } else {
                let cur = o.label_dir;
                let cand = |k: usize| place(angle(k % n), if k >= n { 22.0 } else { 9.0 });
                let mut best = (score(cand(cur)) - 15.0, cur);
                for k in 0..2 * n {
                    let pref = (k % n) as f32 * 0.4 + if k >= n { 25.0 } else { 0.0 };
                    let s = score(cand(k)) + pref;
                    if s < best.0 {
                        best = (s, k);
                    }
                }
                self.objs[i].label_dir = best.1;
                cand(best.1)
            };
            let o = &self.objs[i];
            let visible = o.opacity > 0.01
                && (o.expr.prims.is_empty() || o.hidden.len() < o.expr.prims.len());
            if visible {
                boxes.push(chosen);
            }
            placed.insert(o.id.clone(), [chosen[0], chosen[1] + o.expr.h * o.size]);
        }
        self.labels = placed;
    }
}

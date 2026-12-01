//! Per-frame `Stage::frame` synthesis: dynamic `{=expr}` updates, 3D `objects3` & ghosts,
//! collision-avoiding 3D labels, 2D constructions, and equations/matrices.

use crate::deck::Content;
use crate::geometry::{Spatial, SpatialKind};
use crate::run_types::{DPrim, Draw, Fx, Stage, Style};
use crate::tex::{Rgba, Shape};
use crate::tween::{mix, smooth, there_and_back, with_alpha};
use std::collections::{HashMap, HashSet};

type AppearEntry = (Style, f64, f64, Option<Vec<usize>>);

fn appear_grow_alpha(ap: Option<&AppearEntry>) -> (f32, f32) {
    match ap {
        Some((Style::Fade, p, ..)) => (1.0, smooth(*p) as f32),
        Some((Style::None, ..)) | None => (1.0, 1.0),
        Some((_, p, ..)) => (smooth(*p) as f32, if *p > 0.0 { 1.0 } else { 0.0 }),
    }
}

impl Stage {
    /// Assemble back-to-front `Draw` items for `now` and refresh `self.objects3`.
    pub fn frame(&mut self, now: f64) -> Vec<Draw> {
        self.now = now;
        for i in 0..self.objs.len() {
            if let Some(src) = self.objs[i].dynamic.clone() {
                let filled = self.fill(&src);
                let content = match &self.objs[i].content {
                    Content::Tex(old) if *old != filled => Some(Content::Tex(filled)),
                    Content::Label { at, tex } if *tex != filled => Some(Content::Label {
                        at: at.clone(),
                        tex: filled,
                    }),
                    _ => None,
                };
                if let Some(c) = content {
                    let size = self.objs[i].size;
                    let (e, g) = self.compile(&c, size, None);
                    let o = &mut self.objs[i];
                    o.content = c;
                    o.expr = e;
                    o.groups = g;
                }
            }
        }
        let view = self.view(now);
        self.place_labels(&view, now);
        let mut out = Vec::new();
        let mut objects3: Vec<Spatial> = Vec::new();
        if let Some(g) = self.chapters.get(self.chapter).and_then(|c| c.grid.clone()) {
            let color = with_alpha(self.color(Some("faint"), "faint"), 0.6);
            let n = (g.size / g.step.max(1e-6)).round() as i32;
            let (h, cx, cy) = (g.size / 2.0, g.center[0], g.center[1]);
            for i in 0..=n {
                let t = -h + f64::from(i) * g.step;
                let pairs = [
                    vec![[cx + t, cy - h, g.z], [cx + t, cy + h, g.z]],
                    vec![[cx - h, cy + t, g.z], [cx + h, cy + t, g.z]],
                ];
                for (k, pts) in pairs.into_iter().enumerate() {
                    objects3.push(Spatial {
                        id: format!("grid#{k}/{i}"),
                        kind: SpatialKind::Line,
                        pts,
                        color,
                        width: 1.2,
                        size: 1.0,
                        dash: false,
                        reveal: 1.0,
                    });
                }
            }
        }
        let mut appear: HashMap<String, AppearEntry> = HashMap::new();
        let mut suppressed: HashMap<String, HashSet<usize>> = HashMap::new();
        let mut indicate: Vec<(String, Option<Vec<usize>>, Rgba, f64)> = Vec::new();
        for a in &self.anims {
            let p = a.p(now);
            match &a.fx {
                Fx::Appear {
                    id,
                    style,
                    lag,
                    subset,
                } => {
                    appear.insert(id.clone(), (*style, p, *lag, subset.clone()));
                }
                Fx::Morph { dst, set, .. } => {
                    suppressed
                        .entry(dst.clone())
                        .or_default()
                        .extend(set.iter().copied());
                }
                Fx::Indicate { id, subset, color } => {
                    indicate.push((id.clone(), subset.clone(), *color, p));
                }
                Fx::Vanish { .. } => {}
            }
        }
        let (mut flats, mut texts, mut labels, mut boxes) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for i in 0..self.objs.len() {
            let o = &self.objs[i];
            let ap = appear.get(&o.id);
            if o.geo() {
                let (grow, alpha) = appear_grow_alpha(ap);
                objects3.extend(self.geo_spatial(o, now, grow, alpha));
                continue;
            }
            if o.drawing() {
                let (grow, alpha) = appear_grow_alpha(ap);
                flats.extend(self.flat_draws(i, now, grow, alpha));
                continue;
            }
            if o.boxed.is_some() {
                boxes.extend(self.box_draws(i, now, ap.map_or(1.0, |a| smooth(a.1) as f32)));
                continue;
            }
            let mut prims = self.prims_of(i, now);
            if let Some(s) = suppressed.get(&o.id) {
                for &j in s {
                    if let Some(p) = prims.get_mut(j) {
                        p.color[3] = 0.0;
                    }
                }
            }
            if let Some((style, p, lag, subset)) = ap {
                let order = subset.clone().unwrap_or_else(|| (0..prims.len()).collect());
                let n = order.len().max(1) as f64;
                let lag = if *style == Style::Write { *lag } else { 0.0 };
                let d = 1.0 / (1.0 + (n - 1.0) * lag);
                for (rank, &j) in order.iter().enumerate() {
                    let e = smooth(((p - rank as f64 * lag * d) / d).clamp(0.0, 1.0)) as f32;
                    if let Some(q) = prims.get_mut(j) {
                        q.color[3] *= e;
                        if *style != Style::Fade {
                            match &mut q.shape {
                                Shape::Rect { w, h, .. } => {
                                    let s = 0.7 + 0.3 * e;
                                    q.x += *w * (1.0 - s) / 2.0;
                                    q.y += *h * (1.0 - s) / 2.0;
                                    *w *= s;
                                    *h *= s;
                                }
                                _ => q.y += (1.0 - e) * 10.0,
                            }
                        }
                    }
                }
            }
            for (id, subset, color, p) in &indicate {
                if *id != o.id {
                    continue;
                }
                let tb = there_and_back(*p) as f32;
                let set: Vec<usize> = subset.clone().unwrap_or_else(|| (0..prims.len()).collect());
                if let Some(b) = self.bbox(&prims, Some(&set)) {
                    let (cx, cy, s) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0, 1.0 + 0.2 * tb);
                    for &j in &set {
                        if let Some(q) = prims.get_mut(j) {
                            q.x = cx + (q.x - cx) * s;
                            q.y = cy + (q.y - cy) * s;
                            q.shape = match q.shape {
                                Shape::Stroke { dx, dy, width } => Shape::Stroke {
                                    dx: dx * s,
                                    dy: dy * s,
                                    width,
                                },
                                other => other.resized(s),
                            };
                            let a = q.color[3];
                            q.color = mix(q.color, *color, tb);
                            q.color[3] = a;
                        }
                    }
                }
            }
            let visible: Vec<DPrim> = prims.into_iter().filter(|p| p.color[3] > 0.002).collect();
            if visible.is_empty() {
                continue;
            }
            if o.label() {
                labels.push(Draw::Label(visible));
            } else if o.at.is_some() && matches!(o.content, Content::Tex(_) | Content::Text(_)) {
                texts.push(Draw::Label(visible));
            } else {
                texts.extend(visible.into_iter().map(Draw::Prim));
            }
        }
        self.ghosts.retain(|(_, t0, dur)| t0 + dur > now);
        for (list, t0, dur) in &self.ghosts {
            let f = 1.0 - smooth(((now - t0) / dur).clamp(0.0, 1.0)) as f32;
            for g in list {
                let mut g = g.clone();
                g.color[3] *= f;
                objects3.push(g);
            }
        }
        self.objects3 = objects3;
        out.extend(labels);
        self.spatial = out.len();
        out.extend(flats);
        out.extend(boxes);
        out.extend(texts);
        self.append_morph_overlays(&mut out, now);
        out
    }
}

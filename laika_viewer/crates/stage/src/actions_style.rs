//! Styling, highlight, visibility, point-motion, and camera Stage actions
//! (`Indicate`, `Box`, `Color`, `Move`, `Camera`, `Dim`/`Undim`, `Show`/`Hide`, `Play`).

use crate::deck::{Action, Content, Kind, plain};
use crate::eval;
use crate::run_types::{Anim, Draw, Fx, Stage, Style};
use crate::tex::{self, Prim, Rgba, Shape};
use crate::tween::{Tween, with_alpha};

/// Locate the group key (`name` or `<id>/name`) of a matrix whose title matches `symbol`.
pub fn matrix_name_key(content: &Content, symbol: &str) -> Option<String> {
    let matches = |name: &Option<String>| {
        name.as_deref().map(tex::normalize_key) == Some(tex::normalize_key(symbol))
    };
    match content {
        Content::Matrix(m) if matches(&m.name) => Some("name".into()),
        Content::Row(items) => items.iter().find_map(|item| {
            let (Some(id), Content::Matrix(m)) = (&item.id, &item.content) else {
                return None;
            };
            matches(&m.name).then(|| format!("{id}/name"))
        }),
        _ => None,
    }
}

impl Stage {
    pub(crate) fn apply_style_action(&mut self, a: &Action, now: f64, dur: f64, animate: bool) {
        let push = |s: &mut Stage, fx: Fx| {
            if animate {
                s.anims.push(Anim { fx, t0: now, dur });
            }
        };
        match &a.kind {
            Kind::Indicate(refs, color) => {
                let c = self.color(color.as_deref(), "accent");
                for r in refs {
                    if let Some((i, subset)) = self.resolve(r) {
                        let id = self.objs[i].id.clone();
                        push(
                            self,
                            Fx::Indicate {
                                id,
                                subset,
                                color: c,
                            },
                        );
                    } else {
                        self.errors.push(format!("indicate: no {r}"));
                    }
                }
            }
            Kind::Box { id, target, color } => {
                let c = self.color(color.as_deref(), "accent");
                if self.resolve(target).is_none() {
                    self.errors.push(format!("box: no {target}"));
                    return;
                }
                let mut spec = plain(id.clone(), Content::Tex(String::new()));
                spec.width = Some(1.6);
                let mut o = self.make(&spec);
                o.color = c;
                o.width = 1.6;
                o.boxed = Some((target.clone(), -1.2));
                self.insert(o);
                push(
                    self,
                    Fx::Appear {
                        id: id.clone(),
                        style: Style::Draw,
                        lag: 0.0,
                        subset: None,
                    },
                );
            }
            Kind::Color { target, color } => {
                self.apply_color(target, color, now, dur, animate);
            }
            Kind::Move { point, to } => {
                let ps = self.points_at(now);
                let Ok(p) = eval::position(to, &ps) else {
                    self.errors.push(format!("move: bad target for {point}"));
                    return;
                };
                let tw = self
                    .points
                    .entry(point.clone())
                    .or_insert_with(|| Tween::fixed(p));
                tw.retarget(p, now, dur, animate);
            }
            Kind::Camera(spec) => {
                let cur = self.cam.to;
                let cam = self.camera_for(spec, cur, false);
                self.cam.retarget(cam, now, dur, animate);
                self.cam_serial += 1;
            }
            Kind::Wait => {}
            Kind::Dim(refs) | Kind::Undim(refs) => {
                let v = if matches!(a.kind, Kind::Dim(_)) {
                    1.0
                } else {
                    0.0
                };
                for r in refs {
                    if let Some(i) = self.find(r) {
                        self.objs[i].dim.retarget(v, now, dur, animate);
                    }
                }
            }
            Kind::Show(refs) => {
                for r in refs {
                    if let Some((i, subset)) = self.resolve(r) {
                        let set: Vec<usize> =
                            subset.unwrap_or_else(|| (0..self.objs[i].expr.prims.len()).collect());
                        for j in &set {
                            self.objs[i].hidden.remove(j);
                        }
                        let id = self.objs[i].id.clone();
                        push(
                            self,
                            Fx::Appear {
                                id,
                                style: Style::Write,
                                lag: 0.05,
                                subset: Some(set),
                            },
                        );
                    }
                }
            }
            Kind::Hide(refs) => {
                for r in refs {
                    if let Some((i, subset)) = self.resolve(r) {
                        let set: Vec<usize> =
                            subset.unwrap_or_else(|| (0..self.objs[i].expr.prims.len()).collect());
                        let prims = self.prims_of(i, now);
                        let chosen: Vec<_> =
                            set.iter().filter_map(|&j| prims.get(j).copied()).collect();
                        let o = &self.objs[i];
                        let diagram_text = o.at.is_some()
                            && matches!(o.content, Content::Tex(_) | Content::Text(_));
                        let draws = if (o.label() || diagram_text) && !chosen.is_empty() {
                            vec![Draw::Label(chosen)]
                        } else {
                            chosen.into_iter().map(Draw::Prim).collect()
                        };
                        for j in &set {
                            self.objs[i].hidden.insert(*j);
                        }
                        push(self, Fx::Vanish { draws });
                    }
                }
            }
            Kind::Play(children) => {
                for c in children {
                    self.apply(c, now, animate);
                }
            }
            _ => {}
        }
    }

    fn apply_color(&mut self, target: &str, color: &str, now: f64, dur: f64, animate: bool) {
        let Some((i, subset)) = self.resolve(target) else {
            self.errors.push(format!("color: no {target}"));
            return;
        };
        // `eq{x_k}` names the symbol between the braces.
        let mut symbol = None;
        if let Some((_, rest)) = target.split_once('{')
            && let Some(name) = rest.strip_suffix('}')
        {
            symbol = Some(tex::normalize_key(name));
        }
        let is_part = symbol.is_some();
        let mut targets = vec![(i, subset)];
        if let Some(symbol) = symbol {
            for (oi, o) in self.objs.iter().enumerate() {
                if oi != i
                    && let Some(key) = matrix_name_key(&o.content, &symbol)
                    && let Some(group) = o.groups.get(&key)
                {
                    targets.push((oi, Some(group.clone())));
                }
            }
        }
        let own_key = if is_part {
            None
        } else if let Some((base, _)) = target.split_once('[') {
            Some(format!("{base}/name"))
        } else {
            Some("name".to_owned())
        };
        if let Some(key) = own_key
            && let Some(group) = self.objs[i].groups.get(&key)
        {
            targets.push((i, Some(group.clone())));
        }
        let reset = color == "reset" || color == "default";
        let color = if is_part && color == "yellow" {
            "accent"
        } else {
            color
        };
        let c = self.color(Some(color), "ink");
        let is_cell = |p: &Prim| matches!(p.shape, Shape::Rect { fill, .. } if fill > 0.0);
        let light = |col: Rgba| 0.299 * col[0] + 0.587 * col[1] + 0.114 * col[2];
        let (ink, ground, accent) = (
            self.palette("ink"),
            self.palette("bg"),
            self.palette("accent"),
        );
        let accent_text = matches!(color, "yellow" | "accent");
        let entry = if accent_text {
            accent
        } else if (light(ink) - light(c)).abs() >= (light(ground) - light(c)).abs() {
            ink
        } else {
            ground
        };
        for (i, subset) in targets {
            let o = &mut self.objs[i];
            let set: Vec<usize> = subset.unwrap_or_else(|| (0..o.expr.prims.len()).collect());
            if o.geo() || o.drawing() {
                let cur = o.object_tint.as_ref().map_or(o.color, |t| t.at(now));
                let mut tw = Tween::fixed(cur);
                tw.retarget(if reset { o.color } else { c }, now, dur, animate);
                o.object_tint = Some(tw);
                continue;
            }
            if o.label() && set.len() == o.expr.prims.len() && !reset {
                o.color = c;
            }
            let mut cells = false;
            for &j in &set {
                if let Some(prim) = o.expr.prims.get(j)
                    && is_cell(prim)
                {
                    cells = true;
                    break;
                }
            }
            for j in set {
                let Some(prim) = o.expr.prims.get(j) else {
                    continue;
                };
                let numeric = o.groups.iter().any(|(key, ids)| {
                    (key == "entries" || key.ends_with("/entries")) && ids.contains(&j)
                });
                let chosen = if numeric {
                    ink
                } else if (cells || accent_text) && !is_cell(prim) {
                    entry
                } else {
                    c
                };
                let base = prim.color.unwrap_or(o.color);
                let cur = o.colors.get(&j).map_or(base, |t| t.at(now));
                let to = if reset {
                    base
                } else {
                    with_alpha(chosen, base[3])
                };
                let mut tw = Tween::fixed(cur);
                tw.retarget(to, now, dur, animate);
                o.colors.insert(j, tw);
            }
        }
    }
}

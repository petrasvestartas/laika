//! Structural Stage action execution (`Add`, `Remove`, `Clear`, `Morph`, `Set`).

use crate::deck::{Action, Content, Kind, MatrixSpec, Pos, RowItem, plain};
use crate::run_types::{Anim, Fx, Stage, Style};
/// True when a box target such as `M`, `M[0,1]` or `M{x}` points at the object `id`.
fn points_at_object(target: &str, id: &str) -> bool {
    target == id || target.starts_with(&format!("{id}[")) || target.starts_with(&format!("{id}{{"))
}

impl Stage {
    pub(crate) fn apply(&mut self, a: &Action, now: f64, animate: bool) {
        self.now = now;
        let dur = self.duration(a);
        let push = |s: &mut Stage, fx: Fx| {
            if animate {
                s.anims.push(Anim { fx, t0: now, dur });
            }
        };
        match &a.kind {
            Kind::Add(specs) => {
                let n = specs.len().max(1) as f64;
                for (k, spec) in specs.iter().enumerate() {
                    let mut obj = self.make(spec);
                    let style = match spec.anim.as_deref() {
                        Some("fade") => Style::Fade,
                        Some("grow") => Style::Grow,
                        Some("pop") => Style::Pop,
                        Some("none") => Style::None,
                        Some("write") => Style::Write,
                        _ if obj.drawing() => Style::Fade,
                        _ if obj.geo() => {
                            if matches!(obj.content, Content::Point(_)) {
                                Style::Pop
                            } else {
                                Style::Grow
                            }
                        }
                        _ => Style::Write,
                    };
                    let id = obj.id.clone();
                    let mut extra = Vec::new();
                    if let Some(l) = &spec.label {
                        let content = Content::Label {
                            at: Pos::Name(id.clone()),
                            tex: l.clone(),
                        };
                        let mut label = plain(format!("{id}.label"), content);
                        label.color = spec.label_color.clone().or(spec.color.clone());
                        label.dir = spec.dir;
                        let mut lab = self.make(&label);
                        lab.attach = Some(id.clone());
                        extra.push(lab);
                    }
                    if obj.geo() {
                        obj.dir = None;
                    }
                    self.insert(obj);
                    for e in extra {
                        let eid = e.id.clone();
                        self.insert(e);
                        push(
                            self,
                            Fx::Appear {
                                id: eid,
                                style: Style::Write,
                                lag: 0.08,
                                subset: None,
                            },
                        );
                    }
                    let lag = spec
                        .lag
                        .unwrap_or(if style == Style::Write { 0.06 } else { 0.0 });
                    if animate {
                        let start = now + dur * 0.15 * k as f64 / n;
                        self.anims.push(Anim {
                            fx: Fx::Appear {
                                id,
                                style,
                                lag,
                                subset: None,
                            },
                            t0: start,
                            dur: dur * (1.0 - 0.15 * (n - 1.0) / n),
                        });
                    }
                }
                self.relayout(now, animate);
            }
            Kind::Remove(ids) => {
                let mut gone: Vec<String> = Vec::new();
                for id in ids {
                    gone.push(id.clone());
                    gone.push(format!("{id}.label"));
                }
                // A box disappears together with the object it frames.
                let mut boxes: Vec<String> = Vec::new();
                for o in &self.objs {
                    if let Some((target, _)) = &o.boxed
                        && gone.iter().any(|id| points_at_object(target, id))
                    {
                        boxes.push(o.id.clone());
                    }
                }
                gone.extend(boxes);
                for id in gone {
                    if let Some(i) = self.find(&id) {
                        if self.objs[i].geo() {
                            let ghost = self.geo_spatial(&self.objs[i], now, 1.0, 1.0);
                            self.objs.remove(i);
                            if animate {
                                self.ghosts.push((ghost, now, dur));
                            }
                            continue;
                        }
                        let draws = self.snapshot(i, now);
                        self.objs.remove(i);
                        push(self, Fx::Vanish { draws });
                    }
                }
                self.relayout(now, animate);
            }
            Kind::Clear => {
                let mut ids: Vec<String> = Vec::new();
                for o in &self.objs {
                    if o.block() || o.boxed.is_some() {
                        ids.push(o.id.clone());
                    }
                }
                for id in ids {
                    if let Some(i) = self.find(&id) {
                        let draws = self.snapshot(i, now);
                        self.objs.remove(i);
                        push(self, Fx::Vanish { draws });
                    }
                }
                self.aliases
                    .retain(|_, (o, _)| self.objs.iter().any(|x| x.id == *o));
                self.relayout(now, animate);
            }
            Kind::Morph { target, to, map } => {
                let Some(i) = self.find(target) else {
                    self.errors.push(format!("morph: no object {target}"));
                    return;
                };
                self.morph_to(i, to.clone(), map, now, dur, animate);
            }
            Kind::Set { target, tex: value } => {
                self.apply_set(target, value, now, dur, animate);
            }
            Kind::Derive { from, obj, map } => {
                self.apply_derive(from, obj, map, now, dur, animate);
            }
            Kind::Fly { from, to, keep } => {
                self.apply_fly(from, to, *keep, now, dur, animate);
            }
            _ => self.apply_style_action(a, now, dur, animate),
        }
        self.changed = true;
    }

    fn apply_set(&mut self, target: &str, value: &str, now: f64, dur: f64, animate: bool) {
        let cut = target.find('[').unwrap_or(target.len());
        let (base, sel) = (
            &target[..cut],
            target[cut..].trim_matches(|c| c == '[' || c == ']'),
        );
        let rc: Vec<usize> = sel
            .split(',')
            .filter_map(|s| s.trim().parse().ok())
            .collect();
        let (oid, item) = match self.find(base) {
            Some(_) => (base.to_owned(), None),
            None => match self.aliases.get(base) {
                Some((o, it)) => (o.clone(), Some(it.clone())),
                None => {
                    self.errors.push(format!("set: no matrix {base}"));
                    return;
                }
            },
        };
        let Some(i) = self.find(&oid) else { return };
        if rc.len() != 2 {
            return;
        }
        let mut content = self.objs[i].content.clone();
        let spec: Option<&mut MatrixSpec> = match (&mut content, &item) {
            (Content::Matrix(m), None) => Some(m),
            (Content::Row(items), Some(it)) => {
                let named = items.iter_mut().find(|x| x.id.as_deref() == Some(it));
                match named {
                    Some(RowItem {
                        content: Content::Matrix(m),
                        ..
                    }) => Some(m),
                    _ => None,
                }
            }
            _ => None,
        };
        if let Some(m) = spec
            && let Some(row) = m.rows.get_mut(rc[0])
            && let Some(cell) = row.get_mut(rc[1])
        {
            *cell = value.to_owned();
        }
        let mut hidden = self.objs[i].hidden.clone();
        self.morph_to(i, content, &[], now, dur, animate);
        let cell = match &item {
            Some(it) => format!("{it}/{},{}", rc[0], rc[1]),
            None => format!("{},{}", rc[0], rc[1]),
        };
        // What was hidden stays hidden, except the cell that just got its value.
        if let Some(shown) = self.objs[i].groups.get(&cell) {
            for j in shown {
                hidden.remove(j);
            }
        }
        self.objs[i].hidden = hidden;
    }
}

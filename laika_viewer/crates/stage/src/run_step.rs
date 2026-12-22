//! Step scheduler (`begin`, `finish`, `duration`) and millisecond animation ticker (`tick`).

use crate::deck::{Action, Content, Kind, ObjSpec};
use crate::run_types::{Stage, steps_of};

impl Stage {
    pub(crate) fn finish(&mut self) {
        let pending = core::mem::take(&mut self.pending);
        for (_, a) in pending {
            self.apply(&a, self.now, false);
        }
        self.anims.clear();
        self.cam.snap();
        for p in self.points.values_mut() {
            p.snap();
        }
        for o in &mut self.objs {
            o.pos.snap();
            o.dim.snap();
            for c in o.colors.values_mut() {
                c.snap();
            }
            o.geo_from = None;
        }
        self.title.2 = -1e9;
        self.say.2 = -1e9;
        self.changed = true;
    }

    pub(crate) fn begin(&mut self, g: usize, now: f64, animate: bool) {
        let Some(ch) = self.chapters.get(self.chapter) else {
            return;
        };
        let st = steps_of(ch);
        let Some(&(s, t)) = st.get(g) else { return };
        let slide = ch.slides[s].clone();
        let step = slide.steps[t].clone();
        self.step = Some(g);
        let mut actions: Vec<Action> = Vec::new();
        if t == 0 && s > 0 && !slide.keep {
            actions.push(Action {
                kind: Kind::Clear,
                dur: Some(0.35),
                with: false,
                delay: 0.0,
            });
        }
        if self.title.0 != slide.title {
            let old = core::mem::replace(&mut self.title.0, slide.title.clone());
            self.title.1 = old;
            self.title.2 = if animate { now } else { -1e9 };
        }
        let say = step.say.clone().unwrap_or_default();
        if self.say.0 != say {
            let old = core::mem::replace(&mut self.say.0, say);
            self.say.1 = old;
            self.say.2 = if animate { now } else { -1e9 };
        }
        for a in step.actions {
            if let Kind::Play(children) = a.kind {
                for (i, mut c) in children.into_iter().enumerate() {
                    c.with = i > 0 || a.with;
                    c.delay += if i == 0 { a.delay } else { 0.0 };
                    actions.push(c);
                }
            } else {
                actions.push(a);
            }
        }
        if !animate {
            for a in &actions {
                self.apply(a, now, false);
            }
            self.finish();
            return;
        }
        let mut t_end = now + 60.0;
        let mut prev_start = t_end;
        for a in actions {
            let start = if a.with { prev_start } else { t_end } + a.delay * 1000.0;
            let dur = self.duration(&a);
            prev_start = start;
            t_end = t_end.max(start + dur);
            self.pending.push((start, a));
        }
        self.changed = true;
    }

    pub(crate) fn duration(&self, a: &Action) -> f64 {
        if let Some(d) = a.dur {
            return d * 1000.0;
        }
        1000.0
            * match &a.kind {
                Kind::Add(objs) => {
                    let is_small = |o: &ObjSpec| {
                        matches!(o.content, Content::Point(_) | Content::Label { .. })
                    };
                    let is_table =
                        |o: &ObjSpec| matches!(o.content, Content::Matrix(_) | Content::Row(_));
                    if objs.iter().all(is_small) {
                        0.4
                    } else if objs.iter().any(is_table) {
                        0.8
                    } else {
                        0.6
                    }
                }
                Kind::Remove(_) | Kind::Color { .. } | Kind::Clear => 0.35,
                Kind::Morph { .. } | Kind::Derive { .. } | Kind::Set { .. } | Kind::Fly { .. } => {
                    0.8
                }
                Kind::Indicate(..) => 0.6,
                Kind::Box { .. } => 0.7,
                Kind::Dim(_) | Kind::Undim(_) => 0.3,
                Kind::Show(_) | Kind::Hide(_) => 0.4,
                Kind::Move { .. } | Kind::Camera(_) | Kind::Wait | Kind::Play(_) => 1.0,
            }
    }

    pub fn tick(&mut self, now: f64) {
        self.now = now;
        while let Some(i) = self.pending.iter().position(|(t, _)| *t <= now) {
            let (t, a) = self.pending.remove(i);
            self.apply(&a, t, true);
            self.changed = true;
        }
        self.anims.retain(|a| a.t0 + a.dur > now);
        for o in &mut self.objs {
            if o.geo_from.as_ref().is_some_and(|(_, t0, d)| t0 + d <= now) {
                o.geo_from = None;
            }
        }
    }
}

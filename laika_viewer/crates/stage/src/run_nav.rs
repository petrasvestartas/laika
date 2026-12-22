//! `Stage` initialization and navigation (`next`, `prev`, `slide`, `chapter_go`, `rebuild`,
//! `open_at`, `set_theme`).

use crate::deck::{Chapter, Index, Theme, chapter_palette};
use crate::font::Fonts;
use crate::run_types::{START_CAM, Stage, steps_of};
use crate::tween::Tween;
use std::collections::HashMap;
use std::rc::Rc;

impl Stage {
    /// Initialize a deck at the start of its first chapter.
    pub fn new(fonts: Rc<Fonts>, index: Index, chapters: Vec<Chapter>) -> Self {
        let mut s = Stage {
            fonts,
            theme: index.theme.unwrap_or_default(),
            index,
            chapters,
            chapter: 0,
            step: None,
            errors: Vec::new(),
            palette: HashMap::new(),
            points: HashMap::new(),
            objs: Vec::new(),
            aliases: HashMap::new(),
            cam: Tween::fixed(START_CAM),
            user: [0.0, 0.0, 1.0],
            anims: Vec::new(),
            pending: Vec::new(),
            title: (String::new(), String::new(), 0.0),
            say: (String::new(), String::new(), 0.0),
            cache: HashMap::new(),
            labels: HashMap::new(),
            split: 0.46,
            spatial: 0,
            pictures: HashMap::new(),
            lens: None,
            objects3: Vec::new(),
            ghosts: Vec::new(),
            cam_serial: 0,
            epoch: 0,
            now: 0.0,
            changed: true,
        };
        if !s.chapters.is_empty() {
            s.reset(0);
        }
        s
    }

    pub fn steps(&self) -> usize {
        self.chapters
            .get(self.chapter)
            .map_or(0, |ch| steps_of(ch).len())
    }

    pub fn progress(&self) -> (usize, usize) {
        let counts: Vec<usize> = self.chapters.iter().map(|ch| steps_of(ch).len()).collect();
        let before: usize = counts
            .get(..self.chapter)
            .map_or(0, |s| s.iter().sum::<usize>());
        let total: usize = counts.iter().sum();
        (before + self.step.map_or(0, |g| g + 1), total.max(1))
    }

    pub fn position(&self) -> (usize, usize) {
        let Some(ch) = self.chapters.get(self.chapter) else {
            return (0, 0);
        };
        let st = steps_of(ch);
        self.step.and_then(|g| st.get(g).copied()).unwrap_or((0, 0))
    }

    pub fn animating(&self) -> bool {
        let now = self.now;
        if !self.pending.is_empty() || !self.ghosts.is_empty() || self.cam.busy(now) {
            return true;
        }
        for anim in &self.anims {
            if anim.t0 + anim.dur > now {
                return true;
            }
        }
        for point in self.points.values() {
            if point.busy(now) {
                return true;
            }
        }
        for o in &self.objs {
            let recoloring = o.colors.values().any(|color| color.busy(now));
            if recoloring || o.pos.busy(now) || o.dim.busy(now) {
                return true;
            }
        }
        now < self.title.2 + 650.0 || now < self.say.2 + 650.0
    }

    pub(crate) fn reset(&mut self, chapter: usize) {
        if self.chapters.is_empty() {
            return;
        }
        self.chapter = chapter.min(self.chapters.len() - 1);
        let ch = &self.chapters[self.chapter];
        self.palette = chapter_palette(self.theme, &ch.overrides);
        self.points = ch
            .points
            .iter()
            .map(|(k, v)| (k.clone(), Tween::fixed(*v)))
            .collect();
        self.split = ch.split;
        self.objs.clear();
        self.aliases.clear();
        self.anims.clear();
        self.pending.clear();
        self.labels.clear();
        self.step = None;
        let first = ch
            .slides
            .first()
            .map_or_else(String::new, |s| s.title.clone());
        self.title = (first, String::new(), 0.0);
        self.say = (String::new(), String::new(), 0.0);
        let spec = ch.camera.clone();
        let cam = self.camera_for(&spec, START_CAM, true);
        self.cam = Tween::fixed(cam);
        self.cam_serial += 1;
        self.epoch += 1;
        self.ghosts.clear();
        self.user = [0.0, 0.0, 1.0];
        self.changed = true;
    }

    pub fn next(&mut self, now: f64) {
        self.now = now;
        if self.animating() {
            self.finish();
        }
        let n = self.steps();
        let g = self.step.map_or(0, |g| g + 1);
        if g < n {
            self.begin(g, now, true);
        } else if self.chapter + 1 < self.chapters.len() {
            self.reset(self.chapter + 1);
            self.begin(0, now, true);
        }
    }

    pub fn prev(&mut self, now: f64) {
        self.now = now;
        match self.step {
            Some(g) if g > 0 => self.rebuild(self.chapter, Some(g - 1)),
            Some(_) => self.rebuild(self.chapter, None),
            None if self.chapter > 0 => {
                let last = steps_of(&self.chapters[self.chapter - 1])
                    .len()
                    .saturating_sub(1);
                self.rebuild(self.chapter - 1, Some(last));
            }
            None => {}
        }
    }

    pub fn slide(&mut self, delta: i32, now: f64) {
        self.now = now;
        let Some(ch) = self.chapters.get(self.chapter) else {
            return;
        };
        let st = steps_of(ch);
        let (s, _) = self.position();
        let unopened = if self.step.is_none() && delta > 0 {
            -1
        } else {
            0
        };
        let target = s as i32 + delta + unopened;
        if target < 0 {
            self.rebuild(self.chapter, None);
            return;
        }
        match st.iter().position(|&(ss, _)| ss as i32 == target) {
            Some(g) => {
                self.rebuild(self.chapter, if g == 0 { None } else { Some(g - 1) });
                self.begin(g, now, true);
            }
            None if delta > 0 && self.chapter + 1 < self.chapters.len() => {
                self.chapter_go(self.chapter + 1, now);
            }
            None => {}
        }
    }

    pub fn chapter_go(&mut self, c: usize, now: f64) {
        self.now = now;
        self.reset(c);
        self.begin(0, now, true);
    }

    pub fn rebuild(&mut self, chapter: usize, g: Option<usize>) {
        self.reset(chapter);
        if let Some(g) = g {
            for k in 0..=g {
                self.begin(k, self.now, false);
            }
        }
        self.changed = true;
    }

    pub fn set_theme(&mut self, theme: Theme, now: f64) {
        if theme == self.theme {
            return;
        }
        self.now = now;
        self.theme = theme;
        self.cache.clear();
        let (cam, user) = (self.cam, self.user);
        self.rebuild(self.chapter, self.step);
        self.cam = cam;
        self.cam.snap();
        self.user = user;
    }

    pub fn open_at(&mut self, chapter: usize, step: usize, now: f64) {
        if self.chapters.is_empty() {
            return;
        }
        self.now = now;
        let c = chapter.saturating_sub(1).min(self.chapters.len() - 1);
        let n = steps_of(&self.chapters[c]).len();
        if step == 0 || n == 0 {
            self.reset(c);
            self.begin(0, now, true);
        } else {
            self.rebuild(c, Some((step - 1).min(n - 1)));
        }
    }
}

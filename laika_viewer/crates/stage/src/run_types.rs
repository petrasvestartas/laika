//! Core `Stage` state machine struct, `1600 × 900` authoring canvas constants,
//! pixel-space `DPrim`/`Draw` primitives, and active animation descriptors (`Fx`, `Anim`).

use crate::deck::{Action, Chapter, Index, Theme};
use crate::font::Fonts;
use crate::geometry::Spatial;
use crate::layout::TypesetMode;
use crate::object::Obj;
use crate::tex::{Expr, Rgba, Shape};
use crate::tween::Tween;
use crate::view::{Cam, Lens};
use std::collections::HashMap;
use std::rc::Rc;

/// Authoring slide design space (`1600 × 900`), letterboxed or portrait-stacked onto the viewport.
pub const W: f32 = 1600.0;
pub const H: f32 = 900.0;
pub(crate) const TOP: f32 = 150.0;
pub(crate) const BOTTOM: f32 = 70.0;
pub(crate) const MARGIN: f32 = 56.0;
pub(crate) const RELAYOUT_MS: f64 = 650.0;
pub(crate) const START_CAM: Cam = Cam {
    yaw: -60.0,
    pitch: 25.0,
    zoom: 60.0,
    center: [0.0; 3],
};

/// One laid-out glyph, rectangle, stroke, or image positioned in slide pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DPrim {
    pub shape: Shape,
    pub x: f32,
    pub y: f32,
    pub color: Rgba,
}

/// Back-to-front draw command in `1600 × 900` slide coordinates (`+y` down).
#[derive(Clone, Debug)]
pub enum Draw {
    Prim(DPrim),
    Label(Vec<DPrim>),
    Path {
        pts: Vec<[f32; 2]>,
        closed: bool,
        width: f32,
        color: Rgba,
        dash: bool,
        fill: Option<Rgba>,
    },
}

#[derive(Clone, Debug)]
pub(crate) enum Fx {
    Appear {
        id: String,
        style: Style,
        lag: f64,
        subset: Option<Vec<usize>>,
    },
    Vanish {
        draws: Vec<Draw>,
    },
    Morph {
        dst: String,
        set: Vec<usize>,
        src: Vec<DPrim>,
        pairs: Vec<(usize, usize)>,
        outs: Vec<usize>,
        ins: Vec<usize>,
        copy: bool,
    },
    Indicate {
        id: String,
        subset: Option<Vec<usize>>,
        color: Rgba,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Style {
    Write,
    Fade,
    Grow,
    Pop,
    Draw,
    None,
}

#[derive(Clone, Debug)]
pub(crate) struct Anim {
    pub(crate) fx: Fx,
    pub(crate) t0: f64,
    pub(crate) dur: f64,
}

impl Anim {
    pub(crate) fn p(&self, now: f64) -> f64 {
        if self.dur <= 0.0 {
            1.0
        } else {
            ((now - self.t0) / self.dur).clamp(0.0, 1.0)
        }
    }
}

/// Interactive Stage presentation state at one chapter/step with live animations and 3D `objects3`.
pub struct Stage {
    pub fonts: Rc<Fonts>,
    pub index: Index,
    pub chapters: Vec<Chapter>,
    pub chapter: usize,
    pub step: Option<usize>,
    pub errors: Vec<String>,
    pub theme: Theme,
    pub(crate) palette: HashMap<String, Rgba>,
    pub(crate) points: HashMap<String, Tween<[f64; 3]>>,
    pub objs: Vec<Obj>,
    pub(crate) aliases: HashMap<String, (String, String)>,
    pub(crate) cam: Tween<Cam>,
    pub user: [f64; 3],
    pub(crate) anims: Vec<Anim>,
    pub(crate) pending: Vec<(f64, Action)>,
    pub title: (String, String, f64),
    pub say: (String, String, f64),
    pub(crate) cache: HashMap<(TypesetMode, u32), HashMap<String, Rc<Expr>>>,
    pub(crate) labels: HashMap<String, [f32; 2]>,
    pub split: f32,
    pub spatial: usize,
    pub pictures: HashMap<String, (u16, f32)>,
    pub lens: Option<Lens>,
    pub objects3: Vec<Spatial>,
    pub(crate) ghosts: Vec<(Vec<Spatial>, f64, f64)>,
    pub cam_serial: u64,
    pub epoch: u64,
    pub now: f64,
    pub changed: bool,
}

pub(crate) fn steps_of(ch: &Chapter) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (s, slide) in ch.slides.iter().enumerate() {
        for t in 0..slide.steps.len() {
            out.push((s, t));
        }
    }
    out
}

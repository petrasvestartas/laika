//! Declarative YAML Stage deck data structures (`Index`, `Chapter`, `Slide`, `Step`,
//! `Action`, `Kind`, `Content`, `MatrixSpec`, `ObjSpec`, `Pos`, `Theme`, `Override`).

use crate::tex::Rgba;
use std::collections::HashMap;

/// Marker prefix for a 3D-pinned picture label: `<PINNED><file>:<height_em>`.
pub const PINNED: &str = "\u{1}picture:";

/// Deck manifest (`index.yaml`): presentation title, chapter filenames, and initial theme.
#[derive(Clone, Debug)]
pub struct Index {
    pub title: String,
    pub chapters: Vec<String>,
    pub theme: Option<Theme>,
}

/// One chapter YAML file: shared 3D scene (`points`, `net`, `grid`, `camera`) and its slides.
#[derive(Clone, Debug)]
pub struct Chapter {
    pub title: String,
    pub palette: HashMap<String, Rgba>,
    pub overrides: Vec<Override>,
    pub points: Vec<(String, [f64; 3])>,
    pub camera: CameraSpec,
    pub split: f32,
    pub grid: Option<Grid>,
    pub slides: Vec<Slide>,
}

#[derive(Clone, Debug)]
pub struct Grid {
    pub center: [f64; 2],
    pub size: f64,
    pub step: f64,
    pub z: f64,
}

#[derive(Clone, Debug, Default)]
pub struct CameraSpec {
    pub yaw: Option<f64>,
    pub pitch: Option<f64>,
    pub zoom: Option<f64>,
    pub center: Option<Pos>,
    pub fit: Vec<Pos>,
    pub view: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Slide {
    pub title: String,
    pub keep: bool,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug)]
pub struct Step {
    pub say: Option<String>,
    pub actions: Vec<Action>,
}

#[derive(Clone, Debug)]
pub struct Action {
    pub kind: Kind,
    pub dur: Option<f64>,
    pub with: bool,
    pub delay: f64,
}

#[derive(Clone, Debug)]
pub enum Kind {
    Add(Vec<ObjSpec>),
    Remove(Vec<String>),
    Morph {
        target: String,
        to: Content,
        map: Vec<(String, String)>,
    },
    Derive {
        from: String,
        obj: Box<ObjSpec>,
        map: Vec<(String, String)>,
    },
    Fly {
        from: String,
        to: String,
        keep: bool,
    },
    Indicate(Vec<String>, Option<String>),
    Box {
        id: String,
        target: String,
        color: Option<String>,
    },
    Color {
        target: String,
        color: String,
    },
    Move {
        point: String,
        to: Pos,
    },
    Camera(CameraSpec),
    Wait,
    Set {
        target: String,
        tex: String,
    },
    Dim(Vec<String>),
    Undim(Vec<String>),
    Clear,
    Show(Vec<String>),
    Hide(Vec<String>),
    Play(Vec<Action>),
}

#[derive(Clone, Debug)]
pub enum Content {
    Point(Pos),
    Line { a: Pos, b: Pos, arrow: bool },
    Polyline { pts: Vec<Pos>, closed: bool },
    Cuboid { a: Pos, b: Pos },
    Drawing(Vec<FlatSpec>),
    Label { at: Pos, tex: String },
    Tex(String),
    Text(String),
    Code(String),
    Image { src: String, height: f32 },
    Matrix(MatrixSpec),
    Row(Vec<RowItem>),
}

#[derive(Clone, Debug)]
pub struct FlatSpec {
    pub kind: FlatKind,
    pub points: Vec<[f64; 2]>,
    pub color: Option<String>,
    pub fill: Option<String>,
    pub width: Option<f64>,
    pub size: Option<f64>,
    pub opacity: Option<f64>,
    pub dash: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FlatKind {
    Point,
    Line,
    Arrow,
    Polyline,
    Polygon,
}

#[derive(Clone, Debug)]
pub struct RowItem {
    pub id: Option<String>,
    pub content: Content,
    pub color: Option<String>,
    pub width: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct MatrixSpec {
    pub rows: Vec<Vec<String>>,
    pub name: Option<String>,
    pub rowlabels: Vec<String>,
    pub collabels: Vec<String>,
    pub empty: bool,
    pub signs: bool,
    pub cell: Option<f64>,
    pub colors: Vec<Vec<Option<String>>>,
    pub pattern: bool,
}

#[derive(Clone, Debug)]
pub struct ObjSpec {
    pub id: String,
    pub content: Content,
    pub color: Option<String>,
    pub size: Option<f64>,
    pub width: Option<f64>,
    pub dash: bool,
    pub align: Option<String>,
    pub at: Option<[f64; 2]>,
    pub anim: Option<String>,
    pub label: Option<String>,
    pub label_color: Option<String>,
    pub dir: Option<[f64; 2]>,
    pub lag: Option<f64>,
    pub gap: Option<f64>,
    pub panel: Option<String>,
    pub opacity: Option<f64>,
}

#[derive(Clone, Debug)]
pub enum Pos {
    Name(String),
    Abs([Scalar; 3]),
    Expr(String),
}

#[derive(Clone, Debug)]
pub enum Scalar {
    N(f64),
    E(String),
}

/// Ground theme (`Light` paper white by default, or `Dark` black ground).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Light,
    Dark,
}

impl Theme {
    pub fn parse(s: &str) -> Option<Theme> {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" | "white" => Some(Theme::Light),
            "dark" | "black" => Some(Theme::Dark),
            _ => None,
        }
    }

    pub fn toggled(self) -> Theme {
        match self {
            Theme::Light => Theme::Dark,
            Theme::Dark => Theme::Light,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Override {
    pub name: String,
    pub light: String,
    pub dark: String,
}

pub fn plain(id: String, content: Content) -> ObjSpec {
    ObjSpec {
        id,
        content,
        color: None,
        size: None,
        width: None,
        dash: false,
        align: None,
        at: None,
        anim: None,
        label: None,
        label_color: None,
        dir: None,
        lag: None,
        gap: None,
        panel: None,
        opacity: None,
    }
}

pub(crate) fn act(kind: Kind) -> Action {
    Action {
        kind,
        dur: None,
        with: false,
        delay: 0.0,
    }
}

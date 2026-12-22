//! Core TeX AST, token, style, atom-class, and laid-out primitive (`Expr`, `Prim`, `Shape`) types.

use crate::font::{FontId, Fonts};

/// Linear/sRGB normalised `[r, g, b, a]` colour in `0..=1`.
pub type Rgba = [f32; 4];

/// A drawable piece of a formula in `em` units (`+y` down from the baseline).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Glyph {
        font: FontId,
        gid: u16,
        size: f32,
    },
    Rect {
        w: f32,
        h: f32,
        radius: f32,
        fill: f32,
        stroke: f32,
    },
    Stroke {
        dx: f32,
        dy: f32,
        width: f32,
    },
    Image {
        index: u16,
        w: f32,
        h: f32,
    },
}

/// Positioned shape (`x, y` is the glyph pen point or the rect's top-left corner).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prim {
    pub shape: Shape,
    pub x: f32,
    pub y: f32,
    pub color: Option<Rgba>,
    pub part: Option<u16>,
}

/// Laid-out mathematical formula, code listing, or wrapped prose block in `em` units.
#[derive(Clone, Debug, Default)]
pub struct Expr {
    pub prims: Vec<Prim>,
    pub parts: Vec<String>,
    pub w: f32,
    pub h: f32,
    pub d: f32,
    pub align: Option<f32>,
    pub unknown: Vec<String>,
}

impl Shape {
    /// Morph-matching identity key: equal `(font, gid)` glyphs, rules, strokes, or images.
    pub fn ident(&self) -> u64 {
        match *self {
            Shape::Glyph { font, gid, .. } => (u64::from(font) << 16) | u64::from(gid),
            Shape::Rect { .. } => 1 << 40,
            Shape::Stroke { .. } => 2 << 40,
            Shape::Image { index, .. } => (3 << 40) | u64::from(index),
        }
    }

    /// Scale the shape by `k`, preserving `Rect` corner radius and outline width until pixel scaling.
    pub fn resized(self, k: f32) -> Shape {
        match self {
            Shape::Glyph { font, gid, size } => Shape::Glyph {
                font,
                gid,
                size: size * k,
            },
            Shape::Rect {
                w,
                h,
                radius,
                fill,
                stroke,
            } => Shape::Rect {
                w: w * k,
                h: h * k,
                radius,
                fill,
                stroke,
            },
            Shape::Stroke { dx, dy, width } => Shape::Stroke {
                dx: dx * k,
                dy: dy * k,
                width: width * k,
            },
            Shape::Image { index, w, h } => Shape::Image {
                index,
                w: w * k,
                h: h * k,
            },
        }
    }
}

impl Expr {
    /// Indices of `prims` tagged with the `{{...}}` part named `key`.
    pub fn part(&self, key: &str) -> Vec<usize> {
        let mut ids: Vec<u16> = Vec::new();
        for (id, name) in self.parts.iter().enumerate() {
            if name == key {
                ids.push(id as u16);
            }
        }
        let mut tagged = Vec::new();
        for (i, prim) in self.prims.iter().enumerate() {
            if let Some(id) = prim.part
                && ids.contains(&id)
            {
                tagged.push(i);
            }
        }
        tagged
    }
}

/// Knuth TeX atom classes governing inter-atom spacing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Class {
    Ord,
    Op,
    Bin,
    Rel,
    Open,
    Close,
    Punct,
    Inner,
}

/// Mathematical Unicode alphabet variant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Variant {
    Italic,
    Upright,
    Bold,
    BoldItalic,
}

/// TeX math style (`0` display, `1` text, `2` script, `3` scriptscript) and cramping flag.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Style {
    pub(crate) level: u8,
    pub(crate) cramped: bool,
}

impl Style {
    pub(crate) const DISPLAY: Style = Style {
        level: 0,
        cramped: false,
    };
    pub(crate) const TEXT: Style = Style {
        level: 1,
        cramped: false,
    };

    pub(crate) fn scale(self, f: &Fonts) -> f32 {
        match self.level {
            0 | 1 => 1.0,
            2 => f.c.script,
            _ => f.c.script_script,
        }
    }

    pub(crate) fn sup(self) -> Style {
        Style {
            level: if self.level < 2 { 2 } else { 3 },
            cramped: self.cramped,
        }
    }

    pub(crate) fn sub(self) -> Style {
        Style {
            cramped: true,
            ..self.sup()
        }
    }

    pub(crate) fn num(self) -> Style {
        Style {
            level: (self.level + 1).clamp(1, 3),
            cramped: self.cramped,
        }
    }

    pub(crate) fn den(self) -> Style {
        Style {
            cramped: true,
            ..self.num()
        }
    }

    pub(crate) fn cramp(self) -> Style {
        Style {
            cramped: true,
            ..self
        }
    }

    pub(crate) fn script(self) -> bool {
        self.level >= 2
    }
}

/// Parsed TeX AST node.
#[derive(Clone, Debug)]
pub(crate) enum Node {
    Char(char, Variant),
    Group(Vec<Node>),
    Scripts {
        base: Box<Node>,
        sup: Option<Box<Node>>,
        sub: Option<Box<Node>>,
    },
    Frac {
        num: Vec<Node>,
        den: Vec<Node>,
        style: Option<Style>,
    },
    Sqrt(Vec<Node>),
    Delim {
        left: Option<char>,
        right: Option<char>,
        body: Vec<Node>,
    },
    Big(char, f32, Class),
    Text(String, bool),
    Space(f32),
    OpGlyph(char, bool),
    OpWord(String, bool),
    Accent(char, Vec<Node>, bool),
    Overline(Vec<Node>),
    Underline(Vec<Node>),
    Brace {
        body: Vec<Node>,
        label: Option<Vec<Node>>,
        under: bool,
    },
    Cancel(Vec<Node>),
    XArrow(Vec<Node>, char),
    Phantom(Vec<Node>),
    Boxed(Vec<Node>),
    StyleSet(Style),
    ColorPush(Rgba),
    ColorPop,
    PartPush(u16),
    PartPop,
    Align,
}

/// Lexed TeX token.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Tok {
    Cmd(String),
    Ch(char),
    Open,
    Close,
    Sup,
    Sub,
    PartOpen,
    PartClose,
    Amp,
    Raw(String),
}

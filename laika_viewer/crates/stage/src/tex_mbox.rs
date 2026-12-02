//! OpenType `MATH` sub-formula box (`MBox`), typesetting context (`Ctx`), glyph/character
//! measurement, and inline `\text{...}` box builders.

use crate::font::{BOLD, FontId, Fonts, MATH, TEXT};
use crate::tex_symbols::{class_of, map_char};
use crate::tex_types::{Class, Prim, Rgba, Shape, Style, Variant};

/// Laid-out sub-formula box in `em` units (`+y` down from baseline).
#[derive(Clone, Debug, Default)]
pub(crate) struct MBox {
    pub(crate) w: f32,
    pub(crate) h: f32,
    pub(crate) d: f32,
    pub(crate) items: Vec<Prim>,
    pub(crate) italic: f32,
    pub(crate) single: Option<u16>,
    pub(crate) class: Option<Class>,
    pub(crate) align: Option<f32>,
    pub(crate) rel: Option<f32>,
}

impl MBox {
    pub(crate) fn shift(&mut self, dx: f32, dy: f32) {
        for p in &mut self.items {
            p.x += dx;
            p.y += dy;
        }
    }

    pub(crate) fn put(&mut self, mut other: MBox, x: f32, up: f32) {
        other.shift(x, -up);
        self.items.extend(other.items);
    }

    pub(crate) fn tag(&mut self, color: Option<Rgba>, part: Option<u16>) {
        for p in &mut self.items {
            p.color = p.color.or(color);
            p.part = p.part.or(part);
        }
    }
}

pub(crate) struct Ctx<'a> {
    pub(crate) f: &'a Fonts,
}

pub(crate) fn rect(x: f32, top_up: f32, w: f32, h: f32) -> Prim {
    Prim {
        shape: Shape::Rect {
            w,
            h,
            radius: 0.0,
            fill: 1.0,
            stroke: 0.0,
        },
        x,
        y: -top_up,
        color: None,
        part: None,
    }
}

impl Ctx<'_> {
    pub(crate) fn glyph(&self, font: FontId, gid: u16, s: f32) -> MBox {
        let m = self.f.metrics(font, gid);
        MBox {
            w: m.advance * s,
            h: m.height.max(0.0) * s,
            d: m.depth.max(0.0) * s,
            items: vec![Prim {
                shape: Shape::Glyph { font, gid, size: s },
                x: 0.0,
                y: 0.0,
                color: None,
                part: None,
            }],
            italic: m.italic * s,
            single: (font == MATH).then_some(gid),
            ..MBox::default()
        }
    }

    pub(crate) fn char_box(&self, c: char, v: Variant, st: Style) -> MBox {
        let s = st.scale(self.f);
        let c = match c {
            '-' => '−',
            '*' => '∗',
            _ => c,
        };
        let found = self
            .f
            .glyph(MATH, map_char(c, v))
            .or_else(|| self.f.glyph(MATH, c));
        let mut b = match found {
            Some((font, gid)) => self.glyph(font, gid, s),
            None => MBox {
                w: 0.5 * s,
                ..MBox::default()
            },
        };
        b.class = Some(class_of(c));
        b
    }

    pub(crate) fn text_box(&self, text: &str, bold: bool, st: Style) -> MBox {
        let s = st.scale(self.f);
        let font = if bold { BOLD } else { TEXT };
        let mut b = MBox {
            class: Some(Class::Ord),
            ..MBox::default()
        };
        let mut x = 0.0;
        for c in text.chars() {
            if c == ' ' {
                x += self
                    .f
                    .glyph(font, ' ')
                    .map_or(0.333, |(fo, g)| self.f.metrics(fo, g).advance)
                    * s;
                continue;
            }
            if let Some((fo, g)) = self.f.glyph(font, c) {
                let gb = self.glyph(fo, g, s);
                b.h = b.h.max(gb.h);
                b.d = b.d.max(gb.d);
                let w = gb.w;
                b.put(gb, x, 0.0);
                x += w;
            }
        }
        b.w = x;
        b
    }
}

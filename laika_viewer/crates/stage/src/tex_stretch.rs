//! OpenType `MATH` `MathVariants` vertical/horizontal stretchy glyph assembly and big operators.

use crate::font::{Construction, MATH, Part};
use crate::tex_box::{Ctx, MBox};
use crate::tex_symbols::class_of;
use crate::tex_types::{Class, Prim, Shape, Style, Variant};

impl Ctx<'_> {
    pub(crate) fn stretch_v(&self, ch: char, size: f32, s: f32, center: bool) -> MBox {
        let Some((_, gid)) = self.f.glyph(MATH, ch) else {
            return MBox::default();
        };
        let con = self.f.construction(gid, false);
        let mut b = self.pick(gid, &con, size, s, false);
        if center {
            let lift = self.f.c.axis * s - (b.h - b.d) / 2.0;
            b.shift(0.0, -lift);
            b.h += lift;
            b.d -= lift;
        }
        b.class = Some(class_of(ch));
        b
    }

    pub(crate) fn stretch_h(&self, ch: char, size: f32, s: f32) -> MBox {
        let Some((_, gid)) = self.f.glyph(MATH, ch) else {
            return MBox::default();
        };
        let con = self.f.construction(gid, true);
        let mut b = self.pick(gid, &con, size, s, true);
        if let [
            Prim {
                shape: Shape::Glyph { font, gid, .. },
                ..
            },
        ] = b.items.as_slice()
        {
            let m = self.f.metrics(*font, *gid);
            b.shift(-m.left * s, 0.0);
            b.w = (m.right - m.left) * s;
        }
        b
    }

    fn pick(&self, gid: u16, con: &Construction, size: f32, s: f32, horizontal: bool) -> MBox {
        for &(g, adv) in &con.variants {
            if adv * s >= size {
                return self.glyph(MATH, g, s);
            }
        }
        if con.parts.is_empty() {
            return match con.variants.last() {
                Some(&(g, _)) => self.glyph(MATH, g, s),
                None => self.glyph(MATH, gid, s),
            };
        }
        self.assemble(&con.parts, size, s, horizontal)
    }

    fn assemble(&self, parts: &[Part], size: f32, s: f32, horizontal: bool) -> MBox {
        let o = self.f.overlap * s;
        let span = |seq: &[Part]| {
            seq.iter().map(|p| p.advance * s).sum::<f32>() - o * (seq.len().max(1) - 1) as f32
        };
        let mut seq: Vec<Part> = Vec::new();
        let mut reps = 0_usize;
        loop {
            seq.clear();
            for p in parts {
                for _ in 0..if p.extender { reps } else { 1 } {
                    seq.push(*p);
                }
            }
            if span(&seq) >= size || reps > 64 {
                break;
            }
            reps += 1;
        }
        let room: Vec<f32> = seq
            .windows(2)
            .map(|w| (w[0].end.min(w[1].start) * s - o).max(0.0))
            .collect();
        let total_room: f32 = room.iter().sum();
        let excess = (span(&seq) - size).max(0.0).min(total_room);
        let mut b = MBox::default();
        let mut cursor = 0.0;
        for (i, p) in seq.iter().enumerate() {
            let m = self.f.metrics(MATH, p.gid);
            let mut g = self.glyph(MATH, p.gid, s);
            if horizontal {
                g.shift(cursor - m.left * s, 0.0);
                b.h = b.h.max(g.h);
                b.d = b.d.max(g.d);
            } else {
                g.shift(0.0, -(cursor + m.depth * s));
                b.w = b.w.max(g.w);
            }
            b.items.extend(g.items);
            cursor += if i + 1 < seq.len() {
                let extra = if total_room > 0.0 {
                    excess * room[i] / total_room
                } else {
                    0.0
                };
                p.advance * s - o - extra
            } else {
                p.advance * s
            };
        }
        if horizontal {
            b.w = cursor;
        } else {
            b.h = cursor;
        }
        b
    }

    pub(crate) fn op_glyph(&self, ch: char, st: Style) -> MBox {
        let s = st.scale(self.f);
        let mut b = if st.level == 0 {
            self.stretch_v(ch, self.f.c.display_op_min * s, s, true)
        } else {
            let mut b = self.char_box(ch, Variant::Upright, st);
            let lift = self.f.c.axis * s - (b.h - b.d) / 2.0;
            b.shift(0.0, -lift);
            b.h += lift;
            b.d -= lift;
            b
        };
        b.class = Some(Class::Op);
        b.single = None;
        b
    }
}

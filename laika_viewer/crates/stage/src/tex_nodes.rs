//! TeX AST node dispatcher (`Ctx::node`) plus accents, over/underlines, horizontal
//! braces, `\cancel`, extensible `\xrightarrow`, `\phantom`, and `\boxed` frames.

use crate::font::MATH;
use crate::tex_box::{Ctx, MBox, rect};
use crate::tex_symbols::class_of;
use crate::tex_types::{Class, Node, Prim, Shape, Style, Variant};

impl Ctx<'_> {
    pub(crate) fn node(&self, n: &Node, st: Style) -> MBox {
        let f = self.f;
        let c = &f.c;
        let s = st.scale(f);
        match n {
            Node::Char(ch, v) => self.char_box(*ch, *v, st),
            Node::Group(list) => {
                let mut b = self.list(list, st);
                b.class = Some(Class::Ord);
                b
            }
            Node::Text(t, bold) => self.text_box(t, *bold, st),
            Node::Space(em) => MBox {
                w: em * s,
                ..MBox::default()
            },
            Node::Scripts { base, sup, sub } => {
                self.scripts(base, sup.as_deref(), sub.as_deref(), st)
            }
            Node::Frac { num, den, style } => self.frac(num, den, *style, st),
            Node::Sqrt(body) => self.sqrt(body, st),
            Node::Delim { left, right, body } => self.delim_box(*left, *right, body, st),
            Node::Big(ch, size, class) => {
                let mut b = self.stretch_v(*ch, size * s, s, true);
                b.class = Some(if *class == Class::Inner {
                    class_of(*ch)
                } else {
                    *class
                });
                b
            }
            Node::OpGlyph(ch, _) => self.op_glyph(*ch, st),
            Node::OpWord(name, _) => {
                let mut b = MBox {
                    class: Some(Class::Op),
                    ..MBox::default()
                };
                let mut x = 0.0;
                for ch in name.chars() {
                    let g = self.char_box(ch, Variant::Upright, st);
                    b.h = b.h.max(g.h);
                    b.d = b.d.max(g.d);
                    let w = g.w;
                    b.put(g, x, 0.0);
                    x += w;
                }
                b.w = x;
                b
            }
            Node::Accent(acc, body, wide) => self.accent(*acc, body, *wide, st),
            Node::Overline(body) => {
                let bb = self.list(body, st.cramp());
                let t = c.overbar_rule * s;
                let top = bb.h + c.overbar_gap * s + t;
                let mut b = MBox {
                    w: bb.w,
                    h: top + c.overbar_extra * s,
                    d: bb.d,
                    class: Some(Class::Ord),
                    ..MBox::default()
                };
                b.items.push(rect(0.0, top, bb.w, t));
                b.put(bb, 0.0, 0.0);
                b
            }
            Node::Underline(body) => {
                let bb = self.list(body, st);
                let t = c.underbar_rule * s;
                let bottom = bb.d + c.underbar_gap * s + t;
                let mut b = MBox {
                    w: bb.w,
                    h: bb.h,
                    d: bottom + c.underbar_extra * s,
                    class: Some(Class::Ord),
                    ..MBox::default()
                };
                b.items.push(rect(0.0, -bottom + t, bb.w, t));
                b.put(bb, 0.0, 0.0);
                b
            }
            Node::Brace { body, label, under } => self.brace(body, label.as_deref(), *under, st),
            Node::Cancel(body) => {
                let mut b = self.list(body, st);
                let pad = 0.06 * s;
                b.items.push(Prim {
                    shape: Shape::Stroke {
                        dx: b.w + 2.0 * pad,
                        dy: -(b.h + b.d + 2.0 * pad),
                        width: 0.055 * s,
                    },
                    x: -pad,
                    y: b.d + pad,
                    color: None,
                    part: None,
                });
                b.class = Some(Class::Ord);
                b.single = None;
                b
            }
            Node::XArrow(label, ch) => {
                let lb = self.list(label, st.sup());
                let w = (lb.w + 0.7 * s).max(1.6 * s);
                let arrow = self.stretch_h(*ch, w, s);
                let lift = c.axis * s - (arrow.h - arrow.d) / 2.0;
                let (ah, aw, lw) = (arrow.h + lift, arrow.w, lb.w);
                let y = ah + 0.1 * s + lb.d;
                let mut b = MBox {
                    w: aw,
                    h: y + lb.h,
                    d: 0.0,
                    class: Some(Class::Rel),
                    ..MBox::default()
                };
                b.put(arrow, 0.0, lift);
                b.put(lb, (aw - lw) / 2.0, y);
                b
            }
            Node::Phantom(body) => {
                let mut b = self.list(body, st);
                b.items.clear();
                b
            }
            Node::Boxed(body) => {
                let bb = self.list(body, st);
                let pad = 0.25 * s;
                let mut b = MBox {
                    w: bb.w + 2.0 * pad,
                    h: bb.h + pad,
                    d: bb.d + pad,
                    class: Some(Class::Ord),
                    ..MBox::default()
                };
                b.items.push(Prim {
                    shape: Shape::Rect {
                        w: b.w,
                        h: b.h + b.d,
                        radius: 0.15 * s,
                        fill: 0.0,
                        stroke: 0.04 * s,
                    },
                    x: 0.0,
                    y: -b.h,
                    color: None,
                    part: None,
                });
                b.put(bb, pad, 0.0);
                b
            }
            _ => MBox::default(),
        }
    }

    fn accent(&self, acc: char, body: &[Node], wide: bool, st: Style) -> MBox {
        let f = self.f;
        let s = st.scale(f);
        let bb = self.list(body, st.cramp());
        let attach = match bb.single {
            Some(g) => f.accent_attach(g).map_or(bb.w / 2.0, |a| a * s),
            None => bb.w / 2.0,
        };
        let acc_box = if wide {
            self.stretch_h(acc, bb.w, s)
        } else {
            f.glyph(MATH, acc)
                .map(|(fo, g)| self.glyph(fo, g, s))
                .unwrap_or_default()
        };
        let am = match acc_box.items.first().map(|p| p.shape) {
            Some(Shape::Glyph { font, gid, .. }) if !wide => {
                let m = f.metrics(font, gid);
                f.accent_attach(gid)
                    .map_or((m.left + m.right) / 2.0 * s, |a| a * s)
            }
            _ => acc_box.w / 2.0,
        };
        let lift = (bb.h - f.c.accent_base * s).max(0.0);
        let mut b = MBox {
            w: bb.w,
            h: bb.h.max(acc_box.h + lift),
            d: bb.d,
            italic: bb.italic,
            class: Some(Class::Ord),
            ..MBox::default()
        };
        b.put(bb, 0.0, 0.0);
        b.put(acc_box, attach - am, lift);
        b
    }

    fn brace(&self, body: &[Node], label: Option<&[Node]>, under: bool, st: Style) -> MBox {
        let s = st.scale(self.f);
        let bb = self.list(body, st);
        let brace = self.stretch_h(if under { '⏟' } else { '⏞' }, bb.w, s);
        let gap = 0.12 * s;
        let mut b = MBox {
            w: bb.w,
            h: bb.h,
            d: bb.d,
            class: Some(Class::Ord),
            ..MBox::default()
        };
        let bw = brace.w;
        if under {
            let base = -(bb.d + gap + brace.h);
            let bottom = -base + brace.d;
            b.d = bottom;
            b.put(brace, (bb.w - bw) / 2.0, base);
            if let Some(l) = label {
                let lb = self.list(l, st.sub());
                let y = -(bottom + gap + lb.h);
                b.d = -y + lb.d;
                let lw = lb.w;
                b.put(lb, (bb.w - lw) / 2.0, y);
                b.w = b.w.max(lw);
            }
        } else {
            let base = bb.h + gap + brace.d;
            let top = base + brace.h;
            b.h = top;
            b.put(brace, (bb.w - bw) / 2.0, base);
            if let Some(l) = label {
                let lb = self.list(l, st.sup());
                let y = top + gap + lb.d;
                b.h = y + lb.h;
                let lw = lb.w;
                b.put(lb, (bb.w - lw) / 2.0, y);
                b.w = b.w.max(lw);
            }
        }
        b.put(bb, 0.0, 0.0);
        b
    }
}

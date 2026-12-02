//! OpenType `MATH` horizontal atom list layout (`Ctx::list`), unary/binary `-`
//! reclassification, and Knuth `mu` inter-atom spacing.

use crate::font::MATH;
pub(crate) use crate::tex_mbox::{Ctx, MBox, rect};
use crate::tex_parse::marker;
use crate::tex_symbols::spacing;
use crate::tex_types::{Class, Expr, Node, Prim, Rgba, Shape, Style};

impl Ctx<'_> {
    pub(crate) fn list(&self, nodes: &[Node], mut st: Style) -> MBox {
        let mut out = MBox::default();
        let (mut x, mut prev) = (0.0_f32, None::<Class>);
        let (mut colors, mut parts, mut aligns) = (Vec::new(), Vec::new(), Vec::new());
        let mut atoms: Vec<(MBox, Option<Rgba>, Option<u16>)> = Vec::new();
        for n in nodes {
            match n {
                Node::ColorPush(c) => colors.push(*c),
                Node::ColorPop => _ = colors.pop(),
                Node::PartPush(p) => parts.push(*p),
                Node::PartPop => _ = parts.pop(),
                Node::StyleSet(s) => st = *s,
                Node::Align => aligns.push(atoms.len()),
                Node::Group(inner)
                    if inner.iter().any(marker) && !inner.is_empty() && is_transparent(inner) =>
                {
                    let mut flat = Vec::new();
                    flatten(inner, &mut flat);
                    let sub =
                        self.atoms(&flat, st, &mut colors, &mut parts, &mut aligns, atoms.len());
                    atoms.extend(sub);
                }
                n => atoms.push((
                    self.node(n, st),
                    colors.last().copied(),
                    parts.last().copied(),
                )),
            }
        }
        let n = atoms.len();
        for i in 0..n {
            if atoms[i].0.class == Some(Class::Bin) {
                let before = (0..i).rev().find_map(|j| atoms[j].0.class);
                let after = (i + 1..n).find_map(|j| atoms[j].0.class);
                let lone = matches!(
                    before,
                    None | Some(Class::Bin | Class::Op | Class::Rel | Class::Open | Class::Punct)
                ) || matches!(after, Some(Class::Rel | Class::Close | Class::Punct));
                if lone {
                    atoms[i].0.class = Some(Class::Ord);
                }
            }
        }
        let mu = st.scale(self.f) / 18.0;
        for (i, (mut b, color, part)) in atoms.into_iter().enumerate() {
            if let (Some(p), Some(c)) = (prev, b.class) {
                let sp = spacing(p, c);
                if sp > 0 || (sp < 0 && !st.script()) {
                    x += match sp.abs() {
                        1 => 3.0,
                        2 => 4.0,
                        _ => 5.0,
                    } * mu;
                }
            }
            if aligns.first() == Some(&i) && out.align.is_none() {
                out.align = Some(x);
            }
            if b.class == Some(Class::Rel) && out.rel.is_none() {
                out.rel = Some(x);
            }
            prev = b.class.or(prev);
            b.tag(color, part);
            out.h = out.h.max(b.h);
            out.d = out.d.max(b.d);
            let (w, italic) = (b.w, b.italic);
            out.put(b, x, 0.0);
            x += w;
            out.italic = italic;
        }
        if aligns.first().is_some_and(|&i| i >= n) && out.align.is_none() {
            out.align = Some(x);
        }
        out.w = x;
        if n == 1
            && let [
                Prim {
                    shape:
                        Shape::Glyph {
                            font: MATH, gid, ..
                        },
                    ..
                },
            ] = out.items.as_slice()
        {
            out.single = Some(*gid);
        }
        out
    }

    fn atoms(
        &self,
        nodes: &[Node],
        mut st: Style,
        colors: &mut Vec<Rgba>,
        parts: &mut Vec<u16>,
        aligns: &mut Vec<usize>,
        base: usize,
    ) -> Vec<(MBox, Option<Rgba>, Option<u16>)> {
        let mut out = Vec::new();
        for n in nodes {
            match n {
                Node::ColorPush(c) => colors.push(*c),
                Node::ColorPop => _ = colors.pop(),
                Node::PartPush(p) => parts.push(*p),
                Node::PartPop => _ = parts.pop(),
                Node::StyleSet(s) => st = *s,
                Node::Align => aligns.push(base + out.len()),
                n => out.push((
                    self.node(n, st),
                    colors.last().copied(),
                    parts.last().copied(),
                )),
            }
        }
        out
    }
}

fn is_transparent(inner: &[Node]) -> bool {
    matches!(inner.first(), Some(Node::PartPush(_) | Node::ColorPush(_)))
}

fn flatten(inner: &[Node], out: &mut Vec<Node>) {
    for n in inner {
        match n {
            Node::Group(g) if is_transparent(g) => flatten(g, out),
            other => out.push(other.clone()),
        }
    }
}

pub(crate) fn finish(b: MBox, parts: Vec<String>) -> Expr {
    Expr {
        prims: b.items,
        parts,
        w: b.w,
        h: b.h,
        d: b.d,
        align: b.align.or(b.rel),
        unknown: Vec::new(),
    }
}

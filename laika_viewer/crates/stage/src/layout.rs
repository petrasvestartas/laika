//! 2D slide column layout: cached TeX compilation (`TypesetMode`), horizontal `row:` slots,
//! `=`-aligned equation groups, auto-shrinking wide blocks, and smooth vertical scroll fitting.

use crate::deck::{Content, PINNED, RowItem};
use crate::font::Fonts;
use crate::object::Align;
use crate::run_types::{BOTTOM, H, MARGIN, RELAYOUT_MS, Stage, TOP, W};
use crate::tex::{self, Expr, Prim, Rgba, Shape};
use crate::tween::Tween;
use std::collections::HashMap;
use std::rc::Rc;

/// Cached typesetting style used across display equations, inline labels, and prose headers.
#[derive(Clone, Copy, Hash, PartialEq, Eq, Debug)]
pub(crate) enum TypesetMode {
    DisplayMath,
    InlineMath,
    Prose,
    BoldProse,
}

pub(crate) fn typeset_cached(
    fonts: &Fonts,
    palette: &HashMap<String, Rgba>,
    cache: &mut HashMap<(TypesetMode, u32), HashMap<String, Rc<Expr>>>,
    errors: &mut Vec<String>,
    src: &str,
    mode: TypesetMode,
    width: f32,
) -> Rc<Expr> {
    let bucket_key = (mode, width.to_bits());
    if let Some(e) = cache.get(&bucket_key).and_then(|m| m.get(src)) {
        return e.clone();
    }
    let e = Rc::new(match mode {
        TypesetMode::DisplayMath => tex::typeset(fonts, src, palette, false),
        TypesetMode::InlineMath => tex::typeset(fonts, src, palette, true),
        TypesetMode::Prose => tex::prose(fonts, src, palette, width, false),
        TypesetMode::BoldProse => tex::prose(fonts, &format!("**{src}**"), palette, width, false),
    });
    for u in &e.unknown {
        let msg = format!("unknown TeX command {u} in `{src}`");
        if !errors.contains(&msg) {
            errors.push(msg);
        }
    }
    if cache.values().map(HashMap::len).sum::<usize>() > 4000 {
        cache.clear();
    }
    cache
        .entry(bucket_key)
        .or_default()
        .insert(src.to_owned(), e.clone());
    e
}

impl Stage {
    pub(crate) fn color(&self, name: Option<&str>, fallback: &str) -> Rgba {
        let name = name.unwrap_or(fallback);
        self.palette
            .get(name)
            .copied()
            .or_else(|| tex::hex(name))
            .or_else(|| self.palette.get("ink").copied())
            .unwrap_or([1.0; 4])
    }

    pub(crate) fn typeset(&mut self, src: &str, mode: TypesetMode, width: f32) -> Rc<Expr> {
        let (f, p) = (&self.fonts, &self.palette);
        typeset_cached(f, p, &mut self.cache, &mut self.errors, src, mode, width)
    }

    fn picture(&self, src: &str, height: f32) -> Expr {
        let mut pic = Expr::default();
        if let Some(&(index, aspect)) = self.pictures.get(src) {
            let (w, h, ax) = (aspect * height, height, self.fonts.c.axis);
            pic.prims.push(Prim {
                shape: Shape::Image { index, w, h },
                x: 0.0,
                y: -h / 2.0 - ax,
                color: None,
                part: None,
            });
            (pic.w, pic.h, pic.d) = (w, h / 2.0 + ax, h / 2.0 - ax);
        } else {
            pic.unknown.push(format!("picture {src}"));
        }
        pic
    }

    fn panel(&self) -> (f32, f32) {
        (self.split * W + MARGIN * 0.6, W - MARGIN)
    }

    pub(crate) fn compile(
        &mut self,
        content: &Content,
        size: f32,
        row_color: Option<Rgba>,
    ) -> (Rc<Expr>, HashMap<String, Vec<usize>>) {
        let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
        let expr = match content {
            Content::Tex(s) => self.typeset(s, TypesetMode::DisplayMath, 0.0),
            Content::Label { tex, .. } => match tex.strip_prefix(PINNED) {
                Some(pic) => {
                    let (src, height) = pic.rsplit_once(':').unwrap_or((pic, "7"));
                    Rc::new(self.picture(src, height.parse().unwrap_or(7.0)))
                }
                None => self.typeset(tex, TypesetMode::InlineMath, 0.0),
            },
            Content::Text(s) => {
                let (x0, x1) = self.panel();
                self.typeset(s, TypesetMode::Prose, (x1 - x0) / size)
            }
            Content::Code(s) => Rc::new(tex::code(&self.fonts, s, &self.palette)),
            Content::Image { src, height } => Rc::new(self.picture(src, *height)),
            Content::Matrix(spec) => {
                let (e, g) = self.matrix(spec);
                groups = g;
                Rc::new(e)
            }
            Content::Row(items) => self.compile_row(items, size, row_color, &mut groups),
            _ => Rc::new(Expr::default()),
        };
        for key in &expr.parts {
            groups.insert(format!("part:{key}"), expr.part(key));
        }
        (expr, groups)
    }

    fn compile_row(
        &mut self,
        items: &[RowItem],
        size: f32,
        row_color: Option<Rgba>,
        groups: &mut HashMap<String, Vec<usize>>,
    ) -> Rc<Expr> {
        let (mut out, mut x, mut prev_matrix) = (Expr::default(), 0.0_f32, false);
        for (i, item) in items.iter().enumerate() {
            let is_matrix = matches!(item.content, Content::Matrix(_));
            if i > 0 {
                x += if is_matrix && prev_matrix { 0.42 } else { 0.3 };
            }
            prev_matrix = is_matrix;
            let color = item
                .color
                .as_deref()
                .map(|c| self.color(Some(c), "ink"))
                .or(row_color);
            let (e, g) = self.compile(&item.content, size, None);
            let width = item.width.map_or(e.w, |w| w as f32);
            let (offset, base) = (x + (width - e.w) / 2.0, out.prims.len());
            out.prims.extend(e.prims.iter().map(|p| Prim {
                x: p.x + offset,
                color: p.color.or(color),
                part: None,
                ..*p
            }));
            if let Some(id) = &item.id {
                groups.insert(id.clone(), (base..out.prims.len()).collect());
                for (k, v) in &g {
                    groups.insert(
                        format!("{id}/{k}"),
                        v.iter().map(|idx| idx + base).collect(),
                    );
                }
            }
            for key in &e.parts {
                groups
                    .entry(format!("part:{key}"))
                    .or_default()
                    .extend(e.part(key).iter().map(|idx| idx + base));
            }
            (out.h, out.d, x) = (out.h.max(e.h), out.d.max(e.d), x + width);
        }
        out.w = x;
        Rc::new(out)
    }

    pub(crate) fn relayout(&mut self, now: f64, animate: bool) {
        let (x0, x1) = self.panel();
        let pw = x1 - x0;
        let idx: Vec<usize> = (0..self.objs.len())
            .filter(|&i| self.objs[i].block() && self.objs[i].at.is_none())
            .collect();
        for &i in &idx {
            let o = &mut self.objs[i];
            o.fit = (pw / (o.expr.w * o.size).max(1.0)).min(1.0);
        }
        let mut lefts = vec![0.0_f32; idx.len()];
        let mut k = 0;
        while k < idx.len() {
            let o = &self.objs[idx[k]];
            if o.align == Align::Equals && o.expr.align.is_some() {
                let mut end = k;
                while end < idx.len()
                    && self.objs[idx[end]].align == Align::Equals
                    && self.objs[idx[end]].expr.align.is_some()
                {
                    end += 1;
                }
                let measure = |s: &Stage| {
                    let l = (k..end)
                        .map(|j| s.objs[idx[j]].expr.align.unwrap_or(0.0) * s.objs[idx[j]].scale())
                        .fold(0.0_f32, f32::max);
                    let r = (k..end)
                        .map(|j| {
                            let o = &s.objs[idx[j]];
                            (o.expr.w - o.expr.align.unwrap_or(0.0)) * o.scale()
                        })
                        .fold(0.0_f32, f32::max);
                    (l, r)
                };
                let (mut l, mut r) = measure(self);
                if l + r > pw {
                    let f = pw / (l + r);
                    for &oi in &idx[k..end] {
                        self.objs[oi].fit = (self.objs[oi].fit * f).min(f);
                    }
                    (l, r) = measure(self);
                }
                let left = x0 + ((pw - l - r) / 2.0).max(0.0);
                for j in k..end {
                    let o = &self.objs[idx[j]];
                    lefts[j] = left + l - o.expr.align.unwrap_or(0.0) * o.scale();
                }
                k = end;
            } else {
                let w = o.expr.w * o.scale();
                lefts[k] = if o.align == Align::Left {
                    x0
                } else {
                    x0 + (pw - w) / 2.0
                };
                k += 1;
            }
        }
        let (mut y, mut tops) = (TOP, Vec::with_capacity(idx.len()));
        for (j, &i) in idx.iter().enumerate() {
            let o = &self.objs[i];
            if j > 0 {
                y += o.gap;
            }
            tops.push(y);
            y += (o.expr.h + o.expr.d) * o.scale();
        }
        let shift = (y - TOP - (H - BOTTOM - TOP)).max(0.0);
        for (j, &i) in idx.iter().enumerate() {
            let target = [lefts[j], tops[j] - shift];
            let o = &mut self.objs[i];
            if !o.placed || !animate {
                (o.pos, o.placed) = (Tween::fixed(target), true);
            } else if (o.pos.to[0] - target[0]).abs() > 0.1 || (o.pos.to[1] - target[1]).abs() > 0.1
            {
                o.pos.set(target, now, RELAYOUT_MS);
            }
        }
        for o in &mut self.objs {
            if let (true, Some(at)) = (o.block(), o.at) {
                (o.pos, o.placed) = (Tween::fixed(at), true);
            }
        }
    }

    pub fn palette(&self, name: &str) -> Rgba {
        self.color(Some(name), "ink")
    }

    pub fn chrome(&mut self, text: &str, bold: bool, width: f32) -> Rc<Expr> {
        let m = if bold {
            TypesetMode::BoldProse
        } else {
            TypesetMode::Prose
        };
        self.typeset(text, m, width)
    }
}

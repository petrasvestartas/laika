//! Row/column margin labels, bottom matrix title (`name`), and positive-origin normalization
//! for Stage square-cell matrices.

use crate::deck::MatrixSpec;
use crate::layout::TypesetMode;
use crate::run_types::Stage;
use crate::tex::{Expr, Prim, Shape};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy)]
pub(crate) struct MatrixMetrics {
    pub(crate) left: f32,
    pub(crate) top: f32,
    pub(crate) cw: f32,
    pub(crate) ch: f32,
    pub(crate) g: f32,
    pub(crate) mw: f32,
    pub(crate) mh: f32,
    pub(crate) ls: f32,
}

fn push_prim(out: &mut Expr, p: Prim) -> usize {
    out.prims.push(p);
    out.prims.len() - 1
}

fn scale_glyph_only(shape: Shape, s: f32) -> Shape {
    if let Shape::Glyph { font, gid, size } = shape {
        Shape::Glyph {
            font,
            gid,
            size: size * s,
        }
    } else {
        shape
    }
}

pub(crate) fn append_matrix_labels_and_name(
    stage: &mut Stage,
    spec: &MatrixSpec,
    mm: &MatrixMetrics,
    rl: &[Rc<Expr>],
    cl: &[Rc<Expr>],
    out: &mut Expr,
    groups: &mut HashMap<String, Vec<usize>>,
) {
    let dim = stage.color(Some("dim"), "dim");
    for (r, lab) in rl.iter().enumerate() {
        let y = mm.top + r as f32 * (mm.ch + mm.g) + mm.ch / 2.0 + (lab.h - lab.d) * mm.ls / 2.0;
        let x = mm.left - 0.3 - lab.w * mm.ls;
        for p in &lab.prims {
            let mut q = *p;
            q.x = x + p.x * mm.ls;
            q.y = y + p.y * mm.ls;
            q.shape = scale_glyph_only(p.shape, mm.ls);
            q.color = q.color.or(Some(dim));
            let i = push_prim(out, q);
            groups.entry("labels".into()).or_default().push(i);
            groups.entry(format!("{r},:")).or_default().push(i);
        }
    }
    for (c, lab) in cl.iter().enumerate() {
        let y = mm.top - 0.28;
        let x = mm.left + c as f32 * (mm.cw + mm.g) + (mm.cw - lab.w * mm.ls) / 2.0;
        out.h = out.h.max(-(y - lab.h * mm.ls));
        for p in &lab.prims {
            let mut q = *p;
            q.x = x + p.x * mm.ls;
            q.y = y - lab.d * mm.ls + p.y * mm.ls;
            q.shape = scale_glyph_only(p.shape, mm.ls);
            q.color = q.color.or(Some(dim));
            let i = push_prim(out, q);
            groups.entry("labels".into()).or_default().push(i);
            groups.entry(format!(":,{c}")).or_default().push(i);
        }
    }
    if let Some(name) = &spec.name {
        let nb = stage.typeset(name, TypesetMode::InlineMath, 0.0);
        let ns = 0.9_f32;
        let y = mm.top + mm.mh + 0.3 + nb.h * ns;
        let x = mm.left + (mm.mw - nb.w * ns) / 2.0;
        out.d = y + nb.d * ns;
        for p in &nb.prims {
            let mut q = *p;
            q.x = x + p.x * ns;
            q.y = y + p.y * ns;
            q.shape = scale_glyph_only(p.shape, ns);
            let i = push_prim(out, q);
            groups.entry("name".into()).or_default().push(i);
        }
        out.w = out.w.max(x + nb.w * ns);
    }
    let mut min_x = 0.0_f32;
    for p in &out.prims {
        min_x = min_x.min(p.x);
    }
    if min_x < 0.0 {
        for p in &mut out.prims {
            p.x -= min_x;
        }
        out.w -= min_x;
    }
}

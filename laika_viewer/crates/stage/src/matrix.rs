//! Square-cell matrix layout: vivid pink/blue sign fills, luminance-contrasted numeric
//! entries, sparsity patterns (`> 14 × 14`), and cell group indices.

use crate::deck::MatrixSpec;
use crate::layout::TypesetMode;
use crate::matrix_labels::{MatrixMetrics, append_matrix_labels_and_name};
use crate::run_types::Stage;
use crate::tex::{Expr, Prim, Rgba, Shape};
use std::collections::HashMap;
use std::rc::Rc;

impl Stage {
    pub(crate) fn matrix(&mut self, spec: &MatrixSpec) -> (Expr, HashMap<String, Vec<usize>>) {
        let e = 0.8_f32;
        let blank = Rc::new(Expr::default());
        let entries: Vec<Vec<Rc<Expr>>> = spec
            .rows
            .iter()
            .map(|r| {
                r.iter()
                    .map(|t| {
                        if spec.pattern {
                            blank.clone()
                        } else {
                            self.typeset(t, TypesetMode::InlineMath, 0.0)
                        }
                    })
                    .collect()
            })
            .collect();
        let maxw = entries
            .iter()
            .flatten()
            .map(|x| x.w * e)
            .fold(0.0_f32, f32::max);
        let maxh = entries
            .iter()
            .flatten()
            .map(|x| (x.h + x.d) * e)
            .fold(0.0_f32, f32::max);
        let (rows, cols) = (spec.rows.len(), spec.rows.first().map_or(1, Vec::len));
        let longest = rows.max(cols) as f32;
        let ch = match spec.cell {
            Some(c) => c as f32,
            None if spec.pattern => 9.0 / longest,
            None => 1.3_f32.max(maxh + 0.5),
        };
        let cw = if spec.pattern {
            ch
        } else if maxw + 0.45 > ch * 1.15 {
            maxw + 0.5
        } else {
            ch.max(maxw + 0.45)
        };
        let g = if spec.pattern { 0.0 } else { 0.07 * ch.min(cw) };
        let mw = cols as f32 * cw + cols.saturating_sub(1) as f32 * g;
        let mh = rows as f32 * ch + rows.saturating_sub(1) as f32 * g;
        let axis = self.fonts.c.axis;
        let ls = 0.62_f32;
        let rl: Vec<Rc<Expr>> = spec
            .rowlabels
            .iter()
            .map(|t| self.typeset(t, TypesetMode::InlineMath, 0.0))
            .collect();
        let cl: Vec<Rc<Expr>> = spec
            .collabels
            .iter()
            .map(|t| self.typeset(t, TypesetMode::InlineMath, 0.0))
            .collect();
        let rlw = rl.iter().map(|x| x.w * ls).fold(0.0_f32, f32::max);
        let left = if rl.is_empty() { 0.0 } else { rlw + 0.3 };
        let top = -(axis + mh / 2.0);
        let mut out = Expr {
            w: left + mw,
            h: axis + mh / 2.0,
            d: mh / 2.0 - axis,
            ..Expr::default()
        };
        let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
        let neutral = self.color(Some("cell"), "cell");
        let mut cell_idx: Vec<Vec<Option<usize>>> = vec![vec![None; cols]; rows];
        let mut fills = vec![vec![neutral; cols]; rows];
        let (ink, ground) = (self.color(Some("ink"), "ink"), self.color(Some("bg"), "bg"));
        if spec.pattern {
            out.prims.push(Prim {
                shape: Shape::Rect {
                    w: mw,
                    h: mh,
                    radius: 0.0,
                    fill: 1.0,
                    stroke: 0.0,
                },
                x: left,
                y: top,
                color: Some(neutral),
                part: None,
            });
        }
        for r in 0..rows {
            for c in 0..cols {
                let raw = spec
                    .rows
                    .get(r)
                    .and_then(|row| row.get(c))
                    .map_or("", String::as_str);
                let value = raw.replace('−', "-").trim().parse::<f64>().ok();
                let named = spec
                    .colors
                    .get(r)
                    .and_then(|row| row.get(c))
                    .cloned()
                    .flatten();
                let entry = raw.trim();
                let sign = match value {
                    Some(v) if v > 1e-12 => 1,
                    Some(v) if v < -1e-12 => -1,
                    Some(_) => 0,
                    None if entry.is_empty() => 0,
                    None if entry.starts_with('-') => -1,
                    None => 1,
                };
                if spec.pattern && sign == 0 {
                    continue;
                }
                let color = match (named, sign) {
                    (Some(n), _) => self.color(Some(&n), "cell"),
                    (None, 1) if spec.signs => self.color(Some("pos"), "pos"),
                    (None, -1) if spec.signs => self.color(Some("neg"), "neg"),
                    _ => neutral,
                };
                fills[r][c] = color;
                out.prims.push(Prim {
                    shape: Shape::Rect {
                        w: cw,
                        h: ch,
                        radius: 0.0,
                        fill: 1.0,
                        stroke: 0.0,
                    },
                    x: left + c as f32 * (cw + g),
                    y: top + r as f32 * (ch + g),
                    color: Some(color),
                    part: None,
                });
                cell_idx[r][c] = Some(out.prims.len() - 1);
            }
        }
        let light = |c: Rgba| 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
        for r in 0..rows {
            for c in 0..cols {
                let Some(ci) = cell_idx[r][c] else { continue };
                let ex = &entries[r][c];
                let x = left + c as f32 * (cw + g) + (cw - ex.w * e) / 2.0;
                let y = top + r as f32 * (ch + g) + ch / 2.0 + (ex.h - ex.d) * e / 2.0;
                let mut ids = vec![ci];
                let fill = light(fills[r][c]);
                let on = if (light(ink) - fill).abs() >= (light(ground) - fill).abs() {
                    ink
                } else {
                    ground
                };
                for p in &ex.prims {
                    let mut q = *p;
                    q.color = q.color.or(Some(on));
                    q.x = x + p.x * e;
                    q.y = y + p.y * e;
                    q.shape = p.shape.resized(e);
                    q.part = None;
                    out.prims.push(q);
                    ids.push(out.prims.len() - 1);
                }
                for k in [format!("{r},{c}"), format!("{r},:"), format!(":,{c}")] {
                    groups.entry(k).or_default().extend(ids.iter().copied());
                }
                groups
                    .entry("entries".into())
                    .or_default()
                    .extend(ids[1..].iter().copied());
                groups.entry("cells".into()).or_default().push(ci);
            }
        }
        let mm = MatrixMetrics {
            left,
            top,
            cw,
            ch,
            g,
            mw,
            mh,
            ls,
        };
        append_matrix_labels_and_name(self, spec, &mm, &rl, &cl, &mut out, &mut groups);
        (out, groups)
    }
}

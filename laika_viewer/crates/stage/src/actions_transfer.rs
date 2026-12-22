//! `Stage` `Derive` and `Fly` glyph-transfer actions across formulas, labels, and matrix cells.

use crate::deck::ObjSpec;
use crate::morph::match_prims;
use crate::run_types::{Anim, Fx, Stage};
use std::collections::HashMap;

impl Stage {
    pub(crate) fn apply_derive(
        &mut self,
        from: &str,
        obj: &ObjSpec,
        map: &[(String, String)],
        now: f64,
        dur: f64,
        animate: bool,
    ) {
        let Some((si, subset)) = self.resolve(from) else {
            self.errors.push(format!("derive: no source {from}"));
            return;
        };
        let src_prims = self.prims_of(si, now);
        let src_expr = self.objs[si].expr.clone();
        let src_geo = self.objs[si].geo().then(|| self.ctrl(&self.objs[si], now));
        let mut o = self.make(obj);
        let id = o.id.clone();
        if let Some(g) = src_geo {
            o.geo_from = animate.then_some((g, now, dur));
            self.insert(o);
            self.relayout(now, animate);
            return;
        }
        self.insert(o);
        self.relayout(now, animate);
        let Some(di) = self.find(&id) else { return };
        // Without a selector, every visible glyph of the source takes part.
        let sset: Vec<usize> = match subset {
            Some(chosen) => chosen,
            None => {
                let hidden = &self.objs[si].hidden;
                let all = 0..src_expr.prims.len();
                all.filter(|j| !hidden.contains(j)).collect()
            }
        };
        let dst = &self.objs[di];
        let dset: Vec<usize> = (0..dst.expr.prims.len()).collect();
        let sg = &self.objs[si].groups;
        let (pairs, _, ins) = match_prims(&src_expr, &sset, &dst.expr, &dset, map, sg, &dst.groups);
        if animate {
            self.anims.push(Anim {
                fx: Fx::Morph {
                    dst: id,
                    set: dset,
                    src: src_prims,
                    pairs,
                    outs: Vec::new(),
                    ins,
                    copy: true,
                },
                t0: now,
                dur,
            });
        }
    }

    pub(crate) fn apply_fly(
        &mut self,
        from: &str,
        to: &str,
        keep: bool,
        now: f64,
        dur: f64,
        animate: bool,
    ) {
        let (Some((si, ss)), Some((di, ds))) = (self.resolve(from), self.resolve(to)) else {
            self.errors
                .push(format!("fly: cannot resolve {from} -> {to}"));
            return;
        };
        let src_prims = self.prims_of(si, now);
        let src_expr = self.objs[si].expr.clone();
        let sset: Vec<usize> = ss.unwrap_or_else(|| (0..src_expr.prims.len()).collect());
        let dset: Vec<usize> = ds.unwrap_or_else(|| (0..self.objs[di].expr.prims.len()).collect());
        for j in &dset {
            self.objs[di].hidden.remove(j);
        }
        let dst_expr = self.objs[di].expr.clone();
        let none = HashMap::new();
        let (pairs, _, ins) = match_prims(&src_expr, &sset, &dst_expr, &dset, &[], &none, &none);
        let id = self.objs[di].id.clone();
        if !keep {
            for j in &sset {
                self.objs[si].hidden.insert(*j);
            }
        }
        if animate {
            self.anims.push(Anim {
                fx: Fx::Morph {
                    dst: id,
                    set: dset,
                    src: src_prims,
                    pairs,
                    outs: Vec::new(),
                    ins,
                    copy: true,
                },
                t0: now,
                dur,
            });
        }
    }
}

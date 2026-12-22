//! Vanish and LCS glyph-morph animation overlays appended on top of `Stage::frame`.

use crate::draw::fade;
use crate::morph::lerp_prim;
use crate::run_types::{DPrim, Draw, Fx, Stage};
use crate::tween::{smooth, with_alpha};

/// The primitive with its opacity multiplied by `f`.
fn faded(prim: &DPrim, f: f32) -> Draw {
    Draw::Prim(DPrim {
        color: with_alpha(prim.color, prim.color[3] * f),
        ..*prim
    })
}

impl Stage {
    pub(crate) fn append_morph_overlays(&self, out: &mut Vec<Draw>, now: f64) {
        for a in &self.anims {
            let p = a.p(now);
            if now < a.t0 {
                match &a.fx {
                    Fx::Vanish { draws } => out.extend(draws.iter().cloned()),
                    Fx::Morph {
                        src,
                        outs,
                        copy: false,
                        ..
                    } => {
                        for &i in outs {
                            if let Some(prim) = src.get(i) {
                                out.push(Draw::Prim(*prim));
                            }
                        }
                    }
                    _ => {}
                }
                continue;
            }
            match &a.fx {
                Fx::Vanish { draws } => {
                    let f = 1.0 - smooth(p) as f32;
                    for d in draws {
                        out.push(fade(d.clone(), f));
                    }
                }
                Fx::Morph {
                    dst,
                    src,
                    pairs,
                    outs,
                    ins,
                    copy,
                    ..
                } => {
                    let Some(di) = self.find(dst) else { continue };
                    let live = self.prims_of(di, now);
                    let t = smooth(p) as f32;
                    if !copy {
                        let f = (1.0 - p as f32 * 1.7).clamp(0.0, 1.0);
                        for &i in outs {
                            if let Some(prim) = src.get(i) {
                                out.push(faded(prim, f));
                            }
                        }
                    }
                    for &(s, d) in pairs {
                        if let (Some(&s_prim), Some(&target)) = (src.get(s), live.get(d)) {
                            let (mut from, mut tgt) = (s_prim, target);
                            if tgt.color[3] <= 0.0 {
                                tgt.color[3] = from.color[3];
                            }
                            if from.color[3] <= 0.0 {
                                from.color[3] = tgt.color[3];
                            }
                            out.push(Draw::Prim(lerp_prim(&from, &tgt, t)));
                        }
                    }
                    let f = smooth(f64::from(((p as f32 - 0.35) / 0.65).clamp(0.0, 1.0))) as f32;
                    for &d in ins {
                        if let Some(prim) = live.get(d) {
                            out.push(faded(prim, f));
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

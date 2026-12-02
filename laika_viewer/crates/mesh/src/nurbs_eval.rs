//! Zero-allocation `f64` stack Cox-de Boor evaluators (`cox_de_boor_f64`, `eval_curve_fast`,
//! `eval_surface_fast`, `sample_nurbs_curve`) avoiding `laika_rs` per-sample `Vec`/`String` allocs.

use crate::curves::{curve_pen_px, push_raw_segments};
use crate::extract::{DisplayBatch, ExtractLimits, grow_bounds_xyz};
use crate::layout::{STROKE_ARROWHEAD, StrokeSegment, pack_rgba8};
use crate::nurbs_ext::{SpanGpuMeta, emit_curve_spans};
use crate::nurbs_gpu::MAX_GPU_NURBS_ORDER;
use crate::nurbs_spans::{curve_span_steps, push_norm_knots};
use crate::octahedral::NO_FACING;
use laika_rs::{Arrowhead, NurbsCurve, NurbsSurface};
use laika_viewer_model::{Error, Result};

/// Maximum NURBS order evaluated on CPU stack arrays without heap allocation (`degree <= 15`).
pub const MAX_STACK_NURBS_ORDER: usize = 16;

/// Zero-allocation `f64` Cox-de Boor basis & 1st derivative (`order <= 16`, OpenNURBS knot slice).
pub fn cox_de_boor_f64(
    knots: &[f64],
    span: usize,
    order: usize,
    t: f64,
) -> ([f64; MAX_STACK_NURBS_ORDER], [f64; MAX_STACK_NURBS_ORDER]) {
    let mut b = [0.0_f64; MAX_STACK_NURBS_ORDER];
    let mut db = [0.0_f64; MAX_STACK_NURBS_ORDER];
    let mut left = [0.0_f64; MAX_STACK_NURBS_ORDER];
    let mut right = [0.0_f64; MAX_STACK_NURBS_ORDER];
    let ord = order.clamp(2, MAX_STACK_NURBS_ORDER);
    let off = ord - 2 + span;
    b[0] = 1.0;
    let deg = ord - 1;
    for j in 1..ord {
        left[j] = t - knots.get(off + 1 - j).copied().unwrap_or(0.0);
        right[j] = knots.get(off + j).copied().unwrap_or(1.0) - t;
        let (mut saved, mut dsaved) = (0.0_f64, 0.0_f64);
        for r in 0..j {
            let denom = right[r + 1] + left[j - r];
            let temp = if denom.abs() > 1.0e-30 {
                b[r] / denom
            } else {
                0.0
            };
            if j == deg {
                let term = (deg as f64) * temp;
                db[r] = dsaved - term;
                dsaved = term;
            }
            b[r] = saved + right[r + 1] * temp;
            saved = left[j - r] * temp;
        }
        if j == deg {
            db[deg] = dsaved;
        }
        b[j] = saved;
    }
    (b, db)
}

/// Zero-allocation stack evaluation of `NurbsCurve` at `t` (`order <= 16`).
pub(crate) fn eval_curve_fast(c: &NurbsCurve, t: f64) -> [f64; 3] {
    let ord = c.order();
    if !(2..=MAX_STACK_NURBS_ORDER).contains(&ord) || c.cv_count() < ord {
        let p = c.point_at(t);
        return [p[0], p[1], p[2]];
    }
    let span = find_span_open(c.nurbsknot_array(), ord, c.cv_count(), t);
    let (b, _) = cox_de_boor_f64(c.nurbsknot_array(), span, ord, t);
    let mut h = [0.0_f64; 4];
    for (i, &bi) in b[..ord].iter().enumerate() {
        if let Some((wx, wy, wz, w)) = c.get_cv_4d(span + i) {
            h[0] += bi * wx;
            h[1] += bi * wy;
            h[2] += bi * wz;
            h[3] += bi * w;
        }
    }
    let iw = if h[3].abs() > 1.0e-14 {
        1.0 / h[3]
    } else {
        1.0
    };
    [h[0] * iw, h[1] * iw, h[2] * iw]
}

/// Zero-allocation stack evaluation of `(point, raw Su x Sv normal)` on `NurbsSurface`.
pub(crate) fn eval_surface_fast(srf: &NurbsSurface, u: f64, v: f64) -> ([f64; 3], [f64; 3]) {
    let (ou, ov, cu, cv) = (srf.order(0), srf.order(1), srf.cv_count(0), srf.cv_count(1));
    if ou > MAX_STACK_NURBS_ORDER || ov > MAX_STACK_NURBS_ORDER || cu < ou || cv < ov {
        let p = srf.point_at(u, v).unwrap_or_default();
        let n = srf.normal_at(u, v);
        return ([p[0], p[1], p[2]], [n[0], n[1], n[2]]);
    }
    let su_i = find_span_open(&srf.m_nurbsknot[0], ou, cu, u);
    let sv_i = find_span_open(&srf.m_nurbsknot[1], ov, cv, v);
    let (bu, dbu) = cox_de_boor_f64(&srf.m_nurbsknot[0], su_i, ou, u);
    let (bv, dbv) = cox_de_boor_f64(&srf.m_nurbsknot[1], sv_i, ov, v);
    let (mut s, mut su, mut sv) = ([0.0_f64; 4], [0.0_f64; 4], [0.0_f64; 4]);
    for i in 0..ou {
        for j in 0..ov {
            if let Some((wx, wy, wz, w)) = srf.get_cv_4d(su_i + i, sv_i + j) {
                let cv4 = [wx, wy, wz, w];
                let (w0, wu, wv) = (bu[i] * bv[j], dbu[i] * bv[j], bu[i] * dbv[j]);
                for k in 0..4 {
                    s[k] += w0 * cv4[k];
                    su[k] += wu * cv4[k];
                    sv[k] += wv * cv4[k];
                }
            }
        }
    }
    let w = if s[3].abs() > 1.0e-14 { s[3] } else { 1.0 };
    let (iw, iw2) = (1.0 / w, 1.0 / (w * w));
    let du = [0, 1, 2].map(|k| (su[k] * w - s[k] * su[3]) * iw2);
    let dv = [0, 1, 2].map(|k| (sv[k] * w - s[k] * sv[3]) * iw2);
    (
        [s[0] * iw, s[1] * iw, s[2] * iw],
        [
            du[1] * dv[2] - du[2] * dv[1],
            du[2] * dv[0] - du[0] * dv[2],
            du[0] * dv[1] - du[1] * dv[0],
        ],
    )
}

pub(crate) fn sample_nurbs_curve(curve: &NurbsCurve, limits: ExtractLimits) -> Vec<[f64; 3]> {
    let spans = curve_span_steps(curve, limits);
    if spans.is_empty() {
        return Vec::new();
    }
    let total: usize = spans.iter().map(|s| s.steps).sum();
    let mut pts = Vec::with_capacity(total + 1);
    for (idx, span) in spans.iter().enumerate() {
        let [ta, tb] = span.domain;
        let steps = span.steps;
        let last = idx + 1 == spans.len();
        let end = if last { steps } else { steps - 1 };
        for s in 0..=end {
            let t = if last && s == steps {
                tb
            } else {
                ta + (tb - ta) * (s as f64 / steps as f64)
            };
            pts.push(eval_curve_fast(curve, t));
        }
    }
    pts
}

fn find_span_open(knots: &[f64], order: usize, cv_count: usize, t: f64) -> usize {
    let off = order - 2;
    let n_spans = cv_count - order + 1;
    if t <= knots[off] {
        return 0;
    }
    if t >= knots[off + n_spans] {
        return n_spans - 1;
    }
    let (mut lo, mut hi) = (0, n_spans);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if t < knots[off + mid] {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    lo
}

pub(crate) fn push_nurbs_curve_gpu(
    out: &mut DisplayBatch,
    curve: &NurbsCurve,
    object_row: u32,
    rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    let (n_cv, ord, (t0, t1)) = (curve.cv_count(), curve.order(), curve.domain());
    if !curve.is_valid() || n_cv < 2 || ord < 2 || n_cv < ord || t1 <= t0 {
        return Ok(());
    }
    let w_px = curve_pen_px(curve.width);
    if ord > MAX_GPU_NURBS_ORDER {
        for i in 0..n_cv {
            let (wx, wy, wz, w) = curve.get_cv_4d(i).unwrap_or((0.0, 0.0, 0.0, 1.0));
            if !wx.is_finite() || !wy.is_finite() || !wz.is_finite() || !w.is_finite() {
                return Err(Error::non_finite("NurbsCurve control point"));
            }
        }
        let pts = sample_nurbs_curve(curve, limits);
        return push_raw_segments(
            out,
            &pts,
            object_row,
            rgba,
            w_px,
            NO_FACING,
            curve.arrowhead,
            0,
            limits,
        );
    }
    let spans = curve_span_steps(curve, limits);
    if spans.is_empty() {
        return Ok(());
    }
    let cv_base = out.nurbs.cvs.len() as u32;
    out.nurbs.cvs.reserve(n_cv);
    for i in 0..n_cv {
        let (wx, wy, wz, w) = curve.get_cv_4d(i).unwrap_or((0.0, 0.0, 0.0, 1.0));
        if !wx.is_finite() || !wy.is_finite() || !wz.is_finite() || !w.is_finite() {
            return Err(Error::non_finite("NurbsCurve control point"));
        }
        let iw = if w.abs() > 1.0e-12 { 1.0 / w } else { 1.0 };
        grow_bounds_xyz(&mut out.local_bounds, [wx * iw, wy * iw, wz * iw]);
        out.nurbs
            .cvs
            .push([wx as f32, wy as f32, wz as f32, w as f32]);
    }
    let (p_start, p_end) = (eval_curve_fast(curve, t0), eval_curve_fast(curve, t1));
    grow_bounds_xyz(&mut out.local_bounds, p_start);
    grow_bounds_xyz(&mut out.local_bounds, p_end);
    if out.snap_endpoints.len() + 2 <= 256 {
        out.snap_endpoints.extend_from_slice(&[p_start, p_end]);
    }
    let knot_base = push_norm_knots(&mut out.nurbs.knots, curve.nurbsknot_array(), t0, t1);
    let color_rgba = pack_rgba8(rgba);
    let meta = SpanGpuMeta {
        cv_base,
        knot_base,
        order: ord as u32,
        object_row,
        color_rgba,
        domain_min: t0,
        inv_domain: 1.0 / (t1 - t0),
        width_px: w_px,
    };
    let end_arrow = matches!(curve.arrowhead, Arrowhead::END | Arrowhead::BOTH);
    emit_curve_spans(out, &spans, meta, end_arrow, None);
    if matches!(curve.arrowhead, Arrowhead::START | Arrowhead::BOTH) {
        let dt = (spans[0].domain[1] - spans[0].domain[0]) / (spans[0].steps.max(1) as f64);
        let p1 = eval_curve_fast(curve, t0 + dt);
        out.strokes.push(StrokeSegment {
            p0: p1.map(|v| v as f32),
            width_px: w_px,
            p1: p_start.map(|v| v as f32),
            object_row,
            color_rgba,
            head_kind: STROKE_ARROWHEAD,
            sub_id: 0,
            facing_oct: NO_FACING,
        });
    }
    Ok(())
}

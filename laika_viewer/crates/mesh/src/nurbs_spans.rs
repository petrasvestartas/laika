//! Adaptive knot-span step planners (`surface_span_steps`, `curve_span_steps`), periodic/smooth
//! border seam detection, high-order (`degree > 7`) CPU fallback, and NURBS unit tests.

use crate::extract::{DisplayBatch, ExtractLimits, dist_sq, dot3, grow_bounds_xyz, unit_f32};
use crate::layout::{GpuVertex, STROKE_SURFACE_EDGE, StrokeSegment};
use crate::nurbs_eval::eval_surface_fast;
use crate::octahedral::{NO_FACING, oct32_encode};
use laika_rs::{NurbsCurve, NurbsSurface};
use laika_viewer_model::Result;

#[derive(Clone, Copy, Debug)]
pub(crate) struct SpanInterval {
    pub knot_span: usize,
    pub domain: [f64; 2],
    pub steps: usize,
}

pub(crate) fn push_norm_knots(out: &mut Vec<f32>, knots: &[f64], d0: f64, d1: f64) -> u32 {
    let base = out.len() as u32;
    let inv = if (d1 - d0).abs() > 1.0e-30 {
        1.0 / (d1 - d0)
    } else {
        1.0
    };
    out.extend(knots.iter().map(|&k| ((k - d0) * inv) as f32));
    base
}

pub(crate) fn curve_span_steps(curve: &NurbsCurve, limits: ExtractLimits) -> Vec<SpanInterval> {
    let (ord, n_cv) = (curve.order(), curve.cv_count());
    let knots = curve.nurbsknot_array();
    if ord < 2 || n_cv < ord || knots.len() < ord + n_cv - 2 {
        return Vec::new();
    }
    let off = ord - 2;
    let mut non_zero = Vec::with_capacity(n_cv - ord + 1);
    for sp in 0..=(n_cv - ord) {
        let (ta, tb) = (knots[off + sp], knots[off + sp + 1]);
        if tb > ta + 1.0e-14 {
            non_zero.push((sp, [ta, tb]));
        }
    }
    if non_zero.is_empty() {
        return Vec::new();
    }
    let per_span = if ord <= 2 {
        1
    } else {
        let turn = cv_chain_turning_deg(curve.cv_count(), |i| euclid_curve_cv(curve, i));
        let span_cnt = non_zero.len();
        ((turn / 3.5).ceil() as usize)
            .max(span_cnt * 8)
            .clamp(16, limits.max_segments.min(512))
            .div_ceil(span_cnt)
            .max(2)
    };
    non_zero
        .into_iter()
        .map(|(knot_span, domain)| SpanInterval {
            knot_span,
            domain,
            steps: per_span,
        })
        .collect()
}

pub(crate) fn surface_span_steps(srf: &NurbsSurface, dir: usize) -> Vec<SpanInterval> {
    let (ord, n_cv) = (srf.order(dir), srf.cv_count(dir));
    let knots = &srf.m_nurbsknot[dir];
    if ord < 2 || n_cv < ord || knots.len() < ord + n_cv - 2 {
        return Vec::new();
    }
    let off = ord - 2;
    let mut non_zero = Vec::with_capacity(n_cv - ord + 1);
    for sp in 0..=(n_cv - ord) {
        let (ta, tb) = (knots[off + sp], knots[off + sp + 1]);
        if tb > ta + 1.0e-14 {
            non_zero.push((sp, [ta, tb]));
        }
    }
    if non_zero.is_empty() {
        return Vec::new();
    }
    let per_span = if ord <= 2 {
        1
    } else {
        let other = srf.cv_count(1 - dir).max(1);
        // Five control-point chains along `dir`, spread evenly across the other direction.
        let mut max_turn = 0.0_f64;
        for k in 0..=4 {
            let fixed = ((other - 1) * k) / 4;
            let turn = cv_chain_turning_deg(n_cv, |idx| {
                let (i, j) = if dir == 0 { (idx, fixed) } else { (fixed, idx) };
                euclid_srf_cv(srf, i, j)
            });
            max_turn = max_turn.max(turn);
        }
        let span_cnt = non_zero.len();
        ((max_turn / 4.0).ceil() as usize)
            .max(n_cv * 8)
            .clamp(24, 96)
            .div_ceil(span_cnt)
            .max(2)
    };
    non_zero
        .into_iter()
        .map(|(knot_span, domain)| SpanInterval {
            knot_span,
            domain,
            steps: per_span,
        })
        .collect()
}

pub(crate) fn is_seamless_border(
    srf: &NurbsSurface,
    border: usize,
    [u0, u1, v0, v1]: [f64; 4],
    tol_sq: f32,
) -> bool {
    for k in 0..=8 {
        let f = f64::from(k) / 8.0;
        let ((ua, va), (ub, vb)) = match border {
            0 => ((u0, v0 + (v1 - v0) * f), (u1, v0 + (v1 - v0) * f)),
            1 => ((u1, v0 + (v1 - v0) * f), (u0, v0 + (v1 - v0) * f)),
            2 => ((u0 + (u1 - u0) * f, v0), (u0 + (u1 - u0) * f, v1)),
            _ => ((u0 + (u1 - u0) * f, v1), (u0 + (u1 - u0) * f, v0)),
        };
        let (pa, na_raw) = eval_surface_fast(srf, ua, va);
        let (pb, nb_raw) = eval_surface_fast(srf, ub, vb);
        let touches = dist_sq(pa.map(|x| x as f32), pb.map(|x| x as f32)) <= tol_sq;
        if !touches {
            return false;
        }
        let normal_a = unit_f32(na_raw.map(|x| x as f32));
        let normal_b = unit_f32(nb_raw.map(|x| x as f32));
        let (Some(na), Some(nb)) = (normal_a, normal_b) else {
            return false;
        };
        let is_smooth = dot3(na, nb) > crate::mesh_ext::CREASE_COS;
        if !is_smooth {
            return false;
        }
    }
    true
}

pub(crate) fn border_endpoints(
    srf: &NurbsSurface,
    border: usize,
    [u0, u1, v0, v1]: [f64; 4],
) -> ([f64; 3], [f64; 3]) {
    let ((ua, va), (ub, vb)) = match border {
        0 => ((u0, v0), (u0, v1)),
        1 => ((u1, v0), (u1, v1)),
        2 => ((u0, v0), (u1, v0)),
        _ => ((u0, v1), (u1, v1)),
    };
    (
        eval_surface_fast(srf, ua, va).0,
        eval_surface_fast(srf, ub, vb).0,
    )
}

pub(crate) fn push_cpu_surface_fallback(
    out: &mut DisplayBatch,
    srf: &NurbsSurface,
    object_row: u32,
    packed_surf: u32,
    packed_edge: u32,
    border_w: f32,
    limits: ExtractLimits,
) -> Result<()> {
    let (Some((u0, u1)), Some((v0, v1))) = (srf.domain(0), srf.domain(1)) else {
        return Ok(());
    };
    let (nu, nv) = (32_usize, 32_usize);
    let first_v = out.vertices.len();
    for i in 0..=nu {
        let u = u0 + (u1 - u0) * (i as f64 / nu as f64);
        for j in 0..=nv {
            let v = v0 + (v1 - v0) * (j as f64 / nv as f64);
            let (pt, nr) = eval_surface_fast(srf, u, v);
            grow_bounds_xyz(&mut out.local_bounds, pt);
            let nrm = unit_f32(nr.map(|x| x as f32)).unwrap_or([0.0, 0.0, 1.0]);
            out.vertices.push(GpuVertex {
                position: pt.map(|x| x as f32),
                normal: oct32_encode(nrm),
                color_rgba: packed_surf,
                object_row,
            });
        }
    }
    for i in 0..nu {
        for j in 0..nv {
            let a = (first_v + i * (nv + 1) + j) as u32;
            let b = a + (nv + 1) as u32;
            out.indices
                .extend_from_slice(&[a, b, b + 1, a, b + 1, a + 1]);
        }
    }
    for border in 0..4_u32 {
        if srf.is_closed((border / 2) as usize) {
            continue;
        }
        let rim: Vec<usize> = match border {
            0 => (0..=nv).collect(),
            1 => (0..=nv).map(|j| nu * (nv + 1) + j).collect(),
            2 => (0..=nu).map(|i| i * (nv + 1)).collect(),
            _ => (0..=nu).map(|i| i * (nv + 1) + nv).collect(),
        };
        for pair in rim.windows(2) {
            if out.strokes.len() >= limits.max_segments {
                break;
            }
            let p0 = out.vertices[first_v + pair[0]].position;
            let p1 = out.vertices[first_v + pair[1]].position;
            if dist_sq(p0, p1) > 1.0e-10 {
                out.strokes.push(StrokeSegment {
                    p0,
                    width_px: border_w,
                    p1,
                    object_row,
                    color_rgba: packed_edge,
                    head_kind: STROKE_SURFACE_EDGE,
                    sub_id: border,
                    facing_oct: NO_FACING,
                });
            }
        }
    }
    Ok(())
}

fn cv_chain_turning_deg(count: usize, mut get: impl FnMut(usize) -> Option<[f64; 3]>) -> f64 {
    let (mut total, mut prev_dir, mut prev_pt) = (0.0_f64, None::<[f64; 3]>, get(0));
    for i in 1..count {
        let Some(cur) = get(i) else { continue };
        if let Some(a) = prev_pt {
            let d = [cur[0] - a[0], cur[1] - a[1], cur[2] - a[2]];
            let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if len > 1.0e-12 {
                let u = d.map(|v| v / len);
                if let Some(q) = prev_dir {
                    total += (q[0] * u[0] + q[1] * u[1] + q[2] * u[2])
                        .clamp(-1.0, 1.0)
                        .acos()
                        .to_degrees();
                }
                prev_dir = Some(u);
            }
        }
        prev_pt = Some(cur);
    }
    total
}

fn euclid_curve_cv(c: &NurbsCurve, i: usize) -> Option<[f64; 3]> {
    let (wx, wy, wz, w) = c.get_cv_4d(i)?;
    let iw = if w.abs() > 1.0e-14 { 1.0 / w } else { 1.0 };
    Some([wx * iw, wy * iw, wz * iw])
}

fn euclid_srf_cv(s: &NurbsSurface, i: usize, j: usize) -> Option<[f64; 3]> {
    let (wx, wy, wz, w) = s.get_cv_4d(i, j)?;
    let iw = if w.abs() > 1.0e-14 { 1.0 / w } else { 1.0 };
    Some([wx * iw, wy * iw, wz * iw])
}

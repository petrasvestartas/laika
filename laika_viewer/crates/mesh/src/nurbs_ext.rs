//! GPU shader-ready NURBS extraction (`push_nurbs_surface`, `push_nurbs_curve_gpu`) into
//! compact `NurbsGpuTable` span descriptors (`order <= 8`, zero CPU grid/polyline expansion).

use crate::curves::curve_pen_px;
use crate::extract::{
    DisplayBatch, ExtractLimits, dist_sq, grow_bounds_xyz, resolve_surface_color,
};
use crate::layout::{STROKE_ARROWHEAD, STROKE_SURFACE_EDGE, pack_rgba8};
use crate::nurbs_gpu::{GpuCurveSpan, GpuSurfaceSpan, MAX_GPU_NURBS_ORDER};
use crate::nurbs_spans::{
    SpanStep, border_endpoints, is_seamless_border, push_cpu_surface_fallback, push_norm_knots,
    surface_span_steps,
};
use laika_rs::NurbsSurface;
use laika_viewer_model::{Error, Result};

pub(crate) fn push_nurbs_surface(
    out: &mut DisplayBatch,
    srf: &NurbsSurface,
    object_row: u32,
    layer_rgba: [f32; 4],
    edge_rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    let (Some((u0, u1)), Some((v0, v1))) = (srf.domain(0), srf.domain(1)) else {
        return Ok(());
    };
    if !srf.is_valid() || u1 <= u0 || v1 <= v0 {
        return Ok(());
    }
    let (ou, ov, cu, cv) = (srf.order(0), srf.order(1), srf.cv_count(0), srf.cv_count(1));
    if ou < 2 || ov < 2 || cu < ou || cv < ov {
        return Ok(());
    }
    let (su_steps, sv_steps) = (surface_span_steps(srf, 0), surface_span_steps(srf, 1));
    let total_quads: usize = su_steps
        .iter()
        .map(|a| a.2)
        .sum::<usize>()
        .saturating_mul(sv_steps.iter().map(|b| b.2).sum::<usize>());
    if total_quads.saturating_mul(2) > limits.max_triangles {
        return Err(Error::out_of_bounds("NurbsSurface exceeds max_triangles"));
    }
    let gpu_ok = ou <= MAX_GPU_NURBS_ORDER && ov <= MAX_GPU_NURBS_ORDER;
    let cv_base = out.nurbs.cvs.len() as u32;
    if gpu_ok {
        out.nurbs.cvs.reserve(cu * cv);
    }
    for i in 0..cu {
        for j in 0..cv {
            let (wx, wy, wz, w) = srf.get_cv_4d(i, j).unwrap_or((0.0, 0.0, 0.0, 1.0));
            if !wx.is_finite() || !wy.is_finite() || !wz.is_finite() || !w.is_finite() {
                return Err(Error::non_finite("NurbsSurface control point"));
            }
            let iw = if w.abs() > 1.0e-12 { 1.0 / w } else { 1.0 };
            grow_bounds_xyz(&mut out.local_bounds, [wx * iw, wy * iw, wz * iw]);
            if gpu_ok {
                out.nurbs
                    .cvs
                    .push([wx as f32, wy as f32, wz as f32, w as f32]);
            }
        }
    }
    let surf_rgba = srf
        .facecolors
        .first()
        .map(|c| resolve_surface_color(c, layer_rgba))
        .unwrap_or(layer_rgba);
    let (packed_surf, packed_edge) = (pack_rgba8(surf_rgba), pack_rgba8(edge_rgba));
    let border_w = curve_pen_px(srf.width).min(6.0);
    if gpu_ok {
        let ku_base = push_norm_knots(&mut out.nurbs.knots, &srf.m_nurbsknot[0], u0, u1);
        let kv_base = push_norm_knots(&mut out.nurbs.knots, &srf.m_nurbsknot[1], v0, v1);
        let orders = (ou as u32) | ((ov as u32) << 16);
        let (inv_du, inv_dv) = (1.0 / (u1 - u0), 1.0 / (v1 - v0));
        for &(span_u, [ua, ub], nu) in &su_steps {
            for &(span_v, [va, vb], nv) in &sv_steps {
                let q = (nu * nv) as u32;
                out.nurbs.total_surf_quads = out.nurbs.total_surf_quads.saturating_add(q);
                out.nurbs.surfaces.push(GpuSurfaceSpan {
                    prefix_quads: out.nurbs.total_surf_quads,
                    steps_u: nu as u32,
                    steps_v: nv as u32,
                    cv_offset: cv_base + (span_u * cv + span_v) as u32,
                    cv_stride_u: cv as u32,
                    knot_u_offset: ku_base + span_u as u32,
                    knot_v_offset: kv_base + span_v as u32,
                    orders,
                    u0: ((ua - u0) * inv_du) as f32,
                    u1: ((ub - u0) * inv_du) as f32,
                    v0: ((va - v0) * inv_dv) as f32,
                    v1: ((vb - v0) * inv_dv) as f32,
                    object_row,
                    color_rgba: packed_surf,
                    sub_id: 0,
                    flags: 0,
                });
            }
        }
        push_gpu_surface_borders(
            out,
            srf,
            [u0, u1, v0, v1],
            [ku_base, kv_base],
            (&su_steps, &sv_steps),
            [object_row, packed_edge],
            border_w,
        );
        return Ok(());
    }
    push_cpu_surface_fallback(
        out,
        srf,
        object_row,
        packed_surf,
        packed_edge,
        border_w,
        limits,
    )
}

#[allow(clippy::too_many_arguments)]
fn push_gpu_surface_borders(
    out: &mut DisplayBatch,
    srf: &NurbsSurface,
    [u0, u1, v0, v1]: [f64; 4],
    [ku_base, kv_base]: [u32; 2],
    (su_steps, sv_steps): (&[SpanStep], &[SpanStep]),
    [object_row, packed_edge]: [u32; 2],
    border_w: f32,
) {
    let diag = out.local_bounds.diagonal().max(1.0) as f32;
    let tol_sq = (diag * 1.0e-4) * (diag * 1.0e-4);
    let (cu, cv, ou, ov) = (srf.cv_count(0), srf.cv_count(1), srf.order(0), srf.order(1));
    for border in 0..4_usize {
        if srf.is_closed(border / 2) || is_seamless_border(srf, border, [u0, u1, v0, v1], tol_sq) {
            continue;
        }
        let along_v = border < 2;
        let b_cv_base = out.nurbs.cvs.len() as u32;
        let len = if along_v { cv } else { cu };
        let (mut degenerated, mut first_eu) = (true, None::<[f32; 3]>);
        for k in 0..len {
            let (i, j) = match border {
                0 => (0, k),
                1 => (cu - 1, k),
                2 => (k, 0),
                _ => (k, cv - 1),
            };
            let (wx, wy, wz, w) = srf.get_cv_4d(i, j).unwrap_or((0.0, 0.0, 0.0, 1.0));
            let iw = if w.abs() > 1.0e-12 { 1.0 / w } else { 1.0 };
            let eu = [(wx * iw) as f32, (wy * iw) as f32, (wz * iw) as f32];
            if let Some(p0) = first_eu {
                degenerated &= dist_sq(p0, eu) <= 1.0e-10;
            } else {
                first_eu = Some(eu);
            }
            out.nurbs
                .cvs
                .push([wx as f32, wy as f32, wz as f32, w as f32]);
        }
        if degenerated {
            continue;
        }
        let (c_a, c_b) = border_endpoints(srf, border, [u0, u1, v0, v1]);
        if out.snap_endpoints.len() + 2 <= 256 {
            out.snap_endpoints.extend_from_slice(&[c_a, c_b]);
        }
        let (spans, k_base, d0, inv_d, ord) = if along_v {
            (sv_steps, kv_base, v0, 1.0 / (v1 - v0), ov as u32)
        } else {
            (su_steps, ku_base, u0, 1.0 / (u1 - u0), ou as u32)
        };
        emit_curve_spans(
            out,
            spans,
            [b_cv_base, k_base, ord, object_row, packed_edge],
            [d0, inv_d],
            border_w,
            false,
            Some(border as u32),
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_curve_spans(
    out: &mut DisplayBatch,
    spans: &[SpanStep],
    [cv_base, k_base, ord, object_row, color_rgba]: [u32; 5],
    [d0, inv_d]: [f64; 2],
    width_px: f32,
    end_arrow: bool,
    fixed_sub: Option<u32>,
) {
    let last_idx = spans.len().saturating_sub(1);
    for (idx, &(sp_i, [ta, tb], steps)) in spans.iter().enumerate() {
        let sc = steps.max(1) as u32;
        out.nurbs.total_curve_segs = out.nurbs.total_curve_segs.saturating_add(sc);
        let head_kind = if fixed_sub.is_some() {
            STROKE_SURFACE_EDGE
        } else {
            u32::from(end_arrow && idx == last_idx) * STROKE_ARROWHEAD
        };
        out.nurbs.curves.push(GpuCurveSpan {
            prefix_segs: out.nurbs.total_curve_segs,
            seg_count: sc,
            cv_offset: cv_base + sp_i as u32,
            knot_offset: k_base + sp_i as u32,
            t0: ((ta - d0) * inv_d) as f32,
            t1: ((tb - d0) * inv_d) as f32,
            width_px,
            order: ord,
            object_row,
            color_rgba,
            head_kind,
            sub_id: fixed_sub.unwrap_or(idx as u32),
        });
    }
}

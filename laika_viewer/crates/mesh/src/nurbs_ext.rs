//! GPU shader-ready NURBS extraction (`push_nurbs_surface`, `push_nurbs_curve_gpu`) into
//! compact `NurbsGpuTable` span descriptors (`order <= 8`, zero CPU grid/polyline expansion).

use crate::curves::curve_pen_px;
use crate::extract::{
    DisplayBatch, ExtractLimits, dist_sq, grow_bounds_xyz, resolve_surface_color,
};
use crate::layout::{STROKE_ARROWHEAD, STROKE_SURFACE_EDGE, pack_rgba8};
use crate::nurbs_gpu::{GpuCurveSpan, GpuSurfaceSpan, MAX_GPU_NURBS_ORDER};
use crate::nurbs_spans::{
    SpanInterval, border_endpoints, is_seamless_border, push_cpu_surface_fallback, push_norm_knots,
    surface_span_steps,
};
use laika_rs::NurbsSurface;
use laika_viewer_model::{Error, Result};

#[derive(Clone, Copy, Debug)]
pub(crate) struct SpanGpuMeta {
    pub cv_base: u32,
    pub knot_base: u32,
    pub order: u32,
    pub object_row: u32,
    pub color_rgba: u32,
    pub domain_min: f64,
    pub inv_domain: f64,
    pub width_px: f32,
}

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
    let quads_u: usize = su_steps.iter().map(|span| span.steps).sum();
    let quads_v: usize = sv_steps.iter().map(|span| span.steps).sum();
    let total_quads = quads_u.saturating_mul(quads_v);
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
    let surf_rgba = match srf.facecolors.first() {
        Some(color) => resolve_surface_color(color, layer_rgba),
        None => layer_rgba,
    };
    let (packed_surf, packed_edge) = (pack_rgba8(surf_rgba), pack_rgba8(edge_rgba));
    let border_w = curve_pen_px(srf.width).min(6.0);
    if gpu_ok {
        let ku_base = push_norm_knots(&mut out.nurbs.knots, &srf.m_nurbsknot[0], u0, u1);
        let kv_base = push_norm_knots(&mut out.nurbs.knots, &srf.m_nurbsknot[1], v0, v1);
        let orders = (ou as u32) | ((ov as u32) << 16);
        let (inv_du, inv_dv) = (1.0 / (u1 - u0), 1.0 / (v1 - v0));
        for su in &su_steps {
            let [ua, ub] = su.domain;
            for sv in &sv_steps {
                let [va, vb] = sv.domain;
                let q = (su.steps * sv.steps) as u32;
                out.nurbs.total_surf_quads = out.nurbs.total_surf_quads.saturating_add(q);
                out.nurbs.surfaces.push(GpuSurfaceSpan {
                    prefix_quads: out.nurbs.total_surf_quads,
                    steps_u: su.steps as u32,
                    steps_v: sv.steps as u32,
                    cv_offset: cv_base + (su.knot_span * cv + sv.knot_span) as u32,
                    cv_stride_u: cv as u32,
                    knot_u_offset: ku_base + su.knot_span as u32,
                    knot_v_offset: kv_base + sv.knot_span as u32,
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
            (ku_base, kv_base),
            (&su_steps, &sv_steps),
            (object_row, packed_edge, border_w),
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

fn push_gpu_surface_borders(
    out: &mut DisplayBatch,
    srf: &NurbsSurface,
    [u0, u1, v0, v1]: [f64; 4],
    (ku_base, kv_base): (u32, u32),
    (su_steps, sv_steps): (&[SpanInterval], &[SpanInterval]),
    (object_row, color_rgba, width_px): (u32, u32, f32),
) {
    let diag = out.local_bounds.diagonal().max(1.0) as f32;
    let tol_sq = (diag * 1.0e-4) * (diag * 1.0e-4);
    let (cu, cv, ou, ov) = (srf.cv_count(0), srf.cv_count(1), srf.order(0), srf.order(1));
    for border in 0..4_usize {
        if srf.is_closed(border / 2) || is_seamless_border(srf, border, [u0, u1, v0, v1], tol_sq) {
            continue;
        }
        let along_v = border < 2;
        let cv_base = out.nurbs.cvs.len() as u32;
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
        let (spans, knot_base, domain_min, inv_domain, order) = if along_v {
            (sv_steps, kv_base, v0, 1.0 / (v1 - v0), ov as u32)
        } else {
            (su_steps, ku_base, u0, 1.0 / (u1 - u0), ou as u32)
        };
        let meta = SpanGpuMeta {
            cv_base,
            knot_base,
            order,
            object_row,
            color_rgba,
            domain_min,
            inv_domain,
            width_px,
        };
        emit_curve_spans(out, spans, meta, false, Some(border as u32));
    }
}

pub(crate) fn emit_curve_spans(
    out: &mut DisplayBatch,
    spans: &[SpanInterval],
    meta: SpanGpuMeta,
    end_arrow: bool,
    fixed_sub: Option<u32>,
) {
    let last_idx = spans.len().saturating_sub(1);
    for (idx, span) in spans.iter().enumerate() {
        let [ta, tb] = span.domain;
        let sc = span.steps.max(1) as u32;
        out.nurbs.total_curve_segs = out.nurbs.total_curve_segs.saturating_add(sc);
        let head_kind = if fixed_sub.is_some() {
            STROKE_SURFACE_EDGE
        } else {
            u32::from(end_arrow && idx == last_idx) * STROKE_ARROWHEAD
        };
        out.nurbs.curves.push(GpuCurveSpan {
            prefix_segs: out.nurbs.total_curve_segs,
            seg_count: sc,
            cv_offset: meta.cv_base + span.knot_span as u32,
            knot_offset: meta.knot_base + span.knot_span as u32,
            t0: ((ta - meta.domain_min) * meta.inv_domain) as f32,
            t1: ((tb - meta.domain_min) * meta.inv_domain) as f32,
            width_px: meta.width_px,
            order: meta.order,
            object_row: meta.object_row,
            color_rgba: meta.color_rgba,
            head_kind,
            sub_id: fixed_sub.unwrap_or(idx as u32),
        });
    }
}

//! Knot-span-preserving rational `NurbsSurface` (`point_at`, `normal_at`, `iso_curve`)
//! and `NurbsCurve` (`get_span_vector`, 4D control-polygon turning angle) evaluators.

use crate::extract::{
    DisplayBatch, ExtractLimits, dist_sq, grow_bounds, resolve_surface_color, unit_f32,
};
use crate::layout::{GpuVertex, STROKE_SURFACE_EDGE, StrokeSegment, pack_rgba8};
use crate::octahedral::{NO_FACING, oct32_encode};
use laika_rs::{NurbsCurve, NurbsSurface};
use laika_viewer_model::{Error, Result};

pub(crate) fn push_nurbs_surface(
    out: &mut DisplayBatch,
    srf: &NurbsSurface,
    object_row: u32,
    layer_rgba: [f32; 4],
    edge_rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    if !srf.is_valid() || srf.domain(0).is_none() || srf.domain(1).is_none() {
        return Ok(());
    }
    let (us, vs) = (build_surface_params(srf, 0), build_surface_params(srf, 1));
    if us.len() < 2 || vs.len() < 2 {
        return Ok(());
    }
    let (nu, nv) = (us.len() - 1, vs.len() - 1);
    if out.indices.len() / 3 + 2 * nu * nv > limits.max_triangles {
        return Err(Error::out_of_bounds(
            "NurbsSurface grid exceeds max_triangles",
        ));
    }

    let surf_rgba = srf
        .facecolors
        .first()
        .map(|c| resolve_surface_color(c, layer_rgba))
        .unwrap_or(layer_rgba);
    let packed_surf = pack_rgba8(surf_rgba);
    let first_v = out.vertices.len();

    for &u in &us {
        for &v in &vs {
            let pt = srf.point_at(u, v).unwrap_or_default();
            if !pt[0].is_finite() || !pt[1].is_finite() || !pt[2].is_finite() {
                return Err(Error::non_finite("NurbsSurface evaluated point"));
            }
            grow_bounds(&mut out.local_bounds, &pt);
            let nv_vec = srf.normal_at(u, v);
            let nrm = unit_f32([nv_vec[0] as f32, nv_vec[1] as f32, nv_vec[2] as f32])
                .unwrap_or([0.0, 0.0, 1.0]);
            out.vertices.push(GpuVertex {
                position: [pt[0] as f32, pt[1] as f32, pt[2] as f32],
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

    let (packed_edge, border_w) = (pack_rgba8(edge_rgba), (srf.width as f32).clamp(1.4, 6.0));
    for border in 0..4_usize {
        if srf.is_closed(border / 2) {
            continue;
        }
        let grid_indices: Vec<usize> = match border {
            0 => (0..=nv).collect(),
            1 => (0..=nv).map(|j| nu * (nv + 1) + j).collect(),
            2 => (0..=nu).map(|i| i * (nv + 1)).collect(),
            _ => (0..=nu).map(|i| i * (nv + 1) + nv).collect(),
        };
        if let (Some(&i0), Some(&i1)) = (grid_indices.first(), grid_indices.last())
            && out.snap_endpoints.len() < 256
        {
            for idx in [i0, i1] {
                let p = out.vertices[first_v + idx].position;
                out.snap_endpoints
                    .push([f64::from(p[0]), f64::from(p[1]), f64::from(p[2])]);
            }
        }
        for pair in grid_indices.windows(2) {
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
                    sub_id: border as u32,
                    facing_oct: NO_FACING,
                });
            }
        }
    }
    Ok(())
}

fn build_surface_params(srf: &NurbsSurface, dir: usize) -> Vec<f64> {
    let Some((d0, d1)) = srf.domain(dir) else {
        return Vec::new();
    };
    let spans = srf.get_span_vector(dir);
    let knots = if spans.len() >= 2 {
        spans
    } else {
        vec![d0, d1]
    };
    if srf.degree(dir) <= 1 {
        return knots;
    }
    let mut max_turn = 0.0_f64;
    if let Some((o0, o1)) = srf.domain(1 - dir) {
        for k in 0..=4 {
            let c = o0 + (o1 - o0) * (f64::from(k) / 4.0);
            if let Some(iso) = srf.iso_curve(dir, c) {
                max_turn = max_turn.max(curve_turning_degrees(&iso));
            }
        }
    }
    let span_count = (knots.len() - 1).max(1);
    let target_total = ((max_turn / 4.0).ceil() as usize)
        .max(srf.cv_count(dir) * 8)
        .clamp(24, 96);
    let per_span = target_total.div_ceil(span_count).max(2);

    let mut params = Vec::with_capacity(span_count * per_span + 1);
    for (si, win) in knots.windows(2).enumerate() {
        let count = if si + 1 == span_count {
            per_span
        } else {
            per_span - 1
        };
        for step in 0..=count {
            let t = if si + 1 == span_count && step == count {
                win[1]
            } else {
                win[0] + (win[1] - win[0]) * (step as f64 / per_span as f64)
            };
            params.push(t);
        }
    }
    params
}

pub(crate) fn sample_nurbs_curve(curve: &NurbsCurve, limits: ExtractLimits) -> Vec<[f64; 3]> {
    if !curve.is_valid() || curve.cv_count() < 2 {
        return Vec::new();
    }
    let spans = curve.get_span_vector();
    let (t0, t1) = curve.domain();
    let knots = if spans.len() >= 2 {
        spans
    } else {
        vec![t0, t1]
    };
    let span_count = (knots.len() - 1).max(1);
    let per_span = if curve.degree() <= 1 {
        1
    } else {
        let total = ((curve_turning_degrees(curve) / 3.5).ceil() as usize)
            .max(span_count * 8)
            .clamp(16, limits.max_segments.min(512));
        total.div_ceil(span_count).max(2)
    };

    let mut pts = Vec::with_capacity(span_count * per_span + 1);
    for (si, win) in knots.windows(2).enumerate() {
        let last_span = si + 1 == span_count;
        let end_step = if last_span { per_span } else { per_span - 1 };
        for step in 0..=end_step {
            let t = if last_span && step == per_span {
                win[1]
            } else {
                win[0] + (win[1] - win[0]) * (step as f64 / per_span as f64)
            };
            let p = curve.point_at(t);
            pts.push([p[0], p[1], p[2]]);
        }
    }
    pts
}

pub(crate) fn curve_turning_degrees(c: &NurbsCurve) -> f64 {
    let (mut total, mut prev) = (0.0_f64, None::<[f64; 3]>);
    for i in 1..c.cv_count() {
        let (Some(a), Some(b)) = (euclid_cv(c, i - 1), euclid_cv(c, i)) else {
            continue;
        };
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if len <= 1.0e-12 {
            continue;
        }
        let u = [d[0] / len, d[1] / len, d[2] / len];
        if let Some(q) = prev {
            total += (q[0] * u[0] + q[1] * u[1] + q[2] * u[2])
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees();
        }
        prev = Some(u);
    }
    total
}

fn euclid_cv(c: &NurbsCurve, idx: usize) -> Option<[f64; 3]> {
    if c.is_rational() {
        let (x, y, z, w) = c.get_cv_4d(idx)?;
        let inv = if w.abs() > 1.0e-14 { 1.0 / w } else { 1.0 };
        Some([x * inv, y * inv, z * inv])
    } else {
        let p = c.get_cv(idx)?;
        Some([p[0], p[1], p[2]])
    }
}

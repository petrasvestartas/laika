//! Extraction of 0D/1D & reference `laika_rs` entities (`Point`, `Line`, `Polyline`,
//! knot-span-preserving rational `NurbsCurve`, `PointCloud`, `Plane`, and `OBB`).

use crate::extract::{DisplayBatch, ExtractLimits, dist_sq, grow_bounds, unit_f32};
use crate::layout::{MarkerDot, StrokeSegment, pack_rgba8};
use crate::octahedral::{NO_FACING, NO_NORMAL, oct32_encode, pack_facing_oct16};
use laika_rs::{Arrowhead, Color, Line, NurbsCurve, OBB, Plane, Point, PointCloud, Polyline};
use laika_viewer_model::{Error, Result};

pub(crate) fn push_point(
    out: &mut DisplayBatch,
    pt: &Point,
    object_row: u32,
    layer_rgba: [f32; 4],
    sub_id: u32,
) -> Result<()> {
    if !pt[0].is_finite() || !pt[1].is_finite() || !pt[2].is_finite() {
        return Err(Error::non_finite("Point coordinates"));
    }
    grow_bounds(&mut out.local_bounds, pt);
    out.snap_endpoints.push([pt[0], pt[1], pt[2]]);
    let c = &pt.pointcolor;
    let rgba = if c.a > 0.0 && c.name != "blue" {
        [c.r, c.g, c.b, 1.0]
    } else {
        layer_rgba
    };
    out.markers.push(MarkerDot {
        position: [pt[0] as f32, pt[1] as f32, pt[2] as f32],
        radius_px: (pt.width as f32).clamp(4.0, 16.0),
        color_rgba: pack_rgba8(rgba),
        normal_oct: NO_NORMAL,
        object_row,
        sub_id,
    });
    Ok(())
}

pub(crate) fn push_line(
    out: &mut DisplayBatch,
    line: &Line,
    object_row: u32,
    rgba: [f32; 4],
    sub_id: u32,
) -> Result<()> {
    let a = line.start();
    let b = line.end();
    if !a[0].is_finite() || !a[1].is_finite() || !a[2].is_finite() || !b[0].is_finite() {
        return Err(Error::non_finite("Line endpoints"));
    }
    push_polyline_segments(
        out,
        &[a, b],
        object_row,
        rgba,
        (line.width as f32).clamp(1.4, 10.0),
        NO_FACING,
        line.arrowhead,
        sub_id,
        ExtractLimits::default(),
    )
}

pub(crate) fn push_polyline(
    out: &mut DisplayBatch,
    poly: &Polyline,
    object_row: u32,
    rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    let w = (poly.width as f32).clamp(1.4, 10.0);
    push_polyline_segments(
        out,
        poly.get_points().as_slice(),
        object_row,
        rgba,
        w,
        NO_FACING,
        poly.arrowhead,
        0,
        limits,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn push_polyline_segments(
    out: &mut DisplayBatch,
    pts: &[Point],
    object_row: u32,
    rgba: [f32; 4],
    width_px: f32,
    facing_oct: u32,
    arrowhead: Arrowhead,
    sub_id: u32,
    limits: ExtractLimits,
) -> Result<()> {
    if pts.len() > limits.max_segments {
        return Err(Error::out_of_bounds("polyline exceeds max_segments cap"));
    }
    for p in pts.iter().take(128) {
        if out.snap_endpoints.len() < 256 {
            out.snap_endpoints.push([p[0], p[1], p[2]]);
        }
    }
    let packed = pack_rgba8(rgba);
    let seg_total = pts.len().saturating_sub(1);
    for (i, pair) in pts.windows(2).enumerate() {
        grow_bounds(&mut out.local_bounds, &pair[0]);
        grow_bounds(&mut out.local_bounds, &pair[1]);
        let p0 = [pair[0][0] as f32, pair[0][1] as f32, pair[0][2] as f32];
        let p1 = [pair[1][0] as f32, pair[1][1] as f32, pair[1][2] as f32];
        if dist_sq(p0, p1) <= 1.0e-10 {
            continue;
        }
        let end_head =
            i + 1 == seg_total && (arrowhead == Arrowhead::END || arrowhead == Arrowhead::BOTH);
        out.strokes.push(StrokeSegment {
            p0,
            width_px,
            p1,
            object_row,
            color_rgba: packed,
            head_kind: u32::from(end_head),
            sub_id: sub_id.wrapping_add(i as u32),
            facing_oct,
        });
        if i == 0 && (arrowhead == Arrowhead::START || arrowhead == Arrowhead::BOTH) {
            out.strokes.push(StrokeSegment {
                p0: p1,
                width_px,
                p1: p0,
                object_row,
                color_rgba: packed,
                head_kind: 1,
                sub_id,
                facing_oct,
            });
        }
    }
    Ok(())
}

pub(crate) fn push_nurbs_curve(
    out: &mut DisplayBatch,
    curve: &NurbsCurve,
    object_row: u32,
    rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    let pts: Vec<Point> = sample_nurbs_curve(curve, limits)
        .into_iter()
        .map(|p| Point::new(p[0], p[1], p[2]))
        .collect();
    let w = (curve.width as f32).clamp(1.7, 10.0);
    push_polyline_segments(
        out,
        &pts,
        object_row,
        rgba,
        w,
        NO_FACING,
        curve.arrowhead,
        0,
        limits,
    )
}

pub(crate) fn push_point_cloud(
    out: &mut DisplayBatch,
    cloud: &PointCloud,
    object_row: u32,
    layer_rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    let n = cloud.point_count();
    if n == 0 {
        return Ok(());
    }
    let stride = (n / limits.max_points.max(1)).max(1);
    for i in (0..n).step_by(stride) {
        let p = cloud.get_point(i);
        if !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() {
            return Err(Error::non_finite("PointCloud point"));
        }
        let rgba = if i < cloud.color_count() {
            let c = cloud.get_color(i);
            [c.r, c.g, c.b, 1.0]
        } else {
            layer_rgba
        };
        let nrm = if i < cloud.normal_count() {
            let v = cloud.get_normal(i);
            oct32_encode([v[0] as f32, v[1] as f32, v[2] as f32])
        } else {
            NO_NORMAL
        };
        grow_bounds(&mut out.local_bounds, &p);
        out.markers.push(MarkerDot {
            position: [p[0] as f32, p[1] as f32, p[2] as f32],
            radius_px: 3.5,
            color_rgba: pack_rgba8(rgba),
            normal_oct: nrm,
            object_row,
            sub_id: i as u32,
        });
    }
    Ok(())
}

pub(crate) fn push_plane(
    out: &mut DisplayBatch,
    pln: &Plane,
    object_row: u32,
    edge_rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    let (o, x, y, h) = (pln.origin(), pln.x_axis(), pln.y_axis(), 250.0);
    let corners = [(-h, -h), (h, -h), (h, h), (-h, h), (-h, -h)].map(|(u, v)| {
        Point::new(
            o[0] + x[0] * u + y[0] * v,
            o[1] + x[1] * u + y[1] * v,
            o[2] + x[2] * u + y[2] * v,
        )
    });
    push_polyline(
        out,
        &Polyline::new(corners.to_vec()),
        object_row,
        edge_rgba,
        limits,
    )
}

pub(crate) fn push_obb(
    out: &mut DisplayBatch,
    obb: &OBB,
    object_row: u32,
    edge_rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<()> {
    let c = &obb.center;
    let (ax, ay, az, hs) = (&obb.x_axis, &obb.y_axis, &obb.z_axis, &obb.half_size);
    let corner = |sx: f64, sy: f64, sz: f64| -> Point {
        Point::new(
            c[0] + ax[0] * hs[0] * sx + ay[0] * hs[1] * sy + az[0] * hs[2] * sz,
            c[1] + ax[1] * hs[0] * sx + ay[1] * hs[1] * sy + az[1] * hs[2] * sz,
            c[2] + ax[2] * hs[0] * sx + ay[2] * hs[1] * sy + az[2] * hs[2] * sz,
        )
    };
    let b = [
        corner(-1.0, -1.0, -1.0),
        corner(1.0, -1.0, -1.0),
        corner(1.0, 1.0, -1.0),
        corner(-1.0, 1.0, -1.0),
        corner(-1.0, -1.0, -1.0),
    ];
    let t = [
        corner(-1.0, -1.0, 1.0),
        corner(1.0, -1.0, 1.0),
        corner(1.0, 1.0, 1.0),
        corner(-1.0, 1.0, 1.0),
        corner(-1.0, -1.0, 1.0),
    ];
    push_polyline(
        out,
        &Polyline::new(b.to_vec()),
        object_row,
        edge_rgba,
        limits,
    )?;
    push_polyline(
        out,
        &Polyline::new(t.to_vec()),
        object_row,
        edge_rgba,
        limits,
    )?;
    for k in 0..4 {
        push_line(
            out,
            &Line::from_points(&b[k], &t[k]),
            object_row,
            edge_rgba,
            k as u32,
        )?;
    }
    Ok(())
}

/// Sample a `laika_rs::NurbsCurve` along its exact knot spans (`get_span_vector`), preserving C0 kinks
/// and scaling chord density by the control-polygon turning angle (`~3.5 deg` per chord).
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
        let turn = curve_turning_degrees(curve);
        let total = ((turn / 3.5).ceil() as usize)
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
    let mut total = 0.0_f64;
    let mut prev: Option<[f64; 3]> = None;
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
            let dot = (q[0] * u[0] + q[1] * u[1] + q[2] * u[2]).clamp(-1.0, 1.0);
            total += dot.acos().to_degrees();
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

pub(crate) fn resolve_stroke_color(
    authored: &Color,
    layer_rgba: [f32; 4],
    edge_rgba: [f32; 4],
) -> [f32; 4] {
    if authored.a <= 0.0 {
        edge_rgba
    } else if authored.name == "black" {
        let is_clay = (layer_rgba[0] - 0.84).abs() < 0.12 && (layer_rgba[2] - 0.60).abs() < 0.25;
        if is_clay {
            edge_rgba
        } else {
            [
                layer_rgba[0] * 0.78,
                layer_rgba[1] * 0.78,
                layer_rgba[2] * 0.78,
                1.0,
            ]
        }
    } else {
        [authored.r, authored.g, authored.b, 1.0]
    }
}

pub(crate) fn feature_outline_facing(poly: &Polyline) -> u32 {
    let pts = poly.get_points();
    if pts.len() < 3 {
        return NO_FACING;
    }
    let mut n = [0.0_f64; 3];
    for pair in pts.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    unit_f32([n[0] as f32, n[1] as f32, n[2] as f32]).map_or(NO_FACING, |u| pack_facing_oct16(u, u))
}

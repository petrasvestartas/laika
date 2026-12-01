//! Extraction of 0D/1D & point-cloud `laika_rs` entities (`Point`, `Line`, `Polyline`,
//! `NurbsCurve`, `PointCloud`, stroke colour resolution, and `ElementFeature` Newell facing).

use crate::extract::{DisplayBatch, ExtractLimits, dist_sq, grow_bounds, unit_f32};
use crate::layout::{MarkerDot, StrokeSegment, pack_rgba8};
use crate::nurbs_ext::sample_nurbs_curve;
use crate::octahedral::{NO_FACING, NO_NORMAL, oct32_encode, pack_facing_oct16};
use laika_rs::{AABB, Arrowhead, Color, Line, NurbsCurve, Point, PointCloud, Polyline};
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
    l: &Line,
    r: u32,
    c: [f32; 4],
    id: u32,
) -> Result<()> {
    let (a, b) = (l.start(), l.end());
    if !a[0].is_finite() || !a[1].is_finite() || !a[2].is_finite() || !b[0].is_finite() {
        return Err(Error::non_finite("Line endpoints"));
    }
    let w = (l.width as f32).clamp(1.4, 10.0);
    let lim = ExtractLimits::default();
    push_polyline_segments(out, &[a, b], r, c, w, NO_FACING, l.arrowhead, id, lim)
}

pub(crate) fn push_polyline(
    out: &mut DisplayBatch,
    poly: &Polyline,
    row: u32,
    rgba: [f32; 4],
    lim: ExtractLimits,
) -> Result<()> {
    let (pts, w) = (poly.get_points(), (poly.width as f32).clamp(1.4, 10.0));
    push_polyline_segments(out, &pts, row, rgba, w, NO_FACING, poly.arrowhead, 0, lim)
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
    let (packed, seg_total) = (pack_rgba8(rgba), pts.len().saturating_sub(1));
    for (i, pair) in pts.windows(2).enumerate() {
        grow_bounds(&mut out.local_bounds, &pair[0]);
        grow_bounds(&mut out.local_bounds, &pair[1]);
        let p0 = [pair[0][0] as f32, pair[0][1] as f32, pair[0][2] as f32];
        let p1 = [pair[1][0] as f32, pair[1][1] as f32, pair[1][2] as f32];
        if dist_sq(p0, p1) <= 1.0e-10 {
            continue;
        }
        let end_head = i + 1 == seg_total && matches!(arrowhead, Arrowhead::END | Arrowhead::BOTH);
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
        if i == 0 && matches!(arrowhead, Arrowhead::START | Arrowhead::BOTH) {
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
    row: u32,
    rgba: [f32; 4],
    lim: ExtractLimits,
) -> Result<()> {
    let pts: Vec<Point> = sample_nurbs_curve(curve, lim)
        .into_iter()
        .map(|p| Point::new(p[0], p[1], p[2]))
        .collect();
    let w = (curve.width as f32).clamp(1.7, 10.0);
    push_polyline_segments(out, &pts, row, rgba, w, NO_FACING, curve.arrowhead, 0, lim)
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
    let cap = limits.max_points.max(1);
    let (end, step) = if cloud.has_lod() && n > cap {
        (cap, 1)
    } else {
        (n, (n / cap).max(1))
    };
    let (has_normals, color_cnt, base) = (
        cloud.normal_count() >= n,
        cloud.color_count(),
        out.markers.len(),
    );
    let mut cloud_bounds = AABB::empty();
    for i in (0..end).step_by(step) {
        let p = cloud.get_point(i);
        if !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() {
            return Err(Error::non_finite("PointCloud point"));
        }
        grow_bounds(&mut cloud_bounds, &p);
        grow_bounds(&mut out.local_bounds, &p);
        let rgba = if i < color_cnt {
            let c = cloud.get_color(i);
            [c.r, c.g, c.b, 1.0]
        } else {
            layer_rgba
        };
        let nrm = if has_normals {
            let v = cloud.get_normal(i);
            let enc = oct32_encode([v[0] as f32, v[1] as f32, v[2] as f32]);
            enc ^ u32::from(enc == NO_NORMAL)
        } else {
            0x8000_8001_u32
        };
        out.markers.push(MarkerDot {
            position: [p[0] as f32, p[1] as f32, p[2] as f32],
            radius_px: -20.0,
            color_rgba: pack_rgba8(rgba),
            normal_oct: nrm,
            object_row,
            sub_id: cloud.point_id(i),
        });
    }
    let drawn = (out.markers.len() - base).max(1) as f64;
    let mut e = [cloud_bounds.hx, cloud_bounds.hy, cloud_bounds.hz].map(|h| 2.0 * h.max(0.0));
    e.sort_by(|a, b| b.total_cmp(a));
    let area = e[0] * e[1];
    let spacing_mm = if area > 1.0e-9 {
        (area / drawn).sqrt() as f32
    } else if e[0] > 1.0e-6 {
        (e[0] / drawn) as f32
    } else {
        20.0
    };
    let neg_r = -spacing_mm.max(1.0e-4);
    for m in &mut out.markers[base..] {
        m.radius_px = neg_r;
    }
    Ok(())
}

pub(crate) fn resolve_stroke_color(
    authored: &Color,
    layer_rgba: [f32; 4],
    edge_rgba: [f32; 4],
) -> [f32; 4] {
    if authored.a <= 0.0 {
        edge_rgba
    } else if authored.name == "black" {
        if (layer_rgba[0] - 0.84).abs() < 0.12 && (layer_rgba[2] - 0.60).abs() < 0.25 {
            edge_rgba
        } else {
            let [r, g, b, _] = layer_rgba;
            [r * 0.78, g * 0.78, b * 0.78, 1.0]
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_cloud_encodes_negative_spacing_and_lod_point_ids_while_cad_point_is_positive() {
        let s = 100.0 / 9.0;
        let pts: Vec<Point> = (0..100)
            .map(|k| Point::new(f64::from(k % 10) * s, f64::from(k / 10) * s, 0.0))
            .collect();
        let z = laika_rs::Vector::new(0.0, 0.0, 0.0);
        let mut cloud = PointCloud::new(pts.clone(), vec![z; 100], vec![]);
        let [mut b0, mut b1, mut bp] = core::array::from_fn(|_| DisplayBatch::default());
        push_point_cloud(&mut b0, &cloud, 0, [0.8; 4], ExtractLimits::default()).unwrap();
        assert_eq!(b0.markers.len(), 100);
        assert_eq!(b0.markers[0].normal_oct, 0x8000_8001);
        assert!((b0.markers[0].radius_px + 10.0).abs() < 1.0e-4);

        cloud.build_lod(20.0, 8);
        let lim = ExtractLimits {
            max_points: 25,
            ..ExtractLimits::default()
        };
        push_point_cloud(&mut b1, &cloud, 0, [0.8; 4], lim).unwrap();
        assert_eq!(b1.markers.len(), 25);
        for (k, m) in b1.markers.iter().enumerate() {
            assert_eq!(m.sub_id, cloud.point_id(k));
            let orig = &pts[m.sub_id as usize];
            assert!((m.position[0] - orig[0] as f32).abs() < 1.0e-4 && m.radius_px < 0.0);
        }
        push_point(&mut bp, &Point::new(1.0, 2.0, 3.0), 0, [0.8; 4], 7).unwrap();
        assert!(bp.markers[0].radius_px > 0.0 && bp.markers[0].normal_oct == NO_NORMAL);
    }
}

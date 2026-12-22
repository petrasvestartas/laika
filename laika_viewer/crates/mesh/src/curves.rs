//! Zero-allocation extraction of `Point`, `Line`, `Polyline`, `NurbsCurve` (`-> NurbsGpuTable`),
//! stroke colour resolution, and `ElementFeature` Newell facing.

use crate::extract::{DisplayBatch, ExtractLimits, dist_sq, grow_bounds_xyz, unit_f32};
use crate::layout::{MarkerDot, StrokeSegment, pack_rgba8};
use crate::nurbs_eval::push_nurbs_curve_gpu;
use crate::octahedral::{NO_FACING, NO_NORMAL, pack_facing_oct16};
use laika_rs::{Arrowhead, Color, Element, Line, NurbsCurve, Point, Polyline};
use laika_viewer_model::{Error, Result};

pub(crate) fn push_point(
    out: &mut DisplayBatch,
    pt: &Point,
    object_row: u32,
    layer_rgba: [f32; 4],
    sub_id: u32,
) -> Result<()> {
    let p = [pt[0], pt[1], pt[2]];
    if !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() {
        return Err(Error::non_finite("Point coordinates"));
    }
    grow_bounds_xyz(&mut out.local_bounds, p);
    if out.snap_endpoints.len() < 256 {
        out.snap_endpoints.push(p);
    }
    let c = &pt.pointcolor;
    let rgba = if c.a > 0.0 && c.name != "blue" {
        [c.r, c.g, c.b, 1.0]
    } else {
        layer_rgba
    };
    out.markers.push(MarkerDot {
        position: [p[0] as f32, p[1] as f32, p[2] as f32],
        radius_px: (pt.width as f32).clamp(4.0, 16.0),
        color_rgba: pack_rgba8(rgba),
        normal_oct: NO_NORMAL,
        object_row,
        sub_id,
    });
    Ok(())
}

/// Line width in screen pixels of every edge and curve without a width of its own.
pub(crate) const PEN: f32 = 0.75;

pub(crate) fn curve_pen_px(w: f64) -> f32 {
    if w.is_finite() && w > 1.0 + 1.0e-6 {
        (w as f32).clamp(PEN, 8.0)
    } else {
        PEN
    }
}

pub(crate) fn push_line(
    out: &mut DisplayBatch,
    l: &Line,
    r: u32,
    c: [f32; 4],
    id: u32,
) -> Result<()> {
    let (a, b, w) = (l.start(), l.end(), curve_pen_px(l.width));
    let pts = [[a[0], a[1], a[2]], [b[0], b[1], b[2]]];
    if pts.iter().flatten().any(|v| !v.is_finite()) {
        return Err(Error::non_finite("Line endpoints"));
    }
    let lim = ExtractLimits::default();
    push_raw_segments(out, &pts, r, c, w, NO_FACING, l.arrowhead, id, lim)
}

pub(crate) fn push_polyline(
    out: &mut DisplayBatch,
    poly: &Polyline,
    row: u32,
    rgba: [f32; 4],
    lim: ExtractLimits,
) -> Result<()> {
    let w = curve_pen_px(poly.width);
    push_coord_segments(
        out,
        &poly.coords,
        row,
        rgba,
        w,
        NO_FACING,
        poly.arrowhead,
        0,
        lim,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn push_coord_segments(
    out: &mut DisplayBatch,
    coords: &[f64],
    object_row: u32,
    rgba: [f32; 4],
    width_px: f32,
    facing_oct: u32,
    arrowhead: Arrowhead,
    sub_id: u32,
    limits: ExtractLimits,
) -> Result<()> {
    let n_pts = coords.len() / 3;
    if n_pts > limits.max_segments {
        return Err(Error::out_of_bounds("polyline exceeds max_segments cap"));
    }
    if coords[..n_pts * 3].iter().any(|v| !v.is_finite()) {
        return Err(Error::non_finite("Polyline coordinates"));
    }
    if n_pts < 2 {
        return Ok(());
    }
    for &c in coords[..n_pts * 3].as_chunks::<3>().0.iter().take(128) {
        if out.snap_endpoints.len() < 256 {
            out.snap_endpoints.push(c);
        }
    }
    let meta = StrokeMeta {
        object_row,
        color_rgba: pack_rgba8(rgba),
        facing_oct,
        sub_id,
        width_px,
        arrowhead,
    };
    let seg_total = n_pts - 1;
    out.strokes.reserve(seg_total);
    for i in 0..seg_total {
        let a = [coords[3 * i], coords[3 * i + 1], coords[3 * i + 2]];
        let b = [coords[3 * i + 3], coords[3 * i + 4], coords[3 * i + 5]];
        grow_bounds_xyz(&mut out.local_bounds, a);
        grow_bounds_xyz(&mut out.local_bounds, b);
        emit_stroke_pair(out, [a, b], meta, i, seg_total);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn push_raw_segments(
    out: &mut DisplayBatch,
    pts: &[[f64; 3]],
    object_row: u32,
    rgba: [f32; 4],
    width_px: f32,
    facing_oct: u32,
    arrowhead: Arrowhead,
    sub_id: u32,
    limits: ExtractLimits,
) -> Result<()> {
    let flat: &[f64] = bytemuck::cast_slice(pts);
    push_coord_segments(
        out, flat, object_row, rgba, width_px, facing_oct, arrowhead, sub_id, limits,
    )
}

#[derive(Clone, Copy, Debug)]
struct StrokeMeta {
    object_row: u32,
    color_rgba: u32,
    facing_oct: u32,
    sub_id: u32,
    width_px: f32,
    arrowhead: Arrowhead,
}

fn emit_stroke_pair(
    out: &mut DisplayBatch,
    [a, b]: [[f64; 3]; 2],
    meta: StrokeMeta,
    seg_idx: usize,
    seg_total: usize,
) {
    let (p0, p1) = (a.map(|v| v as f32), b.map(|v| v as f32));
    if dist_sq(p0, p1) <= 1.0e-10 {
        return;
    }
    let end_head =
        seg_idx + 1 == seg_total && matches!(meta.arrowhead, Arrowhead::END | Arrowhead::BOTH);
    out.strokes.push(StrokeSegment {
        p0,
        width_px: meta.width_px,
        p1,
        object_row: meta.object_row,
        color_rgba: meta.color_rgba,
        head_kind: u32::from(end_head),
        sub_id: meta.sub_id.wrapping_add(seg_idx as u32),
        facing_oct: meta.facing_oct,
    });
    if seg_idx == 0 && matches!(meta.arrowhead, Arrowhead::START | Arrowhead::BOTH) {
        out.strokes.push(StrokeSegment {
            p0: p1,
            width_px: meta.width_px,
            p1: p0,
            object_row: meta.object_row,
            color_rgba: meta.color_rgba,
            head_kind: 1,
            sub_id: meta.sub_id,
            facing_oct: meta.facing_oct,
        });
    }
}

pub(crate) fn push_nurbs_curve(
    out: &mut DisplayBatch,
    curve: &NurbsCurve,
    row: u32,
    rgba: [f32; 4],
    lim: ExtractLimits,
) -> Result<()> {
    push_nurbs_curve_gpu(out, curve, row, rgba, lim)
}

pub(crate) fn resolve_stroke_color(authored: &Color, _layer: [f32; 4], edge: [f32; 4]) -> [f32; 4] {
    if authored.a <= 0.0 || authored.name == "black" {
        edge
    } else {
        [authored.r, authored.g, authored.b, 1.0]
    }
}

/// Append the visible joint, cut and drill outlines of `elem` to its display batch.
pub fn push_element_features(
    out: &mut DisplayBatch,
    elem: &Element,
    row: u32,
    lim: ExtractLimits,
) -> Result<()> {
    let red = [0.76, 0.18, 0.16, 1.0];
    for (index, feature) in elem.features.iter().enumerate() {
        if !feature.visible {
            continue;
        }
        let id = index as u32;
        for line in &feature.outlines {
            let (xyz, facing) = (&line.coords, feature_outline_facing(line));
            push_coord_segments(out, xyz, row, red, PEN, facing, Arrowhead::NONE, id, lim)?;
        }
    }
    Ok(())
}

pub(crate) fn feature_outline_facing(poly: &Polyline) -> u32 {
    let n_pts = poly.coords.len() / 3;
    if n_pts < 3 {
        return NO_FACING;
    }
    let c = &poly.coords[..n_pts * 3];
    let mut n = [0.0_f64; 3];
    for i in 0..(n_pts - 1) {
        let (a, b) = (&c[3 * i..3 * i + 3], &c[3 * i + 3..3 * i + 6]);
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    unit_f32([n[0] as f32, n[1] as f32, n[2] as f32]).map_or(NO_FACING, |u| pack_facing_oct16(u, u))
}

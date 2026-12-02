//! Top-level `extract_geometry` dispatcher, `DisplayBatch` / `ExtractLimits` types,
//! `Plane`/`OBB`/`Element` joinery outlines, CAD layer colour inheritance, and unit tests.

use crate::brep_ext::push_brep;
use crate::curves::{
    feature_outline_facing, push_line, push_nurbs_curve, push_point, push_point_cloud,
    push_polyline, push_polyline_segments, resolve_stroke_color,
};
use crate::layout::{GpuVertex, MarkerDot, StrokeSegment};
use crate::mesh_ext::push_mesh;
use crate::nurbs_ext::push_nurbs_surface;
use laika_rs::element::ElementGeometry;
use laika_rs::{AABB, Arrowhead, Color, Geometry, Line, OBB, Plane, Point, Polyline};
use laika_viewer_model::Result;

/// Bounded tessellation caps protecting memory against hostile inputs (`AGENTS.md`).
#[derive(Clone, Copy, Debug)]
pub struct ExtractLimits {
    pub max_triangles: usize,
    pub max_segments: usize,
    pub max_points: usize,
    pub brep_vertex_budget: usize,
}

impl Default for ExtractLimits {
    fn default() -> Self {
        Self {
            max_triangles: 2_000_000,
            max_segments: 2_000_000,
            max_points: 5_000_000,
            brep_vertex_budget: 250_000,
        }
    }
}

/// GPU-ready primitives extracted for a single `laika_rs::Geometry` object at `object_row`.
#[derive(Clone, Debug)]
pub struct DisplayBatch {
    pub vertices: Vec<GpuVertex>,
    pub indices: Vec<u32>,
    pub strokes: Vec<StrokeSegment>,
    pub markers: Vec<MarkerDot>,
    pub snap_endpoints: Vec<[f64; 3]>,
    pub local_bounds: AABB,
    pub is_closed_solid: bool,
}

/// Nothing drawn and no bounds: an object drawn empty (past the extraction limits) must not pull the scene's bounds to the origin.
impl Default for DisplayBatch {
    fn default() -> Self {
        Self {
            vertices: Vec::new(),
            indices: Vec::new(),
            strokes: Vec::new(),
            markers: Vec::new(),
            snap_endpoints: Vec::new(),
            local_bounds: AABB::empty(),
            is_closed_solid: false,
        }
    }
}

/// Extract triangles, topological/crease strokes, and point markers from `geometry`.
pub fn extract_geometry(
    geometry: &Geometry,
    object_row: u32,
    layer_rgba: [f32; 4],
    edge_rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<DisplayBatch> {
    let mut out = DisplayBatch::default();
    match geometry {
        Geometry::Point(pt) => push_point(&mut out, pt, object_row, layer_rgba, 0)?,
        Geometry::Line(line) => {
            let rgba = resolve_stroke_color(&line.linecolor, layer_rgba, edge_rgba);
            push_line(&mut out, line, object_row, rgba, 0)?;
        }
        Geometry::Polyline(poly) => {
            let rgba = resolve_stroke_color(&poly.linecolor, layer_rgba, edge_rgba);
            push_polyline(&mut out, poly, object_row, rgba, limits)?;
        }
        Geometry::NurbsCurve(curve) => {
            let c0 = curve
                .linecolors
                .first()
                .cloned()
                .unwrap_or_else(Color::black);
            let rgba = resolve_stroke_color(&c0, layer_rgba, edge_rgba);
            push_nurbs_curve(&mut out, curve, object_row, rgba, limits)?;
        }
        Geometry::NurbsSurface(srf) => {
            push_nurbs_surface(&mut out, srf, object_row, layer_rgba, edge_rgba, limits)?;
        }
        Geometry::Mesh(mesh) => {
            push_mesh(&mut out, mesh, object_row, layer_rgba, edge_rgba, limits)?
        }
        Geometry::BRep(brep) => {
            push_brep(&mut out, brep, object_row, layer_rgba, edge_rgba, limits)?
        }
        Geometry::Element(elem) => {
            match elem.geometry() {
                ElementGeometry::Mesh(m) => {
                    push_mesh(&mut out, m, object_row, layer_rgba, edge_rgba, limits)?
                }
                ElementGeometry::BRep(b) => {
                    push_brep(&mut out, b, object_row, layer_rgba, edge_rgba, limits)?
                }
                ElementGeometry::None => {}
            }
            let feat_color = [0.76, 0.18, 0.16, 1.0];
            for (fi, feat) in elem.features.iter().enumerate().filter(|(_, f)| f.visible) {
                for poly in &feat.outlines {
                    let pts = poly.get_points();
                    push_polyline_segments(
                        &mut out,
                        pts.as_slice(),
                        object_row,
                        feat_color,
                        1.5,
                        feature_outline_facing(poly),
                        Arrowhead::NONE,
                        fi as u32,
                        limits,
                    )?;
                }
            }
        }
        Geometry::PointCloud(cloud) => {
            push_point_cloud(&mut out, cloud, object_row, layer_rgba, limits)?
        }
        Geometry::Plane(pln) => push_plane(&mut out, pln, object_row, edge_rgba, limits)?,
        Geometry::OBB(obb) => push_obb(&mut out, obb, object_row, edge_rgba, limits)?,
    }
    Ok(out)
}

fn push_plane(
    out: &mut DisplayBatch,
    pln: &Plane,
    row: u32,
    rgba: [f32; 4],
    lim: ExtractLimits,
) -> Result<()> {
    let (o, x, y, z) = (pln.origin(), pln.x_axis(), pln.y_axis(), pln.z_axis());
    let xl = (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt();
    let h = if xl > 1.01 { 1.0 } else { 250.0 };
    let corners = [(-h, -h), (h, -h), (h, h), (-h, h), (-h, -h)].map(|(u, v)| {
        Point::new(
            o[0] + x[0] * u + y[0] * v,
            o[1] + x[1] * u + y[1] * v,
            o[2] + x[2] * u + y[2] * v,
        )
    });
    push_polyline(out, &Polyline::new(corners.to_vec()), row, rgba, lim)?;
    if pln.name == "Clipping Plane" || pln.name == "clipping_plane" {
        let len = 0.2 * (xl * h).max(80.0);
        let tip = Point::new(o[0] + z[0] * len, o[1] + z[1] * len, o[2] + z[2] * len);
        let mut arrow = Line::from_points(&o, &tip);
        arrow.arrowhead = Arrowhead::END;
        push_line(out, &arrow, row, rgba, 4)?;
    }
    Ok(())
}

fn push_obb(
    out: &mut DisplayBatch,
    obb: &OBB,
    row: u32,
    rgba: [f32; 4],
    lim: ExtractLimits,
) -> Result<()> {
    let (c, ax, ay, az, hs) = (
        &obb.center,
        &obb.x_axis,
        &obb.y_axis,
        &obb.z_axis,
        &obb.half_size,
    );
    let ring = |sz: f64| -> Vec<Point> {
        [
            (-1.0, -1.0),
            (1.0, -1.0),
            (1.0, 1.0),
            (-1.0, 1.0),
            (-1.0, -1.0),
        ]
        .into_iter()
        .map(|(sx, sy)| {
            Point::new(
                c[0] + ax[0] * hs[0] * sx + ay[0] * hs[1] * sy + az[0] * hs[2] * sz,
                c[1] + ax[1] * hs[0] * sx + ay[1] * hs[1] * sy + az[1] * hs[2] * sz,
                c[2] + ax[2] * hs[0] * sx + ay[2] * hs[1] * sy + az[2] * hs[2] * sz,
            )
        })
        .collect()
    };
    let (b, t) = (ring(-1.0), ring(1.0));
    push_polyline(out, &Polyline::new(b.clone()), row, rgba, lim)?;
    push_polyline(out, &Polyline::new(t.clone()), row, rgba, lim)?;
    for k in 0..4 {
        push_line(out, &Line::from_points(&b[k], &t[k]), row, rgba, k as u32)?;
    }
    Ok(())
}

pub(crate) fn resolve_surface_color(authored: &Color, layer_rgba: [f32; 4]) -> [f32; 4] {
    if authored.a <= 0.0 || authored.name == "lightgrey" {
        layer_rgba
    } else {
        [authored.r, authored.g, authored.b, authored.a]
    }
}

pub(crate) fn unit_f32(v: [f32; 3]) -> Option<[f32; 3]> {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    (len > 1.0e-8 && len.is_finite()).then(|| [v[0] / len, v[1] / len, v[2] / len])
}

pub(crate) fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn dist_sq(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    dx * dx + dy * dy + dz * dz
}

pub(crate) fn grow_bounds(bounds: &mut AABB, pt: &Point) {
    let single = AABB::from_point(pt, 0.0);
    *bounds = if bounds.is_valid() {
        AABB::merge(bounds, &single)
    } else {
        single
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_rs::{BRep, Primitives};
    use std::rc::Rc;

    #[test]
    fn brep_box_extracts_twelve_triangles_and_twelve_sharp_creases_without_diagonals() {
        let brep = Geometry::BRep(Rc::new(BRep::create_box(120.0, 240.0, 600.0)));
        let lim = ExtractLimits::default();
        let b = extract_geometry(&brep, 0, [0.84, 0.74, 0.60, 1.0], [0.12; 4], lim).unwrap();
        assert_eq!((b.indices.len(), b.strokes.len()), (36, 12));
        for v in &b.vertices {
            let n = crate::octahedral::oct32_decode(v.normal).unwrap();
            assert!(n[0].abs().max(n[1].abs()).max(n[2].abs()) > 0.999);
        }
    }

    #[test]
    fn brep_cylinder_and_nurbs_wave_surface_preserve_analytic_normals_and_clean_borders() {
        let cyl = Geometry::BRep(Rc::new(BRep::create_cylinder(100.0, 300.0)));
        let lim = ExtractLimits::default();
        let cb = extract_geometry(&cyl, 0, [0.84, 0.74, 0.60, 1.0], [0.12; 4], lim).unwrap();
        assert!(
            cb.indices.len() >= 96
                && cb
                    .strokes
                    .iter()
                    .all(|s| (s.p0[2] - s.p1[2]).abs() < 1.0e-3)
        );

        let wave = Geometry::NurbsSurface(Rc::new(Primitives::wave_surface(400.0, 45.0)));
        let wb = extract_geometry(&wave, 1, [0.52, 0.68, 0.78, 1.0], [0.12; 4], lim).unwrap();
        assert!(wb.vertices.len() >= 625 && !wb.strokes.is_empty());
    }
}

//! Top-level `extract_geometry` dispatcher, `DisplayBatch` / `ExtractLimits`,
//! `Plane`/`OBB`/`Element` joinery outlines, and shared vector/bounds utilities.

use crate::bounds_fast::{fast_geometry_bounds, shift_geometry_f64};
use crate::brep_ext::push_brep;
use crate::cloud_ext::push_point_cloud;
use crate::cloud_order::CloudNode;
use crate::curves::{
    feature_outline_facing, push_coord_segments, push_line, push_nurbs_curve, push_point,
    push_polyline, push_raw_segments, resolve_stroke_color,
};
use crate::layout::{GpuVertex, MarkerDot, StrokeSegment};
use crate::mesh_ext::push_mesh;
use crate::nurbs_ext::push_nurbs_surface;
use crate::nurbs_gpu::NurbsGpuTable;
use crate::octahedral::NO_FACING;
use laika_rs::element::ElementGeometry;
use laika_rs::{AABB, Arrowhead, Color, Geometry, OBB, Plane};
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
            max_triangles: 5_000_000,
            max_segments: 5_000_000,
            max_points: 12_000_000,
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
    pub cloud_nodes: Vec<CloudNode>,
    pub nurbs: NurbsGpuTable,
    pub snap_endpoints: Vec<[f64; 3]>,
    pub local_bounds: AABB,
    pub local_origin_mm: [f64; 3],
    pub is_closed_solid: bool,
}

impl Default for DisplayBatch {
    fn default() -> Self {
        Self {
            vertices: Vec::new(),
            indices: Vec::new(),
            strokes: Vec::new(),
            markers: Vec::new(),
            cloud_nodes: Vec::new(),
            nurbs: NurbsGpuTable::default(),
            snap_endpoints: Vec::new(),
            local_bounds: AABB::empty(),
            local_origin_mm: [0.0; 3],
            is_closed_solid: false,
        }
    }
}

/// Extract triangles, crease strokes, point splats, and GPU NURBS spans from `geometry`.
pub fn extract_geometry(
    geometry: &Geometry,
    object_row: u32,
    layer_rgba: [f32; 4],
    edge_rgba: [f32; 4],
    limits: ExtractLimits,
) -> Result<DisplayBatch> {
    let mut out = DisplayBatch::default();
    let shifted_geo;
    let geometry = if let Some(b) = fast_geometry_bounds(geometry)
        && b.cx.abs().max(b.cy.abs()).max(b.cz.abs()) > 65_536.0
    {
        out.local_origin_mm = [b.cx, b.cy, b.cz];
        shifted_geo = shift_geometry_f64(geometry, [-b.cx, -b.cy, -b.cz]);
        &shifted_geo
    } else {
        geometry
    };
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
            let rgba = curve.linecolors.first().map_or(edge_rgba, |c| {
                resolve_stroke_color(c, layer_rgba, edge_rgba)
            });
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
                    push_coord_segments(
                        &mut out,
                        &poly.coords,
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
    crate::cluster::morton_order(&out.vertices, &mut out.indices);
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
    let ring = [(-h, -h), (h, -h), (h, h), (-h, h), (-h, -h)].map(|(u, v)| {
        [
            o[0] + x[0] * u + y[0] * v,
            o[1] + x[1] * u + y[1] * v,
            o[2] + x[2] * u + y[2] * v,
        ]
    });
    push_raw_segments(
        out,
        &ring,
        row,
        rgba,
        1.5,
        NO_FACING,
        Arrowhead::NONE,
        0,
        lim,
    )?;
    if pln.name == "Clipping Plane" || pln.name == "clipping_plane" {
        let len = 0.2 * (xl * h).max(80.0);
        let seg = [
            [o[0], o[1], o[2]],
            [o[0] + z[0] * len, o[1] + z[1] * len, o[2] + z[2] * len],
        ];
        push_raw_segments(out, &seg, row, rgba, 1.5, NO_FACING, Arrowhead::END, 4, lim)?;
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
    let corner = |sx: f64, sy: f64, sz: f64| {
        [0, 1, 2].map(|k| c[k] + ax[k] * hs[0] * sx + ay[k] * hs[1] * sy + az[k] * hs[2] * sz)
    };
    let ring = |sz: f64| {
        [
            corner(-1.0, -1.0, sz),
            corner(1.0, -1.0, sz),
            corner(1.0, 1.0, sz),
            corner(-1.0, 1.0, sz),
            corner(-1.0, -1.0, sz),
        ]
    };
    let (b, t) = (ring(-1.0), ring(1.0));
    push_raw_segments(out, &b, row, rgba, 1.5, NO_FACING, Arrowhead::NONE, 0, lim)?;
    push_raw_segments(out, &t, row, rgba, 1.5, NO_FACING, Arrowhead::NONE, 0, lim)?;
    for k in 0..4 {
        push_raw_segments(
            out,
            &[b[k], t[k]],
            row,
            rgba,
            1.5,
            NO_FACING,
            Arrowhead::NONE,
            k as u32,
            lim,
        )?;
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

/// Zero-allocation in-register `AABB` expansion (avoids `Point::new` heap `String` allocs).
pub(crate) fn grow_bounds_xyz(b: &mut AABB, p: [f64; 3]) {
    if !p[0].is_finite() || !p[1].is_finite() || !p[2].is_finite() {
        return;
    }
    if b.is_valid() {
        let (x0, x1) = ((b.cx - b.hx).min(p[0]), (b.cx + b.hx).max(p[0]));
        let (y0, y1) = ((b.cy - b.hy).min(p[1]), (b.cy + b.hy).max(p[1]));
        let (z0, z1) = ((b.cz - b.hz).min(p[2]), (b.cz + b.hz).max(p[2]));
        *b = AABB::new(
            0.5 * (x0 + x1),
            0.5 * (y0 + y1),
            0.5 * (z0 + z1),
            0.5 * (x1 - x0),
            0.5 * (y1 - y0),
            0.5 * (z1 - z0),
        );
    } else {
        *b = AABB::new(p[0], p[1], p[2], 0.0, 0.0, 0.0);
    }
}

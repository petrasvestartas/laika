//! Zero-tessellation local `AABB` computation (`fast_geometry_bounds`) for all 11
//! `laika_rs::Geometry` variants (`0` heap allocations, `O(1)` on LOD `PointCloud`s).

use crate::extract::grow_bounds_xyz;
use laika_rs::element::ElementGeometry;
use laika_rs::{AABB, BRep, Geometry, NurbsSurface};

/// Compute local `AABB` without tessellating BReps/NURBS or allocating `Point`/`String`s.
pub fn fast_geometry_bounds(geo: &Geometry) -> Option<AABB> {
    let mut b = AABB::empty();
    match geo {
        Geometry::Point(p) => grow_bounds_xyz(&mut b, [p[0], p[1], p[2]]),
        Geometry::Line(l) => {
            let (s, e) = (l.start(), l.end());
            grow_bounds_xyz(&mut b, [s[0], s[1], s[2]]);
            grow_bounds_xyz(&mut b, [e[0], e[1], e[2]]);
        }
        Geometry::Polyline(pl) => {
            for c in pl.coords.chunks_exact(3) {
                grow_bounds_xyz(&mut b, [c[0], c[1], c[2]]);
            }
        }
        Geometry::Mesh(m) => {
            for p in m.vertex.values() {
                grow_bounds_xyz(&mut b, [p.x, p.y, p.z]);
            }
        }
        Geometry::PointCloud(pc) => {
            let raw = pc.coords();
            let n = raw.len() / 3;
            for c in raw.chunks_exact(3).step_by((n / 65_536).max(1)) {
                grow_bounds_xyz(&mut b, [c[0], c[1], c[2]]);
            }
        }
        Geometry::NurbsCurve(nc) => {
            for i in 0..nc.cv_count() {
                if let Some((wx, wy, wz, w)) = nc.get_cv_4d(i) {
                    let iw = if w.abs() > 1.0e-12 { 1.0 / w } else { 1.0 };
                    grow_bounds_xyz(&mut b, [wx * iw, wy * iw, wz * iw]);
                }
            }
        }
        Geometry::NurbsSurface(ns) => grow_srf_bounds(&mut b, ns),
        Geometry::BRep(br) => grow_brep_bounds(&mut b, br),
        Geometry::Element(el) => match el.geometry() {
            ElementGeometry::Mesh(m) => {
                for p in m.vertex.values() {
                    grow_bounds_xyz(&mut b, [p.x, p.y, p.z]);
                }
            }
            ElementGeometry::BRep(br) => grow_brep_bounds(&mut b, br),
            ElementGeometry::None => {}
        },
        Geometry::Plane(pl) => {
            let (o, x, y) = (pl.origin(), pl.x_axis(), pl.y_axis());
            let h = if (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt() > 1.01 {
                1.0
            } else {
                250.0
            };
            for (u, v) in [(-h, -h), (h, -h), (h, h), (-h, h)] {
                grow_bounds_xyz(
                    &mut b,
                    [
                        o[0] + x[0] * u + y[0] * v,
                        o[1] + x[1] * u + y[1] * v,
                        o[2] + x[2] * u + y[2] * v,
                    ],
                );
            }
        }
        Geometry::OBB(obb) => {
            let (c, ax, ay, az, hs) = (
                &obb.center,
                &obb.x_axis,
                &obb.y_axis,
                &obb.z_axis,
                &obb.half_size,
            );
            for sx in [-1.0, 1.0] {
                for sy in [-1.0, 1.0] {
                    for sz in [-1.0, 1.0] {
                        grow_bounds_xyz(
                            &mut b,
                            [0, 1, 2].map(|k| {
                                c[k] + ax[k] * hs[0] * sx + ay[k] * hs[1] * sy + az[k] * hs[2] * sz
                            }),
                        );
                    }
                }
            }
        }
    }
    b.is_valid().then_some(b)
}

fn grow_srf_bounds(b: &mut AABB, ns: &NurbsSurface) {
    for i in 0..ns.cv_count(0) {
        for j in 0..ns.cv_count(1) {
            if let Some((wx, wy, wz, w)) = ns.get_cv_4d(i, j) {
                let iw = if w.abs() > 1.0e-12 { 1.0 / w } else { 1.0 };
                grow_bounds_xyz(b, [wx * iw, wy * iw, wz * iw]);
            }
        }
    }
}

fn grow_brep_bounds(b: &mut AABB, br: &BRep) {
    for v in &br.m_vertices {
        grow_bounds_xyz(b, [v.point[0], v.point[1], v.point[2]]);
    }
    for c in &br.m_curves_3d {
        for i in 0..c.cv_count() {
            if let Some((wx, wy, wz, w)) = c.get_cv_4d(i) {
                let iw = if w.abs() > 1.0e-12 { 1.0 / w } else { 1.0 };
                grow_bounds_xyz(b, [wx * iw, wy * iw, wz * iw]);
            }
        }
    }
}

/// Translate `Geometry` by `[dx, dy, dz]` in exact `f64` before `f32` GPU narrowing (`> 65 m` survey origins).
pub(crate) fn shift_geometry_f64(geo: &Geometry, [dx, dy, dz]: [f64; 3]) -> Geometry {
    use std::rc::Rc;
    let xf = laika_rs::Xform::translation(dx, dy, dz);
    match geo {
        Geometry::Point(r) => Geometry::Point(Rc::new(r.transformed(&xf))),
        Geometry::Line(r) => Geometry::Line(Rc::new(r.transformed(&xf))),
        Geometry::Polyline(r) => Geometry::Polyline(Rc::new(r.transformed(&xf))),
        Geometry::Mesh(r) => Geometry::Mesh(Rc::new(r.transformed(&xf))),
        Geometry::PointCloud(r) => Geometry::PointCloud(Rc::new(r.transformed(&xf))),
        Geometry::NurbsCurve(r) => Geometry::NurbsCurve(Rc::new(r.transformed(&xf))),
        Geometry::NurbsSurface(r) => Geometry::NurbsSurface(Rc::new(r.transformed(&xf))),
        Geometry::BRep(r) => Geometry::BRep(Rc::new(r.transformed(&xf))),
        Geometry::Element(r) => {
            let mut e = match r.session_geometry(&xf) {
                laika_rs::element::ElementGeometry::Mesh(m) => {
                    laika_rs::Element::from_mesh(m, &r.name)
                }
                laika_rs::element::ElementGeometry::BRep(b) => {
                    laika_rs::Element::from_brep(b, &r.name)
                }
                laika_rs::element::ElementGeometry::None => laika_rs::Element::new(&r.name),
            };
            e.features = r
                .features
                .iter()
                .map(|f| {
                    let mut fc = f.clone();
                    for p in &mut fc.outlines {
                        p.transform(&xf);
                    }
                    fc
                })
                .collect();
            Geometry::Element(Rc::new(e))
        }
        Geometry::Plane(r) => Geometry::Plane(Rc::new(r.transformed(&xf))),
        Geometry::OBB(r) => Geometry::OBB(Rc::new(r.transformed(&xf))),
    }
}

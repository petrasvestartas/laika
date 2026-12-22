//! Zero-`String`-allocation control-polygon extraction (`ControlNet`, `control_net`) and
//! live control-point editing (`move_control_point`) for `Controls` (`F10`) mode.

use crate::document::Document;
use crate::ext::xform_pt;
use laika_rs::element::ElementGeometry;
use laika_rs::{Geometry, Line, Point, Polyline, Xform};
use laika_viewer_model::EntityId;
use serde::{Deserialize, Serialize};
use std::rc::Rc;

const MAX_CONTROL_POINTS: usize = 4_096;

/// Address of an individual editable control vertex inside a curve, surface, polyline, or mesh.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlId {
    Vertex(u32),
    CurvePoint { curve: u32, point: u32 },
    SurfaceUv { surface: u32, u: u32, v: u32 },
}

/// World-space control points (`mm`) and control-polygon segment indices for `Controls` (`F10`) mode.
#[derive(Clone, Debug, Default)]
pub struct ControlNet {
    pub points: Vec<(ControlId, [f64; 3])>,
    pub links: Vec<[usize; 2]>,
}

fn euclid_4d((wx, wy, wz, w): (f64, f64, f64, f64)) -> [f64; 3] {
    let iw = if w.abs() > 1.0e-14 { 1.0 / w } else { 1.0 };
    [wx * iw, wy * iw, wz * iw]
}

impl ControlNet {
    fn push(&mut self, id: ControlId, local: [f64; 3], xf: &Xform) -> Option<usize> {
        let xyz = xform_pt(xf, local);
        let is_finite = xyz.into_iter().all(f64::is_finite);
        let index = self.points.len();
        if !is_finite || index >= MAX_CONTROL_POINTS {
            return None;
        }
        self.points.push((id, xyz));
        Some(index)
    }

    fn push_curve(&mut self, curve_geo: &laika_rs::NurbsCurve, curve: u32, xf: &Xform) {
        let mut prev = None;
        for pi in 0..curve_geo.cv_count() {
            let cid = ControlId::CurvePoint {
                curve,
                point: pi as u32,
            };
            let cur = curve_geo
                .get_cv_4d(pi)
                .and_then(|cv| self.push(cid, euclid_4d(cv), xf));
            if let (Some(a), Some(b)) = (prev, cur) {
                self.links.push([a, b]);
            }
            prev = cur;
        }
    }

    fn push_surface(&mut self, srf: &laika_rs::NurbsSurface, surface: u32, xf: &Xform) {
        let (nu, nv) = (srf.cv_count(0), srf.cv_count(1));
        let mut col_prev = vec![None; nv];
        for ui in 0..nu {
            let mut row_prev = None;
            for (vi, above) in col_prev.iter_mut().enumerate() {
                let cid = ControlId::SurfaceUv {
                    surface,
                    u: ui as u32,
                    v: vi as u32,
                };
                let cur = srf
                    .get_cv_4d(ui, vi)
                    .and_then(|cv| self.push(cid, euclid_4d(cv), xf));
                for adj in [*above, row_prev].into_iter().flatten() {
                    if let Some(b) = cur {
                        self.links.push([adj, b]);
                    }
                }
                (*above, row_prev) = (cur, cur);
            }
        }
    }

    fn push_mesh(&mut self, mesh: &laika_rs::Mesh, xf: &Xform) {
        for (&k, v) in &mesh.vertex {
            self.push(ControlId::Vertex(k as u32), [v.x, v.y, v.z], xf);
        }
    }
}

impl Document {
    /// Extract world-space `ControlNet` for `id` in `F10` / `Controls` mode (`0` `String` allocs).
    pub fn control_net(&self, id: EntityId) -> Option<ControlNet> {
        let rec = self.record(id)?;
        let geo = self.session.get_object(&rec.guid)?;
        let xf = self.world_xform(&rec.guid);
        let mut net = ControlNet::default();
        match geo {
            Geometry::Point(pt) => {
                net.push(ControlId::Vertex(0), [pt[0], pt[1], pt[2]], &xf);
            }
            Geometry::Line(ln) => {
                let (s, e) = (ln.start(), ln.end());
                let a = net.push(ControlId::Vertex(0), [s[0], s[1], s[2]], &xf);
                let b = net.push(ControlId::Vertex(1), [e[0], e[1], e[2]], &xf);
                if let (Some(i), Some(j)) = (a, b) {
                    net.links.push([i, j]);
                }
            }
            Geometry::Polyline(poly) => {
                let mut prev = None;
                for (i, &c) in poly
                    .coords
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .take(MAX_CONTROL_POINTS)
                    .enumerate()
                {
                    let cur = net.push(ControlId::Vertex(i as u32), c, &xf);
                    if let (Some(a), Some(b)) = (prev, cur) {
                        net.links.push([a, b]);
                    }
                    prev = cur;
                }
            }
            Geometry::NurbsCurve(c) => net.push_curve(c, 0, &xf),
            Geometry::NurbsSurface(s) => net.push_surface(s, 0, &xf),
            Geometry::Mesh(m) => net.push_mesh(m, &xf),
            Geometry::BRep(b) => {
                for (i, v) in b.m_vertices.iter().enumerate() {
                    let p = &v.point;
                    net.push(ControlId::Vertex(i as u32), [p[0], p[1], p[2]], &xf);
                }
            }
            Geometry::Element(el) => {
                if let ElementGeometry::Mesh(m) = el.geometry() {
                    net.push_mesh(m, &xf);
                }
            }
            Geometry::PointCloud(_) | Geometry::Plane(_) | Geometry::OBB(_) => {}
        }
        (!net.points.is_empty()).then_some(net)
    }

    /// Move one control vertex of `id` to `w_mm` in unlocked layers.
    pub fn move_control_point(&mut self, id: EntityId, ctrl: ControlId, w_mm: [f64; 3]) -> bool {
        let Some(r) = self.record(id).filter(|r| !self.is_entry_locked(r)) else {
            return false;
        };
        let guid = r.guid.clone();
        let inv = self
            .world_xform(&guid)
            .inverse()
            .unwrap_or_else(Xform::identity);
        let lp = xform_pt(&inv, w_mm);
        let Some(g) = self
            .session
            .get_object(&guid)
            .cloned()
            .and_then(|g| edit_cv(g, ctrl, lp))
        else {
            return false;
        };
        if self.session.replace(&guid, g) {
            self.bump_revision();
            true
        } else {
            false
        }
    }

    fn is_entry_locked(&self, rec: &crate::document::EntityRecord) -> bool {
        rec.locked || self.is_layer_locked(rec.layer)
    }
}

fn edit_cv(geo: Geometry, ctrl: ControlId, lp: [f64; 3]) -> Option<Geometry> {
    match (geo, ctrl) {
        (Geometry::Point(pt), ControlId::Vertex(0)) => {
            let mut p = (*pt).clone();
            (p[0], p[1], p[2]) = (lp[0], lp[1], lp[2]);
            Some(Geometry::Point(Rc::new(p)))
        }
        (Geometry::Line(ln), ControlId::Vertex(idx)) if idx <= 1 => {
            let pt = Point::new(lp[0], lp[1], lp[2]);
            let (a, b) = if idx == 0 {
                (pt, ln.end())
            } else {
                (ln.start(), pt)
            };
            let mut n = Line::from_points(&a, &b);
            (n.name, n.width, n.linecolor, n.arrowhead) = (
                ln.name.clone(),
                ln.width,
                ln.linecolor.clone(),
                ln.arrowhead,
            );
            Some(Geometry::Line(Rc::new(n)))
        }
        (Geometry::Polyline(pl), ControlId::Vertex(idx)) => {
            let mut n: Polyline = (*pl).clone();
            let base = (idx as usize).saturating_mul(3);
            let dst = n.coords.get_mut(base..base + 3)?;
            dst.copy_from_slice(&lp);
            Some(Geometry::Polyline(Rc::new(n)))
        }
        (Geometry::NurbsCurve(c), ControlId::CurvePoint { curve: 0, point }) => {
            let mut n = (*c).clone();
            let pt = Point::new(lp[0], lp[1], lp[2]);
            n.set_cv(point as usize, &pt)
                .then(|| Geometry::NurbsCurve(Rc::new(n)))
        }
        (Geometry::NurbsSurface(s), ControlId::SurfaceUv { surface: 0, u, v }) => {
            let mut n = (*s).clone();
            let pt = Point::new(lp[0], lp[1], lp[2]);
            n.set_cv(u as usize, v as usize, &pt)
                .then(|| Geometry::NurbsSurface(Rc::new(n)))
        }
        (Geometry::Mesh(m), ControlId::Vertex(k)) => {
            let mut n = (*m).clone();
            let v = n.vertex.get_mut(&(k as usize))?;
            (v.x, v.y, v.z) = (lp[0], lp[1], lp[2]);
            Some(Geometry::Mesh(Rc::new(n)))
        }
        _ => None,
    }
}

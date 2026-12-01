//! Object, sub-object (`Edge`, `Face`), and `Controls` (`F10`) `SelectionState`, plus
//! control-polygon extraction (`control_net`) and live control-point editing (`move_control_point`).

use crate::document::Document;
use laika_rs::element::ElementGeometry;
use laika_rs::{Geometry, Line, Point, Polyline, Xform};
use laika_viewer_model::EntityId;
use serde::{Deserialize, Serialize};
use std::rc::Rc;

/// Granularity of viewport click picking (`Object`, sharp `Edge`, source `Face`, or `Controls`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SelectionMode {
    #[default]
    Object,
    Edge,
    Face,
    Controls,
}

/// Address of an individual editable control vertex inside a curve, surface, polyline, or mesh.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlId {
    Vertex(u32),
    CurvePoint { curve: u32, point: u32 },
    SurfaceUv { surface: u32, u: u32, v: u32 },
}

/// Sub-object target inside the primary selected `EntityId`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubTarget {
    Edge(u32),
    Face(u32),
    Control(ControlId),
}

/// Ordered selection set (`selected.last()` is the active gizmo/control pivot entity).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectionState {
    pub mode: SelectionMode,
    pub selected: Vec<EntityId>,
    pub hovered: Option<EntityId>,
    pub active_sub_id: Option<u32>,
    #[serde(default)]
    pub sub_target: Option<SubTarget>,
    #[serde(default)]
    pub lasso_armed: bool,
}

impl SelectionState {
    pub fn clear(&mut self) {
        self.selected.clear();
        (self.active_sub_id, self.sub_target) = (None, None);
    }

    pub fn select_single(&mut self, id: EntityId, sub_id: Option<u32>) {
        self.selected.clear();
        self.selected.push(id);
        (self.active_sub_id, self.sub_target) = (sub_id, None);
    }

    pub fn select_sub(&mut self, id: EntityId, target: SubTarget) {
        self.selected.clear();
        self.selected.push(id);
        self.active_sub_id = match target {
            SubTarget::Edge(i) | SubTarget::Face(i) => Some(i),
            SubTarget::Control(_) => None,
        };
        self.sub_target = Some(target);
    }

    pub fn toggle(&mut self, id: EntityId) {
        if let Some(pos) = self.selected.iter().position(|&x| x == id) {
            self.selected.remove(pos);
        } else {
            self.selected.push(id);
        }
        self.sub_target = None;
    }

    pub fn contains(&self, id: EntityId) -> bool {
        self.selected.contains(&id)
    }

    pub fn primary(&self) -> Option<EntityId> {
        self.selected.last().copied()
    }

    /// Step out of active lasso / sub-object / `Controls` mode, or clear object selection.
    pub fn escape(&mut self) -> bool {
        if self.lasso_armed {
            self.lasso_armed = false;
            return true;
        }
        if self.sub_target.take().is_some() || self.mode != SelectionMode::Object {
            (self.active_sub_id, self.mode) = (None, SelectionMode::Object);
            return true;
        }
        let had = !self.selected.is_empty();
        self.clear();
        had
    }
}

/// World-space control points (`mm`) and control-polygon segment indices for `Controls` (`F10`) mode.
#[derive(Clone, Debug, Default)]
pub struct ControlNet {
    pub points: Vec<(ControlId, [f64; 3])>,
    pub links: Vec<[usize; 2]>,
}

impl ControlNet {
    fn push(&mut self, id: ControlId, p: Point, xf: &Xform) -> Option<usize> {
        let wp = p.transformed(xf);
        let xyz = [wp[0], wp[1], wp[2]];
        (xyz.into_iter().all(f64::is_finite) && self.points.len() < 4_096).then(|| {
            let idx = self.points.len();
            self.points.push((id, xyz));
            idx
        })
    }

    fn push_curve(&mut self, curve_geo: &laika_rs::NurbsCurve, curve: u32, xf: &Xform) {
        let mut prev = None;
        for pi in 0..curve_geo.cv_count() {
            let point = pi as u32;
            let cid = ControlId::CurvePoint { curve, point };
            let cur = curve_geo.get_cv(pi).and_then(|pt| self.push(cid, pt, xf));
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
                let (u, v) = (ui as u32, vi as u32);
                let cid = ControlId::SurfaceUv { surface, u, v };
                let cur = srf.get_cv(ui, vi).and_then(|pt| self.push(cid, pt, xf));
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
            self.push(ControlId::Vertex(k as u32), Point::new(v.x, v.y, v.z), xf);
        }
    }
}

impl Document {
    /// Extract world-space `ControlNet` for `id` in `F10` / `Controls` mode.
    pub fn control_net(&self, id: EntityId) -> Option<ControlNet> {
        let rec = self.record(id)?;
        let geo = self.session.get_object(&rec.guid)?;
        let wx = self.session.world_xforms();
        let xf = wx.get(&rec.guid).cloned().unwrap_or_else(Xform::identity);
        let mut net = ControlNet::default();
        match geo {
            Geometry::Point(pt) => _ = net.push(ControlId::Vertex(0), (**pt).clone(), &xf),
            Geometry::Line(ln) => {
                let a = net.push(ControlId::Vertex(0), ln.start(), &xf);
                if let (Some(i), Some(j)) = (a, net.push(ControlId::Vertex(1), ln.end(), &xf)) {
                    net.links.push([i, j]);
                }
            }
            Geometry::Polyline(poly) => {
                let mut prev = None;
                for (i, pt) in poly.get_points().into_iter().enumerate() {
                    let cur = net.push(ControlId::Vertex(i as u32), pt, &xf);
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
                    net.push(ControlId::Vertex(i as u32), v.point.clone(), &xf);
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
        let Some(r) = self.record(id).filter(|r| !self.is_layer_locked(r.layer)) else {
            return false;
        };
        let guid = r.guid.clone();
        let inv = self
            .session
            .world_xforms()
            .get(&guid)
            .and_then(Xform::inverse)
            .unwrap_or_else(Xform::identity);
        let lp = Point::new(w_mm[0], w_mm[1], w_mm[2]).transformed(&inv);
        let Some(g) = self
            .session
            .get_object(&guid)
            .cloned()
            .and_then(|g| edit_cv(g, ctrl, lp))
        else {
            return false;
        };
        self.session.replace(&guid, g) && {
            self.bump_revision();
            true
        }
    }
}

fn edit_cv(geo: Geometry, ctrl: ControlId, lp: Point) -> Option<Geometry> {
    match (geo, ctrl) {
        (Geometry::Point(pt), ControlId::Vertex(0)) => {
            let mut p = (*pt).clone();
            (p[0], p[1], p[2]) = (lp[0], lp[1], lp[2]);
            Some(Geometry::Point(Rc::new(p)))
        }
        (Geometry::Line(ln), ControlId::Vertex(idx)) if idx <= 1 => {
            let (a, b) = if idx == 0 {
                (lp, ln.end())
            } else {
                (ln.start(), lp)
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
            n.set_point(idx as usize, &lp);
            Some(Geometry::Polyline(Rc::new(n)))
        }
        (Geometry::NurbsCurve(c), ControlId::CurvePoint { curve: 0, point }) => {
            let mut n = (*c).clone();
            n.set_cv(point as usize, &lp)
                .then(|| Geometry::NurbsCurve(Rc::new(n)))
        }
        (Geometry::NurbsSurface(s), ControlId::SurfaceUv { surface: 0, u, v }) => {
            let mut n = (*s).clone();
            n.set_cv(u as usize, v as usize, &lp)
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

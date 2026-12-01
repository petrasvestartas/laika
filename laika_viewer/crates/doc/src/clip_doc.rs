//! Multi-plane `ClipMode` geometry builders (`Normal`, `3Point`, `XY`, `YZ`, `ZX`),
//! world half-space equations (`world_clip_equation`), and `Document::sync_clipping_planes`.

use crate::document::Document;
use laika_rs::{Geometry, Plane, Point, Vector, Xform};
use laika_viewer_model::{Error, Result};
use laika_viewer_render::MAX_CLIP_PLANES;

/// Canonical object name marking a `laika_rs::Plane` entity as an active clipping plane.
pub const CLIPPING_PLANE_NAME: &str = "Clipping Plane";

pub fn is_clipping_plane_name(name: &str) -> bool {
    name == CLIPPING_PLANE_NAME || name == "clipping_plane"
}

/// Placement mode for `Clipping Plane` (`Normal`, `3Point`, `XY`, `YZ`, `ZX`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipMode {
    Normal,
    ThreePoint,
    Xy,
    Yz,
    Zx,
}

impl ClipMode {
    pub fn parse(word: &str) -> Option<Self> {
        match word.to_ascii_lowercase().as_str() {
            "normal" => Some(Self::Normal),
            "3point" | "threepoint" | "points" => Some(Self::ThreePoint),
            "xy" => Some(Self::Xy),
            "yz" => Some(Self::Yz),
            "zx" | "xz" => Some(Self::Zx),
            _ => None,
        }
    }

    pub const fn points_needed(self) -> usize {
        match self {
            Self::Normal => 2,
            Self::ThreePoint => 3,
            Self::Xy | Self::Yz | Self::Zx => 1,
        }
    }
}

/// Construct a sized `laika_rs::Plane` and its world `[nx, ny, nz, d]` kept-side equation.
pub fn clip_plane_from_mode(
    mode: ClipMode,
    pts: &[[f64; 3]],
    half_mm: f64,
) -> Result<(Plane, [f64; 4])> {
    if pts.len() != mode.points_needed() {
        return Err(Error::invalid(format!(
            "clipping mode {:?} requires {} point(s)",
            mode,
            mode.points_needed()
        )));
    }
    for p in pts {
        if p.iter().any(|v| !v.is_finite() || v.abs() > 1.0e12) {
            return Err(Error::non_finite("clipping plane point"));
        }
    }
    let o = pts[0];
    let half = half_mm.clamp(80.0, 1.0e8);
    let (x, y, z) = match mode {
        ClipMode::Normal => {
            let n = [pts[1][0] - o[0], pts[1][1] - o[1], pts[1][2] - o[2]];
            if vec_len(n) <= 1.0e-9 {
                return Err(Error::invalid(
                    "normal target must differ from plane origin",
                ));
            }
            let f = Plane::from_point_normal(
                Point::new(o[0], o[1], o[2]),
                Vector::new(n[0], n[1], n[2]),
                Some(true),
            );
            (v_arr(&f.x_axis()), v_arr(&f.y_axis()), v_arr(&f.z_axis()))
        }
        ClipMode::ThreePoint => {
            let a = [pts[1][0] - o[0], pts[1][1] - o[1], pts[1][2] - o[2]];
            let b = [pts[2][0] - o[0], pts[2][1] - o[1], pts[2][2] - o[2]];
            let c = cross(a, b);
            if vec_len(a) <= 1.0e-9 || vec_len(c) <= 1.0e-9 * vec_len(a).max(1.0) {
                return Err(Error::invalid("3Point clipping plane points are collinear"));
            }
            let ux = unit(a);
            let uz = unit(c);
            (ux, cross(uz, ux), uz)
        }
        ClipMode::Xy => ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
        ClipMode::Yz => ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        ClipMode::Zx => ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
    };
    let mut pl = Plane::from_frame(
        Point::new(o[0], o[1], o[2]),
        Vector::new(x[0] * half, x[1] * half, x[2] * half),
        Vector::new(y[0] * half, y[1] * half, y[2] * half),
        Vector::new(z[0], z[1], z[2]),
    );
    pl.name = CLIPPING_PLANE_NAME.to_owned();
    let eq = world_clip_equation(&pl, &Xform::identity())
        .ok_or_else(|| Error::invalid("degenerate clipping plane frame"))?;
    Ok((pl, eq))
}

/// Kept-side world equation `n . p + d >= 0` (`n` opposite to cut-side `x_axis x y_axis`).
pub fn world_clip_equation(pln: &Plane, place: &Xform) -> Option<[f64; 4]> {
    let o = p_arr(&place.transform_point(&pln.origin()));
    let x = v_arr(&place.transform_vector(&pln.x_axis()));
    let y = v_arr(&place.transform_vector(&pln.y_axis()));
    let cut = cross(x, y);
    let len = vec_len(cut);
    if !len.is_finite() || len <= 1.0e-20 || o.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let n = unit(cut).map(|v| -v);
    let d = -(n[0] * o[0] + n[1] * o[1] + n[2] * o[2]);
    Some([n[0], n[1], n[2], d])
}

impl Document {
    /// Recompute `display.clip_planes` from all visible `"Clipping Plane"` entities in world space.
    pub fn sync_clipping_planes(&mut self) {
        let world_xforms = self.session.world_xforms();
        let mut planes = [[0.0; 4]; MAX_CLIP_PLANES];
        let mut count = 0_usize;
        for rec in &self.records {
            if count >= MAX_CLIP_PLANES || !rec.visible || !self.is_layer_visible(rec.layer) {
                continue;
            }
            if let Some(Geometry::Plane(pln)) = self.session.get_object(&rec.guid)
                && (is_clipping_plane_name(&rec.name) || is_clipping_plane_name(&pln.name))
            {
                let xf = world_xforms
                    .get(&rec.guid)
                    .cloned()
                    .unwrap_or_else(Xform::identity);
                if let Some(eq) = world_clip_equation(pln, &xf) {
                    planes[count] = eq;
                    count += 1;
                }
            }
        }
        self.display.clip_planes = planes;
        self.display.clip_count = count;
    }
}

fn p_arr(p: &Point) -> [f64; 3] {
    [p[0], p[1], p[2]]
}
fn v_arr(v: &Vector) -> [f64; 3] {
    [v[0], v[1], v[2]]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn vec_len(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}
fn unit(v: [f64; 3]) -> [f64; 3] {
    let l = vec_len(v);
    if l > 0.0 {
        [v[0] / l, v[1] / l, v[2] / l]
    } else {
        v
    }
}

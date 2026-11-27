//! Construction plane (`CPlane`) orthonormal basis, Gram-Schmidt 3-point constructor,
//! and grazing-guarded ray-plane intersection.

use laika_viewer_model::{Error, Result, ensure_bounded_mm};
use serde::{Deserialize, Serialize};

/// Active CAD construction plane (`mm`, right-handed `x_axis x y_axis = z_axis`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CPlane {
    pub name: String,
    pub origin_mm: [f64; 3],
    pub x_axis: [f64; 3],
    pub y_axis: [f64; 3],
    pub z_axis: [f64; 3],
    pub grid_step_mm: f64,
    pub major_every: u32,
}

/// Grazing-ray cosine floor (`~0.00006 deg`) preventing horizon numerical blow-up.
const GRAZING_DOT_MIN: f64 = 1.0e-6;

impl Default for CPlane {
    fn default() -> Self {
        Self::world_xy()
    }
}

impl CPlane {
    pub fn world_xy() -> Self {
        Self {
            name: "WorldXY".to_owned(),
            origin_mm: [0.0, 0.0, 0.0],
            x_axis: [1.0, 0.0, 0.0],
            y_axis: [0.0, 1.0, 0.0],
            z_axis: [0.0, 0.0, 1.0],
            grid_step_mm: 100.0,
            major_every: 10,
        }
    }

    pub fn world_xz() -> Self {
        Self {
            name: "WorldXZ".to_owned(),
            origin_mm: [0.0, 0.0, 0.0],
            x_axis: [1.0, 0.0, 0.0],
            y_axis: [0.0, 0.0, 1.0],
            z_axis: [0.0, -1.0, 0.0],
            grid_step_mm: 100.0,
            major_every: 10,
        }
    }

    pub fn world_yz() -> Self {
        Self {
            name: "WorldYZ".to_owned(),
            origin_mm: [0.0, 0.0, 0.0],
            x_axis: [0.0, 1.0, 0.0],
            y_axis: [0.0, 0.0, 1.0],
            z_axis: [1.0, 0.0, 0.0],
            grid_step_mm: 100.0,
            major_every: 10,
        }
    }

    /// Construct a right-handed `CPlane` from `origin`, a point on `+X`, and a point in `+Y` half-plane.
    pub fn from_3_points(origin: [f64; 3], x_pt: [f64; 3], y_pt: [f64; 3]) -> Result<Self> {
        ensure_bounded_mm(origin, "origin")?;
        ensure_bounded_mm(x_pt, "x_pt")?;
        ensure_bounded_mm(y_pt, "y_pt")?;
        let ux = sub3(x_pt, origin);
        let vx = sub3(y_pt, origin);
        let x_axis =
            unit3(ux).ok_or_else(|| Error::invalid("CPlane X point coincides with origin"))?;
        let z_axis = unit3(cross3(x_axis, vx))
            .ok_or_else(|| Error::invalid("CPlane 3 points are collinear"))?;
        let y_axis = cross3(z_axis, x_axis);
        Ok(Self {
            name: "Custom".to_owned(),
            origin_mm: origin,
            x_axis,
            y_axis,
            z_axis,
            grid_step_mm: 100.0,
            major_every: 10,
        })
    }

    /// Map local `(u, v, w)` coordinates (`mm`) into world `(X, Y, Z)` (`mm`).
    pub fn local_to_world(&self, uvw: [f64; 3]) -> [f64; 3] {
        [
            self.origin_mm[0]
                + uvw[0] * self.x_axis[0]
                + uvw[1] * self.y_axis[0]
                + uvw[2] * self.z_axis[0],
            self.origin_mm[1]
                + uvw[0] * self.x_axis[1]
                + uvw[1] * self.y_axis[1]
                + uvw[2] * self.z_axis[1],
            self.origin_mm[2]
                + uvw[0] * self.x_axis[2]
                + uvw[1] * self.y_axis[2]
                + uvw[2] * self.z_axis[2],
        ]
    }

    /// Project a world point (`mm`) into local `(u, v, w)` coordinates.
    pub fn world_to_local(&self, world_mm: [f64; 3]) -> [f64; 3] {
        let d = sub3(world_mm, self.origin_mm);
        [
            dot3(d, self.x_axis),
            dot3(d, self.y_axis),
            dot3(d, self.z_axis),
        ]
    }

    /// Intersect a forward ray `origin + t * dir` (`t >= 0`) with this plane.
    pub fn intersect_ray(&self, ray_origin: [f64; 3], ray_dir: [f64; 3]) -> Option<[f64; 3]> {
        let denom = dot3(ray_dir, self.z_axis);
        if !denom.is_finite() || denom.abs() < GRAZING_DOT_MIN {
            return None;
        }
        let t = dot3(sub3(self.origin_mm, ray_origin), self.z_axis) / denom;
        if !t.is_finite() || !(0.0..=1.0e10).contains(&t) {
            return None;
        }
        Some([
            ray_origin[0] + t * ray_dir[0],
            ray_origin[1] + t * ray_dir[1],
            ray_origin[2] + t * ray_dir[2],
        ])
    }
}

fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit3(v: [f64; 3]) -> Option<[f64; 3]> {
    let len = dot3(v, v).sqrt();
    (len > 1.0e-9 && len.is_finite()).then(|| [v[0] / len, v[1] / len, v[2] / len])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gram_schmidt_cplane_round_trips_and_rejects_collinear_points() {
        let cp = CPlane::from_3_points([10.0, 20.0, 30.0], [110.0, 20.0, 30.0], [40.0, 80.0, 30.0])
            .unwrap();
        let w = cp.local_to_world([25.0, -40.0, 12.0]);
        let l = cp.world_to_local(w);
        assert!((l[0] - 25.0).abs() < 1.0e-9);
        assert!((l[1] + 40.0).abs() < 1.0e-9);
        assert!((l[2] - 12.0).abs() < 1.0e-9);
        assert!(CPlane::from_3_points([0.0; 3], [10.0, 0.0, 0.0], [20.0, 0.0, 0.0]).is_err());
    }
}

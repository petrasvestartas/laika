//! 13-handle 3D Gumball manipulator (`Translate`, `Rotate`, `Scale`, `ScaleUniform`,
//! `TranslatePlane`) with closed-form skew-ray parameter solver and pivot conjugation.

use crate::camera::OrbitCamera;
use laika_rs::{Point, Vector, Xform};
use serde::{Deserialize, Serialize};

/// Cardinal axis of a Gumball handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GizmoAxis {
    X = 0,
    Y = 1,
    Z = 2,
}

impl GizmoAxis {
    pub const ALL: [Self; 3] = [Self::X, Self::Y, Self::Z];

    pub const fn index(self) -> usize {
        self as usize
    }
}

/// All 13 interactive handles mapped bijectively to shader/pick IDs `0..=12`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GizmoHandle {
    Translate(GizmoAxis),      // 0..=2
    Rotate(GizmoAxis),         // 3..=5
    Scale(GizmoAxis),          // 6..=8
    ScaleUniform,              // 9
    TranslatePlane(GizmoAxis), // 10..=12 (plane normal to axis: YZ, XZ, XY)
}

impl GizmoHandle {
    pub const fn shader_id(self) -> u32 {
        match self {
            Self::Translate(a) => a.index() as u32,
            Self::Rotate(a) => a.index() as u32 + 3,
            Self::Scale(a) => a.index() as u32 + 6,
            Self::ScaleUniform => 9,
            Self::TranslatePlane(a) => a.index() as u32 + 10,
        }
    }

    pub const fn from_shader_id(id: u32) -> Option<Self> {
        match id {
            0 => Some(Self::Translate(GizmoAxis::X)),
            1 => Some(Self::Translate(GizmoAxis::Y)),
            2 => Some(Self::Translate(GizmoAxis::Z)),
            3 => Some(Self::Rotate(GizmoAxis::X)),
            4 => Some(Self::Rotate(GizmoAxis::Y)),
            5 => Some(Self::Rotate(GizmoAxis::Z)),
            6 => Some(Self::Scale(GizmoAxis::X)),
            7 => Some(Self::Scale(GizmoAxis::Y)),
            8 => Some(Self::Scale(GizmoAxis::Z)),
            9 => Some(Self::ScaleUniform),
            10 => Some(Self::TranslatePlane(GizmoAxis::X)),
            11 => Some(Self::TranslatePlane(GizmoAxis::Y)),
            12 => Some(Self::TranslatePlane(GizmoAxis::Z)),
            _ => None,
        }
    }
}

/// 3D Gumball frame anchored at `origin_mm` with orthonormal local axes `axes[0..3]`.
#[derive(Clone, Debug)]
pub struct Gizmo {
    pub origin_mm: [f64; 3],
    pub axes: [[f64; 3]; 3],
    pub arm_px: f64,
}

impl Default for Gizmo {
    fn default() -> Self {
        Self::world_at([0.0, 0.0, 0.0])
    }
}

impl Gizmo {
    pub fn world_at(origin_mm: [f64; 3]) -> Self {
        Self {
            origin_mm,
            axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            arm_px: 84.0,
        }
    }

    /// World-space arm length (`mm`) maintaining constant `self.arm_px` screen size.
    pub fn arm_length_mm(&self, camera: &OrbitCamera, viewport_height_px: f64) -> f64 {
        let vh = viewport_height_px.max(1.0);
        let mm_per_px = (2.0 * camera.ortho_half_height_mm()) / vh;
        (self.arm_px * mm_per_px).max(1.0e-3)
    }

    /// Conjugate a pivot-origin transform `inner` around `pivot`: `T(p) * inner * T(-p)`.
    pub fn centred_about(inner: &Xform, pivot: &Point) -> Xform {
        let to = Xform::translation(pivot[0], pivot[1], pivot[2]);
        let back = Xform::translation(-pivot[0], -pivot[1], -pivot[2]);
        (&to * inner) * back
    }

    /// Hit-test the 3 translate arrows against a cursor ray in world millimetres (`10%` arm radius).
    pub fn hit_translate_axis(
        &self,
        ray_origin_mm: [f64; 3],
        ray_dir: [f64; 3],
        camera: &OrbitCamera,
        viewport_height_px: f64,
    ) -> Option<GizmoHandle> {
        let arm = self.arm_length_mm(camera, viewport_height_px);
        let tol = arm * 0.14;
        let mut best: Option<(f64, GizmoAxis)> = None;
        for axis in GizmoAxis::ALL {
            let dir = self.axes[axis.index()];
            let Some((s, t)) = line_line_parameters(self.origin_mm, dir, ray_origin_mm, ray_dir)
            else {
                continue;
            };
            if !(0.0..=arm * 1.15).contains(&s) || t < 0.0 {
                continue;
            }
            let pa = [
                self.origin_mm[0] + s * dir[0],
                self.origin_mm[1] + s * dir[1],
                self.origin_mm[2] + s * dir[2],
            ];
            let pb = [
                ray_origin_mm[0] + t * ray_dir[0],
                ray_origin_mm[1] + t * ray_dir[1],
                ray_origin_mm[2] + t * ray_dir[2],
            ];
            let gap = ((pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) + (pa[2] - pb[2]).powi(2))
                .sqrt();
            if gap <= tol && best.is_none_or(|(b, _)| gap < b) {
                best = Some((gap, axis));
            }
        }
        best.map(|(_, axis)| GizmoHandle::Translate(axis))
    }

    /// Solve a constrained single-axis translation delta `Xform` between two cursor rays.
    pub fn axis_drag_translation(
        &self,
        axis: GizmoAxis,
        start_ray: ([f64; 3], [f64; 3]),
        curr_ray: ([f64; 3], [f64; 3]),
    ) -> Option<Xform> {
        let dir = self.axes[axis.index()];
        let (s0, _) = line_line_parameters(self.origin_mm, dir, start_ray.0, start_ray.1)?;
        let (s1, _) = line_line_parameters(self.origin_mm, dir, curr_ray.0, curr_ray.1)?;
        let delta = s1 - s0;
        if !delta.is_finite() {
            return None;
        }
        Some(Xform::translation(
            dir[0] * delta,
            dir[1] * delta,
            dir[2] * delta,
        ))
    }

    /// Solve a constrained rotation `Xform` around `axis` through `self.origin_mm`.
    pub fn axis_drag_rotation(
        &self,
        axis: GizmoAxis,
        angle_rad: f64,
        snap_quarter_pi: bool,
    ) -> Xform {
        let snapped = if snap_quarter_pi {
            let step = core::f64::consts::FRAC_PI_4;
            (angle_rad / step).round() * step
        } else {
            angle_rad
        };
        let dir = self.axes[axis.index()];
        let rot = Xform::rotation(&Vector::new(dir[0], dir[1], dir[2]), snapped, false);
        let pivot = Point::new(self.origin_mm[0], self.origin_mm[1], self.origin_mm[2]);
        Self::centred_about(&rot, &pivot)
    }
}

/// Closest-point parameters `(s, t)` on two 3D lines `P(s) = p0 + s*u` and `Q(t) = q0 + t*v`.
/// Returns `None` when the lines are nearly parallel (`|u x v|^2 <= 1e-8`, grazing guard).
pub fn line_line_parameters(
    p0: [f64; 3],
    u: [f64; 3],
    q0: [f64; 3],
    v: [f64; 3],
) -> Option<(f64, f64)> {
    let w0 = [p0[0] - q0[0], p0[1] - q0[1], p0[2] - q0[2]];
    let a = dot3(u, u);
    let b = dot3(u, v);
    let c = dot3(v, v);
    let denom = a * c - b * b;
    if !denom.is_finite() || denom <= 1.0e-8 {
        return None;
    }
    let d = dot3(u, w0);
    let e = dot3(v, w0);
    let s = (b * e - c * d) / denom;
    let t = (a * e - b * d) / denom;
    (s.is_finite() && t.is_finite()).then_some((s, t))
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_13_handle_ids_round_trip_and_skew_solver_guards_parallel_lines() {
        for id in 0..=12 {
            assert_eq!(GizmoHandle::from_shader_id(id).unwrap().shader_id(), id);
        }
        let (s, t) = line_line_parameters(
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [135.0, 20.0, 500.0],
            [0.0, 0.0, -1.0],
        )
        .unwrap();
        assert!((s - 135.0).abs() < 1.0e-9 && (t - 500.0).abs() < 1.0e-9);
        assert!(
            line_line_parameters([0.0; 3], [1.0, 0.0, 0.0], [0.0, 5.0, 0.0], [1.0, 0.0, 0.0])
                .is_none()
        );
    }
}

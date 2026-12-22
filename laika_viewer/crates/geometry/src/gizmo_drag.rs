//! Closed-form 13-handle Gumball drag solvers (`GizmoDrag`), `15°` Shift-snapped rotation,
//! softened non-singular local scaling, and typed numerical transforms (`typed_value`).

use crate::gizmo::{
    BALL_AT, Gizmo, GizmoAxis, GizmoHandle, add_scaled, line_line_parameters, plane_hit, sub3,
};
use crate::projection::{dot3, normalize3};
use laika_rs::{Point, Xform};

pub const MIN_SCALE: f64 = 0.01;
const SCALE_SOFTENING: f64 = 0.5;
const SNAP_15_DEG_RAD: f64 = core::f64::consts::PI / 12.0;

/// Immutable grab-start state for a Gumball gesture so frame updates never accumulate drift.
#[derive(Clone, Debug, PartialEq)]
pub struct GizmoDrag {
    pub handle: GizmoHandle,
    pub start_gizmo: Gizmo,
    grabbed_mm: [f64; 3],
    start_angle_rad: f64,
    start_reach_mm: f64,
    plane_normal: [f64; 3],
    scale_diag: [f64; 3],
}

impl Gizmo {
    /// Initialize a closed-form drag on `h` (`None` when the ray runs along the axis or parallel to the plane).
    pub fn begin_drag(
        &self,
        h: GizmoHandle,
        (f, d): ([f64; 3], [f64; 3]),
        s: f64,
    ) -> Option<GizmoDrag> {
        let mut st = GizmoDrag {
            handle: h,
            start_gizmo: self.clone(),
            grabbed_mm: self.origin_mm,
            start_angle_rad: 0.0,
            start_reach_mm: 1.0,
            plane_normal: [0.0, 0.0, 1.0],
            scale_diag: [1.0, 0.0, 0.0],
        };
        match h {
            GizmoHandle::Translate(a) | GizmoHandle::Scale(a) => {
                let u = self.axes[a.index()];
                st.grabbed_mm = closest_on_axis(f, d, self.origin_mm, u)?;
                st.start_reach_mm = nonzero(dot3(sub3(st.grabbed_mm, self.origin_mm), u));
                st.plane_normal = u;
            }
            GizmoHandle::TranslatePlane(a) => {
                let n = self.axes[a.index()];
                st.grabbed_mm = plane_hit(f, d, self.origin_mm, n)?.0;
                st.plane_normal = n;
            }
            GizmoHandle::Rotate(a) => {
                let (n, (u, v)) = (self.axes[a.index()], self.axis_others(a));
                let hit = plane_hit(f, d, self.origin_mm, n)?.0;
                st.start_angle_rad = angle_in_basis(hit, self.origin_mm, u, v);
                st.plane_normal = n;
            }
            GizmoHandle::ScaleUniform => {
                let (a, n) = facing_axis(d, &self.axes);
                let (u, v) = self.axis_others(a);
                st.grabbed_mm = plane_hit(f, d, self.origin_mm, n)?.0;
                st.start_reach_mm = (BALL_AT * s.max(1.0e-6)).max(1.0e-6);
                st.plane_normal = n;
                st.scale_diag = normalize3([u[0] + v[0], u[1] + v[1], u[2] + v[2]]);
            }
        }
        Some(st)
    }

    /// Exact transform for a typed number (`mm` move, `deg` rotation, or `factor` scale).
    pub fn typed_transform(&self, handle: GizmoHandle, val: f64) -> Xform {
        let k = if val > 0.0 && val.is_finite() {
            val
        } else {
            MIN_SCALE
        };
        match handle {
            GizmoHandle::Translate(a) => {
                let u = self.axes[a.index()];
                Xform::translation(u[0] * val, u[1] * val, u[2] * val)
            }
            GizmoHandle::TranslatePlane(a) => {
                let ((u, v), s) = (self.axis_others(a), val / core::f64::consts::SQRT_2);
                Xform::translation((u[0] + v[0]) * s, (u[1] + v[1]) * s, (u[2] + v[2]) * s)
            }
            GizmoHandle::Rotate(a) => self.in_frame(&local_rotation(a, val.to_radians())),
            GizmoHandle::Scale(a) => self.in_frame(&local_scale(a, k)),
            GizmoHandle::ScaleUniform => {
                let o = self.origin_mm;
                Self::centred_about(&Xform::scale_xyz(k, k, k), &Point::new(o[0], o[1], o[2]))
            }
        }
    }
}

impl GizmoDrag {
    /// Total world-space `Xform` from grab start to current `ray` (`snap` snaps Rotate to `15°`).
    pub fn update_delta(&self, (f, d): ([f64; 3], [f64; 3]), snap: bool) -> Option<Xform> {
        let g = &self.start_gizmo;
        match self.handle {
            GizmoHandle::Translate(a) => {
                let m = sub3(
                    closest_on_axis(f, d, g.origin_mm, g.axes[a.index()])?,
                    self.grabbed_mm,
                );
                Some(Xform::translation(m[0], m[1], m[2]))
            }
            GizmoHandle::TranslatePlane(_) => {
                let m = sub3(
                    plane_hit(f, d, g.origin_mm, self.plane_normal)?.0,
                    self.grabbed_mm,
                );
                Some(Xform::translation(m[0], m[1], m[2]))
            }
            GizmoHandle::Rotate(a) => {
                let (u, v) = g.axis_others(a);
                let now = plane_hit(f, d, g.origin_mm, g.axes[a.index()])?.0;
                let raw = angle_in_basis(now, g.origin_mm, u, v) - self.start_angle_rad;
                let w = raw.sin().atan2(raw.cos());
                let rad = if snap {
                    (w / SNAP_15_DEG_RAD).round() * SNAP_15_DEG_RAD
                } else {
                    w
                };
                Some(g.in_frame(&local_rotation(a, rad)))
            }
            GizmoHandle::Scale(a) => {
                let u = g.axes[a.index()];
                let now = closest_on_axis(f, d, g.origin_mm, u)?;
                let k = softened(dot3(sub3(now, g.origin_mm), u) / self.start_reach_mm);
                Some(g.in_frame(&local_scale(a, k)))
            }
            GizmoHandle::ScaleUniform => {
                let now = plane_hit(f, d, g.origin_mm, self.plane_normal)?.0;
                let k = softened(
                    1.0 + dot3(sub3(now, self.grabbed_mm), self.scale_diag) / self.start_reach_mm,
                );
                let o = g.origin_mm;
                Some(Gizmo::centred_about(
                    &Xform::scale_xyz(k, k, k),
                    &Point::new(o[0], o[1], o[2]),
                ))
            }
        }
    }
}

pub fn typed_value(handle: GizmoHandle, text: &str) -> Result<Option<f64>, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let value = match t.parse::<f64>() {
        Ok(number) if number.is_finite() => number,
        _ => return Err(format!("`{t}` is not a number")),
    };
    let is_scale = matches!(handle, GizmoHandle::Scale(_) | GizmoHandle::ScaleUniform);
    if is_scale && value <= 0.0 {
        return Err("scale wants a factor above zero".into());
    }
    let unchanged = if is_scale { 1.0 } else { 0.0 };
    if value == unchanged {
        return Ok(None);
    }
    Ok(Some(value))
}

fn closest_on_axis(f: [f64; 3], d: [f64; 3], o: [f64; 3], u: [f64; 3]) -> Option<[f64; 3]> {
    // A ray almost parallel to the axis has no stable closest point.
    let alignment = dot3(d, u).abs();
    if alignment <= 0.97 {
        let (s, _) = line_line_parameters(o, u, f, d)?;
        return Some(add_scaled(o, u, s));
    }
    None
}

fn angle_in_basis(p: [f64; 3], origin: [f64; 3], u: [f64; 3], v: [f64; 3]) -> f64 {
    let d = sub3(p, origin);
    dot3(d, v).atan2(dot3(d, u))
}

fn local_rotation(axis: GizmoAxis, rad: f64) -> Xform {
    [Xform::rotation_x, Xform::rotation_y, Xform::rotation_z][axis as usize](rad, false)
}

fn local_scale(axis: GizmoAxis, k: f64) -> Xform {
    let mut s = [1.0; 3];
    s[axis.index()] = k;
    Xform::scale_xyz(s[0], s[1], s[2])
}

fn softened(r: f64) -> f64 {
    if !r.is_finite() || r <= 0.0 {
        MIN_SCALE
    } else {
        r.powf(SCALE_SOFTENING).max(MIN_SCALE)
    }
}

fn nonzero(v: f64) -> f64 {
    if v.abs() < 1.0e-9 {
        1.0e-9_f64.copysign(if v < 0.0 { -1.0 } else { 1.0 })
    } else {
        v
    }
}

fn facing_axis(d: [f64; 3], ax: &[[f64; 3]; 3]) -> (GizmoAxis, [f64; 3]) {
    let alignment = |axis: &GizmoAxis| dot3(d, ax[axis.index()]).abs();
    let best = GizmoAxis::ALL
        .into_iter()
        .max_by(|a, b| alignment(a).total_cmp(&alignment(b)))
        .unwrap_or(GizmoAxis::Z);
    (best, ax[best.index()])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gizmo::{ARM, GizmoAlign, basis_from_xform};

    #[test]
    fn all_13_handles_hit_test_and_solve_drags_snap_and_typed_transforms() {
        let (g, dn) = (Gizmo::world_at([0.0; 3]), [0.0, 0.0, -1.0]);
        for id in 0..=12 {
            let h = GizmoHandle::from_shader_id(id).unwrap();
            assert_eq!(h.shader_id(), id);
            let dir = match id {
                2 | 4 | 8 | 11 => [0.0, 1.0, 0.0],
                3 | 10 => [1.0, 0.0, 0.0],
                _ => dn,
            };
            let ray = (add_scaled(g.handle_point_mm(h, 1.0), dir, -500.0), dir);
            assert_eq!(g.hit_with_scale(ray, 1.0, 8.0), Some(h));
            let xf = g
                .begin_drag(h, ray, 1.0)
                .unwrap()
                .update_delta(ray, false)
                .unwrap();
            assert!((xf.m[0] - 1.0).abs() < 1e-9 && xf.m[12].abs() < 1e-9);
        }
        let rz = GizmoHandle::Rotate(GizmoAxis::Z);
        let r = g.begin_drag(rz, ([ARM, 0.0, 500.0], dn), 1.0).unwrap();
        let a22 = 22.0_f64.to_radians();
        let sn = r
            .update_delta(([ARM * a22.cos(), ARM * a22.sin(), 500.0], dn), true)
            .unwrap();
        assert!((sn.m[1] - 15.0_f64.to_radians().sin()).abs() < 1e-9);
        let sx = GizmoHandle::Scale(GizmoAxis::X);
        let sc = g.begin_drag(sx, ([BALL_AT, 0.0, 500.0], dn), 1.0).unwrap();
        let cl = sc
            .update_delta(([-BALL_AT * 2.0, 0.0, 500.0], dn), false)
            .unwrap();
        assert!((cl.m[0] - MIN_SCALE).abs() < 1e-12);
        let b = basis_from_xform(&Xform::rotation_z(45.0, true));
        let obj = Gizmo::with_axes([10.0, 20.0, 0.0], b, GizmoAlign::Object);
        let tx = GizmoHandle::Translate(GizmoAxis::X);
        let st = obj.typed_transform(tx, 10.0 * core::f64::consts::SQRT_2);
        assert!((st.m[12] - 10.0).abs() < 1e-9 && (st.m[13] - 10.0).abs() < 1e-9);
        assert!(typed_value(GizmoHandle::ScaleUniform, "0").is_err());
    }
}

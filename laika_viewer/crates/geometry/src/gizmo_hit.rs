//! Ray-handle intersection math (`hit_handle`, `hit_with_scale`, `line_line_parameters`,
//! `plane_hit`) for the 13-handle 3D Gumball (`Gizmo`).

use crate::camera::OrbitCamera;
use crate::gizmo::{
    ARM, BALL_AT, GRAB_PX, Gizmo, GizmoAxis, GizmoHandle, HUB, PLANE_MAX, PLANE_MIN, RayMm,
    TOUCH_GRAB_PX, add_scaled, sub3,
};
use crate::projection::dot3;

/// Maximum `|dot(ray_dir, axis)|` before an axis shaft/scale handle is treated as end-on grazing.
const AXIS_END_ON_COS_MAX: f64 = 0.97;

/// Minimum `|dot(ray_dir, plane_normal)|` required to pick a planar translation tab.
const PLANE_TAB_COS_MIN: f64 = 0.12;

impl Gizmo {
    /// Hit-test all 13 handles using the desktop pointer aperture (`GRAB_PX`).
    pub fn hit_handle(
        &self,
        ray: RayMm,
        cam: &OrbitCamera,
        viewport_h_px: f64,
    ) -> Option<GizmoHandle> {
        self.hit_with_scale(ray, self.mm_per_px(cam, viewport_h_px), GRAB_PX)
    }

    /// Hit-test all 13 handles using the wider touch aperture (`TOUCH_GRAB_PX`).
    pub fn hit_handle_touch(
        &self,
        ray: RayMm,
        cam: &OrbitCamera,
        viewport_h_px: f64,
    ) -> Option<GizmoHandle> {
        self.hit_with_scale(ray, self.mm_per_px(cam, viewport_h_px), TOUCH_GRAB_PX)
    }

    /// Hit-test in priority order: uniform hub -> scale balls -> translate shafts -> plane tabs -> rotate arcs.
    pub fn hit_with_scale(
        &self,
        (ray_origin, ray_dir): RayMm,
        mm_per_px: f64,
        grab_radius_px: f64,
    ) -> Option<GizmoHandle> {
        let origin = self.origin_mm;
        let grab_mm = grab_radius_px.max(GRAB_PX) * mm_per_px;
        let hub_radius_mm = HUB.max(grab_radius_px * 0.65) * mm_per_px;

        if ray_within_sphere(ray_origin, ray_dir, origin, hub_radius_mm) {
            return Some(GizmoHandle::ScaleUniform);
        }

        for axis in GizmoAxis::ALL {
            let axis_dir = self.axes[axis.index()];
            let ball_center = add_scaled(origin, axis_dir, BALL_AT * mm_per_px);
            if dot3(ray_dir, axis_dir).abs() <= AXIS_END_ON_COS_MAX
                && ray_within_sphere(ray_origin, ray_dir, ball_center, grab_mm)
            {
                return Some(GizmoHandle::Scale(axis));
            }
        }

        let shaft_range = (HUB * mm_per_px)..=(ARM * mm_per_px);
        for axis in GizmoAxis::ALL {
            let axis_dir = self.axes[axis.index()];
            if dot3(ray_dir, axis_dir).abs() <= AXIS_END_ON_COS_MAX
                && let Some((axis_t, ray_t)) =
                    line_line_parameters(origin, axis_dir, ray_origin, ray_dir)
                && ray_t > 0.0
                && shaft_range.contains(&axis_t)
                && ray_within_sphere(
                    ray_origin,
                    ray_dir,
                    add_scaled(origin, axis_dir, axis_t),
                    grab_mm,
                )
            {
                return Some(GizmoHandle::Translate(axis));
            }
        }

        let tab_pad_px = (grab_radius_px - GRAB_PX).max(0.0) * 0.45;
        let tab_range =
            ((PLANE_MIN - tab_pad_px) * mm_per_px)..=((PLANE_MAX + tab_pad_px) * mm_per_px);
        for axis in GizmoAxis::ALL {
            let normal = self.axes[axis.index()];
            if dot3(ray_dir, normal).abs() >= PLANE_TAB_COS_MIN
                && let Some((hit_mm, _)) = plane_hit(ray_origin, ray_dir, origin, normal)
            {
                let rel = sub3(hit_mm, origin);
                let (tangent_u, tangent_v) = self.axis_others(axis);
                if tab_range.contains(&dot3(rel, tangent_u))
                    && tab_range.contains(&dot3(rel, tangent_v))
                {
                    return Some(GizmoHandle::TranslatePlane(axis));
                }
            }
        }

        let arc_radius_mm = ARM * mm_per_px;
        for axis in GizmoAxis::ALL {
            let normal = self.axes[axis.index()];
            if let Some((hit_mm, _)) = plane_hit(ray_origin, ray_dir, origin, normal) {
                let rel = sub3(hit_mm, origin);
                let (tangent_u, tangent_v) = self.axis_others(axis);
                if dot3(rel, tangent_u) < 0.0
                    && dot3(rel, tangent_v) < 0.0
                    && (dot3(rel, rel).sqrt() - arc_radius_mm).abs() <= grab_mm
                {
                    return Some(GizmoHandle::Rotate(axis));
                }
            }
        }

        None
    }
}

fn ray_within_sphere(
    ray_origin: [f64; 3],
    ray_dir: [f64; 3],
    center: [f64; 3],
    radius: f64,
) -> bool {
    let rel = sub3(center, ray_origin);
    let ray_t = dot3(rel, ray_dir);
    let perp = add_scaled(rel, ray_dir, -ray_t);
    ray_t >= 0.0 && dot3(perp, perp) <= radius * radius
}

/// Closest parameters `(s, t)` on skew lines `line_a + s * dir_a` and `line_b + t * dir_b`.
pub fn line_line_parameters(
    line_a: [f64; 3],
    dir_a: [f64; 3],
    line_b: [f64; 3],
    dir_b: [f64; 3],
) -> Option<(f64, f64)> {
    let offset = sub3(line_a, line_b);
    let aa = dot3(dir_a, dir_a);
    let ab = dot3(dir_a, dir_b);
    let bb = dot3(dir_b, dir_b);
    let denom = aa * bb - ab * ab;
    let ao = dot3(dir_a, offset);
    let bo = dot3(dir_b, offset);
    if !denom.is_finite() || denom <= 1.0e-8 {
        return None;
    }
    let param_a = (ab * bo - bb * ao) / denom;
    let param_b = (aa * bo - ab * ao) / denom;
    (param_a.is_finite() && param_b.is_finite()).then_some((param_a, param_b))
}

/// Intersect forward ray `ray_origin + t * ray_dir` (`t > 0`) with plane `(plane_origin, plane_normal)`.
pub fn plane_hit(
    ray_origin: [f64; 3],
    ray_dir: [f64; 3],
    plane_origin: [f64; 3],
    plane_normal: [f64; 3],
) -> Option<([f64; 3], f64)> {
    let denom = dot3(ray_dir, plane_normal);
    if !denom.is_finite() || denom.abs() <= 1.0e-9 {
        return None;
    }
    let ray_t = dot3(sub3(plane_origin, ray_origin), plane_normal) / denom;
    (ray_t > 0.0 && ray_t.is_finite()).then(|| (add_scaled(ray_origin, ray_dir, ray_t), ray_t))
}

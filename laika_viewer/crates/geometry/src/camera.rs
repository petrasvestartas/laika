//! Z-up CAD `OrbitCamera` stored internally in SI metres (`AGENTS.md`), with Infinite
//! Reverse-Z projection (Reed 2015), matched Perspective/Orthographic scale, and
//! cursor-pinned wheel zoom.

use laika_rs::AABB;
use laika_viewer_model::{Error, MM_PER_METRE, Metres, Result, ensure_finite, ensure_finite3};
use serde::{Deserialize, Serialize};

/// Canonical architectural & mechanical view presets (`Z` is world up).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StandardView {
    Isometric,
    Top,
    Front,
    Right,
    Back,
    Left,
}

/// Turntable orbit camera storing `target_m` and `distance_m` in SI metres.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OrbitCamera {
    pub target_m: [f64; 3],
    pub distance_m: f64,
    pub yaw_rad: f64,
    pub pitch_rad: f64,
    pub fov_y_rad: f64,
    pub orthographic: bool,
}

/// Pitch clamp (`89.4 deg`) keeping world `+Z` uncollinear with the view ray.
const MAX_PITCH_RAD: f64 = 1.560_324_3;
/// Relative near-plane ratio (`z_near = 1e-4 * distance`), keeping `[0.3 mm, 10 km]` crisp in Reverse-Z.
const NEAR_FRACTION: f64 = 1.0e-4;

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            target_m: [0.0, 0.0, 0.45],
            distance_m: 3.2,
            yaw_rad: -core::f64::consts::FRAC_PI_4, // -45 deg
            pitch_rad: 0.558_505_360_638_185_5,     // 32 deg elevation
            fov_y_rad: 0.872_664_625_997_164_8,     // 50 deg vertical FOV
            orthographic: false,
        }
    }
}

impl OrbitCamera {
    /// Camera eye position in SI metres.
    pub fn eye_m(&self) -> [f64; 3] {
        let (sy, cy) = self.yaw_rad.sin_cos();
        let (sp, cp) = self.pitch_rad.sin_cos();
        [
            self.target_m[0] + self.distance_m * cp * cy,
            self.target_m[1] + self.distance_m * cp * sy,
            self.target_m[2] + self.distance_m * sp,
        ]
    }

    /// Camera eye position at the CAD boundary in millimetres.
    pub fn eye_mm(&self) -> [f64; 3] {
        self.eye_m().map(|v| Metres(v).to_mm().0)
    }

    /// Target position at the CAD boundary in millimetres.
    pub fn target_mm(&self) -> [f64; 3] {
        self.target_m.map(|v| Metres(v).to_mm().0)
    }

    /// Orthonormal `(right, up, forward)` basis in Z-up world coordinates (`forward` points eye -> target).
    pub fn basis(&self) -> ([f64; 3], [f64; 3], [f64; 3]) {
        let eye = self.eye_m();
        let fwd = normalize3([
            self.target_m[0] - eye[0],
            self.target_m[1] - eye[1],
            self.target_m[2] - eye[2],
        ]);
        let world_up = [0.0, 0.0, 1.0];
        let right = normalize3(cross3(fwd, world_up));
        let up = normalize3(cross3(right, fwd));
        (right, up, fwd)
    }

    /// Orthographic half-height (`mm`) matched to perspective scale at the target plane:
    /// `h = d * tan(fov_y / 2)`.
    pub fn ortho_half_height_mm(&self) -> f64 {
        (self.distance_m * MM_PER_METRE) * (0.5 * self.fov_y_rad).tan()
    }

    /// Turntable orbit in radians (`Z` up yaw, local-right pitch clamped away from poles).
    pub fn orbit(&mut self, delta_yaw_rad: f64, delta_pitch_rad: f64) -> Result<()> {
        ensure_finite(delta_yaw_rad, "delta_yaw_rad")?;
        ensure_finite(delta_pitch_rad, "delta_pitch_rad")?;
        self.yaw_rad += delta_yaw_rad;
        self.pitch_rad = (self.pitch_rad + delta_pitch_rad).clamp(-MAX_PITCH_RAD, MAX_PITCH_RAD);
        Ok(())
    }

    /// Screen-space pan converting pixel deltas to exact SI-metre target shifts at `distance_m`.
    pub fn pan_pixels(
        &mut self,
        dx_px: f64,
        dy_px: f64,
        viewport_w: f64,
        viewport_h: f64,
    ) -> Result<()> {
        ensure_finite(dx_px, "dx_px")?;
        ensure_finite(dy_px, "dy_px")?;
        let vh = viewport_h.max(1.0);
        let _vw = viewport_w.max(1.0);
        let metres_per_px = (2.0 * self.distance_m * (0.5 * self.fov_y_rad).tan()) / vh;
        let (right, up, _) = self.basis();
        for i in 0..3 {
            self.target_m[i] += (-dx_px * right[i] + dy_px * up[i]) * metres_per_px;
        }
        Ok(())
    }

    /// Cursor-pinned zoom (`ndc_x, ndc_y in [-1, 1]`): shifts `target_m` by `(1 - scale)` along the
    /// cursor's offset on the target plane so the 3D point under the cursor never drifts.
    pub fn zoom_at_ndc(&mut self, scale: f64, ndc_x: f64, ndc_y: f64, aspect: f64) -> Result<()> {
        ensure_finite(scale, "scale")?;
        let k = scale.clamp(0.05, 20.0);
        let half_h_m = self.distance_m * (0.5 * self.fov_y_rad).tan();
        let half_w_m = half_h_m * aspect.max(1.0e-3);
        let (right, up, _) = self.basis();
        let offset = [
            ndc_x * half_w_m * right[0] + ndc_y * half_h_m * up[0],
            ndc_x * half_w_m * right[1] + ndc_y * half_h_m * up[1],
            ndc_x * half_w_m * right[2] + ndc_y * half_h_m * up[2],
        ];
        let next_dist = (self.distance_m * k).clamp(1.0e-3, 1.0e5);
        let actual_k = next_dist / self.distance_m;
        for (tgt, off) in self.target_m.iter_mut().zip(offset) {
            *tgt += (1.0 - actual_k) * off;
        }
        self.distance_m = next_dist;
        Ok(())
    }

    /// Snap orientation to one of the 6 standard architectural views.
    pub fn set_standard_view(&mut self, view: StandardView) {
        let (yaw, pitch) = match view {
            StandardView::Isometric => (-core::f64::consts::FRAC_PI_4, 0.558_505_360_638_185_5),
            StandardView::Top => (-core::f64::consts::FRAC_PI_2, MAX_PITCH_RAD),
            StandardView::Front => (-core::f64::consts::FRAC_PI_2, 0.0),
            StandardView::Right => (0.0, 0.0),
            StandardView::Back => (core::f64::consts::FRAC_PI_2, 0.0),
            StandardView::Left => (core::f64::consts::PI, 0.0),
        };
        self.yaw_rad = yaw;
        self.pitch_rad = pitch;
    }

    /// Frame a millimetre `AABB` tightly inside the viewport with a `15%` breathing margin.
    pub fn fit_bounds(&mut self, bounds_mm: &AABB, aspect: f64) -> Result<()> {
        if !bounds_mm.is_valid() {
            return Err(Error::invalid("cannot fit an empty bounding box"));
        }
        let c = bounds_mm.center();
        ensure_finite3([c[0], c[1], c[2]], "bounds center")?;
        self.target_m = [
            c[0] / MM_PER_METRE,
            c[1] / MM_PER_METRE,
            c[2] / MM_PER_METRE,
        ];
        let radius_m = (bounds_mm.diagonal() * 0.5 / MM_PER_METRE).max(0.05);
        let half_v = 0.5 * self.fov_y_rad;
        let half_h = (half_v.tan() * aspect.max(0.1)).atan();
        let limiting = half_v.min(half_h).max(0.05);
        self.distance_m = (radius_m / limiting.sin()) * 0.88;
        Ok(())
    }

    /// Column-major `[f32; 16]` `Proj * View_anchored` matrix in millimetre coordinates relative to
    /// `anchor_mm`, paired with Reverse-Z (`z_ndc = 1` at near plane, `z_ndc -> 0` at infinity;
    /// Nathan Reed 2015, *Depth Precision Visualized*).
    pub fn view_proj_anchored(&self, aspect: f64, anchor_mm: [f64; 3]) -> [f32; 16] {
        let eye_rel = [
            self.eye_mm()[0] - anchor_mm[0],
            self.eye_mm()[1] - anchor_mm[1],
            self.eye_mm()[2] - anchor_mm[2],
        ];
        let (right, up, fwd) = self.basis();
        // Right-handed view matrix where camera looks down -Z_cam (`-fwd`).
        let back = [-fwd[0], -fwd[1], -fwd[2]];
        let view = [
            [right[0], up[0], back[0], 0.0],
            [right[1], up[1], back[1], 0.0],
            [right[2], up[2], back[2], 0.0],
            [
                -dot3(right, eye_rel),
                -dot3(up, eye_rel),
                -dot3(back, eye_rel),
                1.0,
            ],
        ];

        let safe_aspect = aspect.max(1.0e-3);
        let dist_mm = (self.distance_m * MM_PER_METRE).max(1.0);
        let proj = if self.orthographic {
            let hh = self.ortho_half_height_mm().max(1.0e-3);
            let hw = hh * safe_aspect;
            let z_near = -dist_mm * 32.0;
            let z_far = dist_mm * 32.0;
            // Reverse-Z orthographic: z_cam = -z_near -> 1, z_cam = -z_far -> 0.
            let span = (z_far - z_near).max(1.0);
            [
                [1.0 / hw, 0.0, 0.0, 0.0],
                [0.0, 1.0 / hh, 0.0, 0.0],
                [0.0, 0.0, 1.0 / span, 0.0],
                [0.0, 0.0, z_far / span, 1.0],
            ]
        } else {
            let f = 1.0 / (0.5 * self.fov_y_rad).tan();
            let z_near = (dist_mm * NEAR_FRACTION).max(0.05);
            // Infinite Reverse-Z perspective: z_ndc = z_near / (-z_cam).
            [
                [f / safe_aspect, 0.0, 0.0, 0.0],
                [0.0, f, 0.0, 0.0],
                [0.0, 0.0, 0.0, -1.0],
                [0.0, 0.0, z_near, 0.0],
            ]
        };

        let m = mul4(proj, view);
        [
            m[0][0] as f32,
            m[0][1] as f32,
            m[0][2] as f32,
            m[0][3] as f32,
            m[1][0] as f32,
            m[1][1] as f32,
            m[1][2] as f32,
            m[1][3] as f32,
            m[2][0] as f32,
            m[2][1] as f32,
            m[2][2] as f32,
            m[2][3] as f32,
            m[3][0] as f32,
            m[3][1] as f32,
            m[3][2] as f32,
            m[3][3] as f32,
        ]
    }

    /// Unproject normalized device coordinates `ndc_x, ndc_y in [-1, 1]` into a world `(origin_mm, dir)` ray.
    pub fn screen_ray_mm(&self, ndc_x: f64, ndc_y: f64, aspect: f64) -> ([f64; 3], [f64; 3]) {
        let (right, up, fwd) = self.basis();
        let safe_aspect = aspect.max(1.0e-3);
        if self.orthographic {
            let hh = self.ortho_half_height_mm();
            let hw = hh * safe_aspect;
            let eye = self.eye_mm();
            let origin = [
                eye[0] + ndc_x * hw * right[0] + ndc_y * hh * up[0],
                eye[1] + ndc_x * hw * right[1] + ndc_y * hh * up[1],
                eye[2] + ndc_x * hw * right[2] + ndc_y * hh * up[2],
            ];
            (origin, fwd)
        } else {
            let tan_half = (0.5 * self.fov_y_rad).tan();
            let sx = ndc_x * safe_aspect * tan_half;
            let sy = ndc_y * tan_half;
            let dir = normalize3([
                fwd[0] + sx * right[0] + sy * up[0],
                fwd[1] + sx * right[1] + sy * up[1],
                fwd[2] + sx * right[2] + sy * up[2],
            ]);
            (self.eye_mm(), dir)
        }
    }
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

fn normalize3(v: [f64; 3]) -> [f64; 3] {
    let len = dot3(v, v).sqrt();
    if len <= 1.0e-12 {
        [0.0, 1.0, 0.0]
    } else {
        [v[0] / len, v[1] / len, v[2] / len]
    }
}

fn mul4(a: [[f64; 4]; 4], b: [[f64; 4]; 4]) -> [[f64; 4]; 4] {
    let mut out = [[0.0; 4]; 4];
    for c in 0..4 {
        for r in 0..4 {
            out[c][r] =
                a[0][r] * b[c][0] + a[1][r] * b[c][1] + a[2][r] * b[c][2] + a[3][r] * b[c][3];
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_pinned_zoom_preserves_world_point_on_target_plane() {
        let mut cam = OrbitCamera::default();
        let aspect = 16.0 / 9.0;
        let ndc = (0.45, -0.30);
        let point_on_target_plane = |c: &OrbitCamera| -> [f64; 3] {
            let (o, d) = c.screen_ray_mm(ndc.0, ndc.1, aspect);
            let (_, _, fwd) = c.basis();
            let tgt = c.target_mm();
            let t = dot3([tgt[0] - o[0], tgt[1] - o[1], tgt[2] - o[2]], fwd) / dot3(d, fwd);
            [o[0] + t * d[0], o[1] + t * d[1], o[2] + t * d[2]]
        };
        let before = point_on_target_plane(&cam);
        cam.zoom_at_ndc(0.6, ndc.0, ndc.1, aspect).unwrap();
        let after = point_on_target_plane(&cam);
        for i in 0..3 {
            assert!((before[i] - after[i]).abs() < 1.0e-6);
        }
    }

    #[test]
    fn reverse_z_maps_target_between_zero_and_one() {
        let cam = OrbitCamera::default();
        let mvp = cam.view_proj_anchored(1.5, [0.0; 3]);
        let t = cam.target_mm().map(|x| x as f32);
        let clip_z = mvp[2] * t[0] + mvp[6] * t[1] + mvp[10] * t[2] + mvp[14];
        let clip_w = mvp[3] * t[0] + mvp[7] * t[1] + mvp[11] * t[2] + mvp[15];
        let ndc_z = clip_z / clip_w;
        assert!(ndc_z > 0.0 && ndc_z < 1.0);
    }
}

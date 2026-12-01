//! Z-up CAD `OrbitCamera` stored internally in SI metres (`AGENTS.md`), with turntable
//! orbit, pixel-exact pan, matched Perspective/Orthographic scale, and cursor-pinned zoom.

use crate::projection::{cross3, normalize3};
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
pub(crate) const MAX_PITCH_RAD: f64 = 1.560_324_3;
/// Relative near-plane ratio (`z_near = 0.02 * distance`), maximizing `Depth32Float` Reverse-Z precision.
pub(crate) const NEAR_FRACTION: f64 = 2.0e-2;

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            target_m: [0.0, 0.0, 0.45],
            distance_m: 3.2,
            yaw_rad: -2.0 * core::f64::consts::FRAC_PI_3,
            pitch_rad: core::f64::consts::FRAC_PI_6,
            fov_y_rad: 0.872_664_625_997_164_8,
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
        let right = normalize3(cross3(fwd, [0.0, 0.0, 1.0]));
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
            // the Session Viewer's isometric: from 30 degrees up, 120 degrees round from +x toward -y
            StandardView::Isometric => (
                -2.0 * core::f64::consts::FRAC_PI_3,
                core::f64::consts::FRAC_PI_6,
            ),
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
        self.distance_m = (radius_m / half_v.min(half_h).max(0.05).sin()) * 0.88;
        Ok(())
    }
}

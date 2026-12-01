//! Anchored Infinite Reverse-Z projection (`view_proj_anchored`) and `screen_ray_mm`
//! unprojection for `OrbitCamera` (Nathan Reed 2015, *Depth Precision Visualized*).

use crate::camera::{NEAR_FRACTION, OrbitCamera};
use laika_viewer_model::MM_PER_METRE;

impl OrbitCamera {
    /// Column-major `[f32; 16]` `Proj * View_anchored` matrix in millimetre coordinates relative to
    /// `anchor_mm`, paired with Reverse-Z (`z_ndc = 1` at near plane, `z_ndc -> 0` at infinity).
    pub fn view_proj_anchored(&self, aspect: f64, anchor_mm: [f64; 3]) -> [f32; 16] {
        let eye_rel = [
            self.eye_mm()[0] - anchor_mm[0],
            self.eye_mm()[1] - anchor_mm[1],
            self.eye_mm()[2] - anchor_mm[2],
        ];
        let (right, up, fwd) = self.basis();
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
            let (z_near, z_far) = (-dist_mm * 8.0, dist_mm * 8.0);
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
            let (sx, sy) = (ndc_x * safe_aspect * tan_half, ndc_y * tan_half);
            let dir = normalize3([
                fwd[0] + sx * right[0] + sy * up[0],
                fwd[1] + sx * right[1] + sy * up[1],
                fwd[2] + sx * right[2] + sy * up[2],
            ]);
            (self.eye_mm(), dir)
        }
    }
}

pub(crate) fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn normalize3(v: [f64; 3]) -> [f64; 3] {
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
        let (aspect, ndc) = (16.0 / 9.0, (0.45, -0.30));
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

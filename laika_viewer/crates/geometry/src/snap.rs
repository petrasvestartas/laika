//! 7-tier CAD object snap (`OSnap`: `Endpoint`, `Vertex`, `Midpoint`, `Center`, `Perpendicular`,
//! `Nearest`, `Grid`) evaluated in screen-pixel aperture (`12 px` default).

use crate::camera::OrbitCamera;
use crate::cplane::CPlane;
use serde::{Deserialize, Serialize};

/// Ordered snap priority from sharpest topological feature (`Endpoint`) to fallback (`Grid`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SnapKind {
    Endpoint = 0,
    Vertex = 1,
    Midpoint = 2,
    Center = 3,
    Perpendicular = 4,
    Nearest = 5,
    Grid = 6,
}

impl SnapKind {
    /// Short drafting badge label rendered beside the live `OSnap` cursor marker.
    pub fn badge_label(self) -> &'static str {
        match self {
            Self::Endpoint => "End",
            Self::Vertex => "Vtx",
            Self::Midpoint => "Mid",
            Self::Center => "Cen",
            Self::Perpendicular => "Perp",
            Self::Nearest => "Near",
            Self::Grid => "Grid",
        }
    }
}

/// World-space snap point (`mm`) emitted by scene curves/edges/centres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapCandidate {
    pub kind: SnapKind,
    pub point_mm: [f64; 3],
}

/// User-configurable `OSnap` settings stored inside `Document`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SnapConfig {
    pub enabled: bool,
    pub grid_snap: bool,
    pub aperture_px: f64,
}

impl Default for SnapConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            grid_snap: true,
            aperture_px: 12.0,
        }
    }
}

/// Pick the highest-priority `SnapCandidate` within `config.aperture_px` of `cursor_px`,
/// falling back to `CPlane` grid snapping when `config.grid_snap` is active.
pub fn snap_point(
    cursor_px: [f64; 2],
    viewport_px: [f64; 2],
    camera: &OrbitCamera,
    cplane: &CPlane,
    config: SnapConfig,
    candidates: &[SnapCandidate],
) -> Option<SnapCandidate> {
    let vw = viewport_px[0].max(1.0);
    let vh = viewport_px[1].max(1.0);
    let aspect = vw / vh;
    let anchor = camera.target_mm();
    let mvp = camera.view_proj_anchored(aspect, anchor);

    if config.enabled && config.aperture_px >= 0.0 {
        let ap2 = config.aperture_px * config.aperture_px;
        let mut best: Option<(SnapKind, f64, [f64; 3])> = None;
        for cand in candidates {
            let Some(screen) = project_anchored_pixels(cand.point_mm, anchor, &mvp, vw, vh) else {
                continue;
            };
            let dx = screen[0] - cursor_px[0];
            let dy = screen[1] - cursor_px[1];
            let d2 = dx * dx + dy * dy;
            if d2 <= ap2 {
                let replace = match best {
                    None => true,
                    Some((k, best_d2, _)) => (cand.kind, d2) < (k, best_d2),
                };
                if replace {
                    best = Some((cand.kind, d2, cand.point_mm));
                }
            }
        }
        if let Some((kind, _, point_mm)) = best {
            return Some(SnapCandidate { kind, point_mm });
        }
    }

    let ndc_x = (cursor_px[0] / vw) * 2.0 - 1.0;
    let ndc_y = 1.0 - (cursor_px[1] / vh) * 2.0;
    let (ray_o, ray_d) = camera.screen_ray_mm(ndc_x, ndc_y, aspect);
    let hit = cplane.intersect_ray(ray_o, ray_d)?;
    if config.enabled && config.grid_snap && cplane.grid_step_mm > 1.0e-6 {
        let local = cplane.world_to_local(hit);
        let step = cplane.grid_step_mm;
        let snapped = cplane.local_to_world([
            (local[0] / step).round() * step,
            (local[1] / step).round() * step,
            0.0,
        ]);
        Some(SnapCandidate {
            kind: SnapKind::Grid,
            point_mm: snapped,
        })
    } else {
        Some(SnapCandidate {
            kind: SnapKind::Nearest,
            point_mm: hit,
        })
    }
}

/// Project a world `mm` point to viewport pixel coordinates using camera-anchored clip matrix `mvp`.
pub fn project_anchored_pixels(
    world_mm: [f64; 3],
    anchor_mm: [f64; 3],
    mvp: &[f32; 16],
    vw: f64,
    vh: f64,
) -> Option<[f64; 2]> {
    let x = (world_mm[0] - anchor_mm[0]) as f32;
    let y = (world_mm[1] - anchor_mm[1]) as f32;
    let z = (world_mm[2] - anchor_mm[2]) as f32;
    let cx = f64::from(mvp[0] * x + mvp[4] * y + mvp[8] * z + mvp[12]);
    let cy = f64::from(mvp[1] * x + mvp[5] * y + mvp[9] * z + mvp[13]);
    let cw = f64::from(mvp[3] * x + mvp[7] * y + mvp[11] * z + mvp[15]);
    if !cw.is_finite() || cw <= 1.0e-6 {
        return None;
    }
    let ndc_x = cx / cw;
    let ndc_y = cy / cw;
    Some([(ndc_x * 0.5 + 0.5) * vw, (0.5 - ndc_y * 0.5) * vh])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_beats_midpoint_inside_aperture() {
        let cam = OrbitCamera::default();
        let cp = CPlane::world_xy();
        let tgt = cam.target_mm();
        let cands = [
            SnapCandidate {
                kind: SnapKind::Midpoint,
                point_mm: tgt,
            },
            SnapCandidate {
                kind: SnapKind::Endpoint,
                point_mm: [tgt[0] + 1.0, tgt[1], tgt[2]],
            },
        ];
        let hit = snap_point(
            [400.0, 300.0],
            [800.0, 600.0],
            &cam,
            &cp,
            SnapConfig::default(),
            &cands,
        )
        .unwrap();
        assert_eq!(hit.kind, SnapKind::Endpoint);
    }
}

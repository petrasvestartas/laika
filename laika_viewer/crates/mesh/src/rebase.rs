//! Camera-relative `f64` origin rebasing (`translations[i] = f32(T_world - anchor)`).
//!
//! At `10,000,000 mm` (`10 km` survey coordinates), IEEE-754 `f32` (`24`-bit significand)
//! has `1 ULP = 1.0 mm`, causing visible vertex wobble during close-up CAD inspection.
//! Subtracting `anchor_mm` in `f64` before narrowing to `f32` restores sub-micrometre
//! precision around the camera target.

use laika_rs::Xform;

/// Split a `f64` column-major `laika_rs::Xform` into:
/// 1. `[f32; 16]` rotation/scale matrix with zeroed translation column, and
/// 2. Exact `[f64; 3]` world translation in millimetres.
pub fn split_world_xform(xform: &Xform) -> ([f32; 16], [f64; 3]) {
    let m = &xform.m;
    let model_rot_scale = [
        m[0] as f32,
        m[1] as f32,
        m[2] as f32,
        0.0,
        m[4] as f32,
        m[5] as f32,
        m[6] as f32,
        0.0,
        m[8] as f32,
        m[9] as f32,
        m[10] as f32,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
    ];
    let world_translation_mm = [m[12], m[13], m[14]];
    (model_rot_scale, world_translation_mm)
}

/// Tracks the active `f64` rebasing anchor (`mm`) and re-anchors only when the camera moves
/// farther than `REANCHOR_STEP_MM` (`50 m`).
#[derive(Clone, Copy, Debug, Default)]
pub struct AnchorRebase {
    pub anchor_mm: [f64; 3],
    pub initialized: bool,
}

/// Distance threshold (`50 m = 50,000 mm`) before rebasing the GPU translation slab.
pub const REANCHOR_STEP_MM: f64 = 50_000.0;

impl AnchorRebase {
    pub fn update(&mut self, target_mm: [f64; 3]) -> bool {
        let dx = target_mm[0] - self.anchor_mm[0];
        let dy = target_mm[1] - self.anchor_mm[1];
        let dz = target_mm[2] - self.anchor_mm[2];
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        if !self.initialized || dist > REANCHOR_STEP_MM {
            self.anchor_mm = target_mm;
            self.initialized = true;
            return true;
        }
        false
    }

    pub fn rebase_translations(&self, world_translations_mm: &[[f64; 3]]) -> Vec<[f32; 4]> {
        world_translations_mm
            .iter()
            .map(|t| {
                [
                    (t[0] - self.anchor_mm[0]) as f32,
                    (t[1] - self.anchor_mm[1]) as f32,
                    (t[2] - self.anchor_mm[2]) as f32,
                    0.0,
                ]
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rebasing_preserves_sub_millimetre_deltas_at_ten_kilometre_coordinates() {
        let far_a = [10_000_000.0_f64, -25_000_000.0, 420.0];
        let far_b = [10_000_000.125_f64, -25_000_000.0, 420.0];
        assert_eq!((far_b[0] as f32) - (far_a[0] as f32), 0.0);
        let mut rebase = AnchorRebase::default();
        assert!(rebase.update(far_a));
        let rebased = rebase.rebase_translations(&[far_a, far_b]);
        assert!((rebased[1][0] - rebased[0][0] - 0.125).abs() < 1.0e-6);
    }
}

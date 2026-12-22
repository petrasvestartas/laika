//! `GpuPath`: how much work the graphics chip does besides drawing. `Full` sorts out hidden
//! shapes with compute shaders and indirect draws, which pays on desktop chips. `Plain` draws
//! every shape directly from vertex buffers and limits the picture size: phones draw the same
//! picture without the features their drivers handle badly.

use crate::composer::FrameComposer;
use crate::points_cs::PointRasterMode;
use std::sync::atomic::{AtomicBool, Ordering};

/// Set once before the first document and viewport are made.
static PLAIN: AtomicBool = AtomicBool::new(false);

/// Most pixels a plain viewport draws; about 1250 x 1250.
const PLAIN_MAX_PIXELS: f32 = 1_600_000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GpuPath {
    #[default]
    Full,
    Plain,
}

impl GpuPath {
    /// The path every new document and viewport uses.
    pub fn current() -> Self {
        if PLAIN.load(Ordering::Relaxed) {
            Self::Plain
        } else {
            Self::Full
        }
    }

    /// Choose the path; call it before making the first document.
    pub fn choose(self) {
        PLAIN.store(self == Self::Plain, Ordering::Relaxed);
    }

    /// Pixels per point for a viewport of `size` points: the screen's own value, lowered on the
    /// plain path until the picture has at most `PLAIN_MAX_PIXELS`, but never below one.
    pub fn pixels_per_point(self, screen: f32, size: [f32; 2]) -> f32 {
        let sharp = if screen.is_finite() {
            screen.clamp(1.0, 5.0)
        } else {
            1.0
        };
        if self == Self::Full {
            return sharp;
        }
        let area = size[0].max(1.0) * size[1].max(1.0);
        let limit = (PLAIN_MAX_PIXELS / area).sqrt();
        sharp.min(limit).max(1.0)
    }
}

impl FrameComposer {
    /// Switch off every compute step that decides what to draw.
    pub fn apply_path(&mut self, path: GpuPath) {
        if path == GpuPath::Full {
            return;
        }
        let cull = &mut self.gpu.cull;
        cull.enabled = false;
        cull.occlusion = false;
        cull.supported = false;
        let overlay = &mut self.gpu.overlay;
        overlay.enabled = false;
        overlay.occlusion = false;
        overlay.supported = false;
        self.section.edl.points.mode = PointRasterMode::Splat;
    }
}

#[cfg(test)]
mod tests {
    use super::GpuPath;

    #[test]
    fn plain_path_limits_the_picture_of_a_large_phone() {
        let unfolded = [720.0, 800.0];
        assert_eq!(GpuPath::Full.pixels_per_point(2.5, unfolded), 2.5);
        let ppp = GpuPath::Plain.pixels_per_point(2.5, unfolded);
        let pixels = unfolded[0] * ppp * unfolded[1] * ppp;
        assert!((1_590_000.0..=1_610_000.0).contains(&pixels), "{pixels}");
        assert_eq!(GpuPath::Plain.pixels_per_point(2.0, [300.0, 500.0]), 2.0);
        assert_eq!(GpuPath::Plain.pixels_per_point(1.0, [4000.0, 3000.0]), 1.0);
        assert_eq!(
            GpuPath::Plain.pixels_per_point(f32::NAN, [0.0, f32::NAN]),
            1.0
        );
    }
}

//! Serializable design-system `ThemeTokens` (`AGENTS.md`: never hard-code UI colours,
//! radii, or spacing inside widget or diagram code).
//!
//! Default palette follows the minimal Session Viewer & Wood technical-drafting aesthetic:
//! crisp `#ffffff` dock & panels, `#f5f5f5` subtle cells, `1 px` `#d2d2d2` rules, `#111111`
//! ink, `#c8def5` text/completion highlight, and warm clay/gold CAD indicators.

// https://petrasvestartas.github.io/laika/docs/#/course/journey/tutorial-one-model

use serde::{Deserialize, Serialize};

/// Packed 8-bit sRGB colour with alpha
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgba8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba8 {

    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self::new(r, g, b, 255)
    }

    /// Normalized `[0.0, 1.0]` RGBA for WGSL uniforms and vertex attributes.
    pub fn to_f32_array(self) -> [f32; 4] {
        [
        f32::from(self.r) / 255.0,
        f32::from(self.g) / 255.0,
        f32::from(self.b) / 255.0,
        f32::from(self.a) / 255.0,
        ]
    }
}

const fn default_selection_bg() -> Rgba8 {
    Rgba8::rgb(200, 222, 245)
}

const fn default_lamp_lit() -> Rgba8 {
    Rgba8::rgb(255, 216, 80)
}

const fn default_lock_closed() -> Rgba8 {
    Rgba8::rgb(225, 180, 90)
}

const fn default_row_selected() -> Rgba8 {
    Rgba8::rgb(255, 255, 0)
}

const fn default_swatch_fallback() -> Rgba8 {
    Rgba8::rgb(180, 180, 180)
}

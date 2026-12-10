//! Serializable design-system `ThemeTokens` (`AGENTS.md`: never hard-code UI colours,
//! radii, or spacing inside widget or diagram code).
//!
//! Default palette follows the minimal Session Viewer & Wood technical-drafting aesthetic:
//! crisp `#ffffff` dock & panels, `#f5f5f5` subtle cells, `1 px` `#d2d2d2` rules, `#111111`
//! ink, `#c8def5` text/completion highlight, and warm clay/gold CAD indicators.

// https://petrasvestartas.github.io/laika/docs/#/course/journey/tutorial-one-model

use serde::{Deserialize, Serialize};

/// Packed 8-bit sRGB colour with alpha.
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

/// Complete colour, stroke, radius, and spacing token sheet shared by `ui-egui`, `render`, and CLI diagrams.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThemeTokens {
    pub name: String,
    pub viewport_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub cell_bg: Rgba8,
    pub border_hairline: Rgba8,
    pub ink_primary: Rgba8,
    pub ink_muted: Rgba8,
    pub accent_primary: Rgba8,
    pub selection_gold: Rgba8,
    pub hover_cyan: Rgba8,
    pub surface_clay: Rgba8,
    pub edge_ink: Rgba8,
    pub feature_crimson: Rgba8,
    pub grid_minor: Rgba8,
    pub grid_major: Rgba8,
    pub axis_x: Rgba8,
    pub axis_y: Rgba8,
    pub axis_z: Rgba8,
    #[serde(default = "default_selection_bg")]
    // When deserializing serde calls function default_selection_bg and uses its return value.
    pub selection_bg: Rgba8,
    #[serde(default = "default_lamp_lit")]
    pub lamp_lit: Rgba8,
    #[serde(default = "default_lock_closed")]
    pub lock_closed: Rgba8,
    #[serde(default = "default_row_selected")]
    pub row_selected: Rgba8,
    #[serde(default = "default_swatch_fallback")]
    pub swatch_fallback: Rgba8,
    pub corner_radius_px: f32,
    pub panel_padding_px: f32,
    pub item_spacing_px: f32,
    pub row_height_px: f32,
    pub stroke_hairline_px: f32,
}

impl Default for ThemeTokens {
    fn default() -> Self {
        Self::wood_light()
    }
}

impl ThemeTokens {
    /// Clean white paper drafting palette matching Session Viewer and Wood documentation sheets.
    pub fn wood_light() -> Self {
        Self {
            name: "wood-light".to_owned(),
            viewport_bg: Rgba8::rgb(249, 249, 247), // #f9f9f7
            panel_bg: Rgba8::rgb(255, 255, 255),    // #ffffff
            cell_bg: Rgba8::rgb(245, 245, 245),     // #f5f5f5
            border_hairline: Rgba8::rgb(210, 210, 210), // #d2d2d2
            ink_primary: Rgba8::rgb(17, 17, 17),    // #111111
            ink_muted: Rgba8::rgb(112, 116, 122),   // #70747a
            accent_primary: Rgba8::rgb(0, 124, 85), // #007c55
            selection_gold: Rgba8::rgb(255, 255, 0), // #ffff00 Session Viewer selection yellow
            hover_cyan: Rgba8::rgb(18, 138, 178),   // #128ab2
            surface_clay: Rgba8::rgb(214, 188, 152), // warm architectural model tone
            edge_ink: Rgba8::rgb(30, 33, 38),       // sharp crease ink
            feature_crimson: Rgba8::rgb(196, 48, 43), // element cut/joint feature outline
            grid_minor: Rgba8::rgb(228, 228, 224),
            grid_major: Rgba8::rgb(194, 194, 188),
            axis_x: Rgba8::rgb(204, 54, 48),
            axis_y: Rgba8::rgb(36, 150, 76),
            axis_z: Rgba8::rgb(42, 108, 204),
            selection_bg: default_selection_bg(),
            lamp_lit: default_lamp_lit(),
            lock_closed: default_lock_closed(),
            row_selected: default_row_selected(),
            swatch_fallback: default_swatch_fallback(),
            corner_radius_px: 0.0,
            panel_padding_px: 6.0,
            item_spacing_px: 4.0,
            row_height_px: 22.0,
            stroke_hairline_px: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn theme_tokens_provide_high_contrast_drafting_defaults() {
        let t = ThemeTokens::wood_light();
        assert_eq!(t.panel_bg, Rgba8::rgb(255, 255, 255));
        assert_eq!(t.border_hairline, Rgba8::rgb(210, 210, 210));
        assert!(t.ink_primary.to_f32_array()[0] < 0.15);
        assert!((t.stroke_hairline_px - 1.0).abs() < f32::EPSILON);
    }
}

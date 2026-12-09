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
pub struct Rbga8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}
//! Serializable viewport `DisplaySettings` (`DisplayStyle`, opacity, grid, section plane,
//! Arctic silhouette outlines, ground shadows, and `Layers` panel visibility).

use laika_viewer_render::DisplayStyle;
use serde::{Deserialize, Serialize};

/// Pure document display settings persisted in `.laika` project files.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DisplaySettings {
    pub style: DisplayStyle,
    pub opacity: f32,
    pub show_grid: bool,
    pub section_plane: Option<[f64; 4]>,
    #[serde(default)]
    pub shadows: bool,
    /// Width of the Arctic silhouette outline around every solid, logical px (times the pixel ratio on screen).
    #[serde(default = "default_outline_px")]
    pub outline_px: f32,
    /// Whether the construction plane takes the solids' contact shadows; off for the docs' pictures of the objects alone.
    #[serde(default = "default_ground_shadow")]
    pub ground_shadow: bool,
    /// Whether the right-side hierarchical `Layers` panel is open (`false` by default).
    #[serde(default)]
    pub layers_panel: bool,
    /// Monotonic counter bumped by `Layers All` (`layer.panel {"mode":"all"}`) to unfold all layer rows.
    #[serde(default)]
    pub layers_expand_all: u64,
}

/// Contact shadows on the construction plane, as the viewer has had them.
const fn default_ground_shadow() -> bool {
    true
}

/// The Session Viewer's Arctic outline: with the edges drawn over it, three to four pixels at a pixel ratio of three.
const fn default_outline_px() -> f32 {
    0.5
}

impl DisplaySettings {
    /// Whether screen-space GTAO and ground contact shadows are active.
    pub const fn uses_ao(&self) -> bool {
        matches!(self.style, DisplayStyle::Arctic) || self.shadows
    }
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            style: DisplayStyle::ShadedEdges,
            opacity: 1.0,
            show_grid: true,
            section_plane: None,
            shadows: false,
            outline_px: default_outline_px(),
            ground_shadow: default_ground_shadow(),
            layers_panel: false,
            layers_expand_all: 0,
        }
    }
}

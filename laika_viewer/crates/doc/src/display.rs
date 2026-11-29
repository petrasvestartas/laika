//! Serializable viewport `DisplaySettings` (`DisplayStyle`, opacity, grid, section plane, outline).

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
    /// Black silhouette outline; `None` follows the style (Arctic draws one).
    #[serde(default)]
    pub outline: Option<bool>,
}

impl DisplaySettings {
    /// Whether screen-space GTAO and ground contact shadows are active.
    pub const fn uses_ao(&self) -> bool {
        matches!(self.style, DisplayStyle::Arctic) || self.shadows
    }

    /// Whether the black screen-space silhouette outline is drawn.
    pub fn uses_outline(&self) -> bool {
        self.outline
            .unwrap_or(matches!(self.style, DisplayStyle::Arctic))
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
            outline: None,
        }
    }
}

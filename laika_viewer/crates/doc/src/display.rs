//! Serializable viewport `DisplaySettings` (`DisplayStyle`, opacity, grid, section plane).

use laika_viewer_render::DisplayStyle;
use serde::{Deserialize, Serialize};

/// Pure document display settings persisted in `.laika` project files.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DisplaySettings {
    pub style: DisplayStyle,
    pub opacity: f32,
    pub show_grid: bool,
    pub section_plane: Option<[f64; 4]>,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            style: DisplayStyle::ShadedEdges,
            opacity: 1.0,
            show_grid: true,
            section_plane: None,
        }
    }
}

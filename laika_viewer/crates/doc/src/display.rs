//! Serializable viewport `DisplaySettings` (`DisplayStyle`, opacity, grid, section plane).

use laika_viewer_render::DisplayStyle;
use serde::{Deserialize, Serialize};

/// Snap kind bitmask flags (`End`, `Mid`, `Center`, `Vertex`, `Near`, `Perp`).
pub const SNAP_END: u8 = 1 << 0;
pub const SNAP_MID: u8 = 1 << 1;
pub const SNAP_CENTER: u8 = 1 << 2;
pub const SNAP_VERTEX: u8 = 1 << 3;
pub const SNAP_NEAR: u8 = 1 << 4;
pub const SNAP_PERP: u8 = 1 << 5;
pub const SNAP_ALL: u8 = 0x3F;

const fn default_true() -> bool {
    true
}

const fn default_snap_mask() -> u8 {
    SNAP_ALL
}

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
    /// Whether child objects hung under an `Element` (`attributes` group) are displayed.
    #[serde(default)]
    pub element_attributes: bool,
    /// Whether `Element` joint/contact/cut interaction outlines are displayed.
    #[serde(default = "default_true")]
    pub element_interactions: bool,
    /// Active object-snap kind bitmask (`SNAP_END | SNAP_MID | ...`).
    #[serde(default = "default_snap_mask")]
    pub snap_mask: u8,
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
            element_attributes: false,
            element_interactions: true,
            snap_mask: SNAP_ALL,
        }
    }
}

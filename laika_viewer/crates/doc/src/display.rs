//! Serializable viewport `DisplaySettings`, `SNAP_*` bitmasks, `GizmoSettings`, and
//! `RenderOptions` conversion (`<= 6` arbitrary clipping planes, outlines, lighting, EDL).

use laika_viewer_geometry::GizmoAlign;
pub use laika_viewer_render::MAX_CLIP_PLANES;
use laika_viewer_render::{DisplayStyle, RenderOptions};
use serde::{Deserialize, Serialize};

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
const fn default_outline_px() -> f32 {
    0.5
}
const fn default_one() -> f32 {
    1.0
}
const fn default_edl() -> f32 {
    0.25
}
const fn default_aspect() -> f64 {
    16.0 / 9.0
}

/// Alignment mode and optional relocated pivot for the 3D Gumball manipulator.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GizmoSettings {
    pub align: GizmoAlign,
    pub custom_pivot_mm: Option<[f64; 3]>,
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
    #[serde(default = "default_outline_px")]
    pub outline_px: f32,
    #[serde(default = "default_true")]
    pub ground_shadow: bool,
    #[serde(default)]
    pub layers_panel: bool,
    #[serde(default)]
    pub layers_expand_all: u64,
    #[serde(default)]
    pub element_attributes: bool,
    /// Outlines of `Element` features (joints, cuts, drills); hidden until asked for.
    #[serde(default)]
    pub element_interactions: bool,
    #[serde(default = "default_snap_mask")]
    pub snap_mask: u8,
    #[serde(default)]
    pub outlines: bool,
    #[serde(default = "default_true")]
    pub lighting: bool,
    #[serde(default)]
    pub backfaces: bool,
    #[serde(default = "default_true")]
    pub show_edges: bool,
    #[serde(default = "default_one")]
    pub point_size: f32,
    #[serde(default = "default_edl")]
    pub edl_strength: f32,
    #[serde(default)]
    pub clip_planes: [[f64; 4]; MAX_CLIP_PLANES],
    #[serde(default)]
    pub clip_count: usize,
    #[serde(default = "default_true")]
    pub clip_enabled: bool,
    #[serde(default = "default_true")]
    pub clip_fill: bool,
    #[serde(default)]
    pub view_names: bool,
    #[serde(skip, default = "default_aspect")]
    pub viewport_aspect: f64,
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
            ground_shadow: true,
            layers_panel: false,
            layers_expand_all: 0,
            element_attributes: false,
            element_interactions: false,
            snap_mask: SNAP_ALL,
            outlines: false,
            lighting: true,
            backfaces: false,
            show_edges: true,
            point_size: 1.0,
            edl_strength: default_edl(),
            clip_planes: [[0.0; 4]; MAX_CLIP_PLANES],
            clip_count: 0,
            clip_enabled: true,
            clip_fill: true,
            view_names: false,
            viewport_aspect: default_aspect(),
        }
    }
}

impl DisplaySettings {
    pub const fn uses_ao(&self) -> bool {
        matches!(self.style, DisplayStyle::Arctic | DisplayStyle::Realistic) || self.shadows
    }

    pub const fn uses_post_pass(&self) -> bool {
        self.uses_ao() || (self.outlines && self.outline_px > 0.0)
    }

    /// Assemble GPU `RenderOptions`, merging active `clip_planes` and `section_plane` (`<= 6`).
    pub fn to_render_options(&self) -> RenderOptions {
        let mut planes = [[0.0; 4]; MAX_CLIP_PLANES];
        let mut count = 0_usize;
        if self.clip_enabled {
            for &pl in self
                .clip_planes
                .iter()
                .take(self.clip_count.min(MAX_CLIP_PLANES))
            {
                planes[count] = pl;
                count += 1;
            }
        }
        if let Some(sec) = self.section_plane
            && count < MAX_CLIP_PLANES
        {
            planes[count] = sec;
            count += 1;
        }
        RenderOptions {
            style: self.style,
            opacity: self.opacity,
            show_grid: self.show_grid,
            show_edges: self.show_edges,
            lighting: self.lighting,
            backfaces: self.backfaces,
            outlines: self.outlines || self.style == DisplayStyle::Arctic && self.outline_px > 0.0,
            outline_px: self.outline_px,
            ground_shadow: self.ground_shadow,
            shadows: self.shadows,
            point_size: self.point_size,
            edl_strength: self.edl_strength,
            clip_planes: planes,
            clip_count: count,
            clip_fill: self.clip_fill,
        }
    }
}

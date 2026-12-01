//! OpenType `MATH` table constants, glyph ink-box metrics, and stretchy delimiter
//! construction descriptors in `em` units.

/// Which embedded `NewCM` face a glyph comes from.
pub type FontId = u8;
pub const MATH: FontId = 0;
pub const TEXT: FontId = 1;
pub const BOLD: FontId = 2;
pub const MONO: FontId = 3;

/// Font file names in `FontId` order (`assets/stage/`).
pub const FILES: [&str; 4] = [
    "NewCMMath-Book.otf",
    "NewCM10-Book.otf",
    "NewCM10-Bold.otf",
    "NewCMMono10-Book.otf",
];

/// OpenType `MATH` table constants normalized to `em` units.
#[derive(Clone, Copy, Default, Debug)]
pub struct Constants {
    pub script: f32,
    pub script_script: f32,
    pub delimited_min: f32,
    pub display_op_min: f32,
    pub axis: f32,
    pub accent_base: f32,
    pub sub_down: f32,
    pub sub_top_max: f32,
    pub sub_drop_min: f32,
    pub sup_up: f32,
    pub sup_up_cramped: f32,
    pub sup_bottom_min: f32,
    pub sup_drop_max: f32,
    pub sub_sup_gap: f32,
    pub sup_bottom_max_with_sub: f32,
    pub space_after_script: f32,
    pub upper_gap: f32,
    pub upper_rise: f32,
    pub lower_gap: f32,
    pub lower_drop: f32,
    pub num_up: f32,
    pub num_up_display: f32,
    pub den_down: f32,
    pub den_down_display: f32,
    pub num_gap: f32,
    pub num_gap_display: f32,
    pub rule: f32,
    pub den_gap: f32,
    pub den_gap_display: f32,
    pub overbar_gap: f32,
    pub overbar_rule: f32,
    pub overbar_extra: f32,
    pub underbar_gap: f32,
    pub underbar_rule: f32,
    pub underbar_extra: f32,
    pub radical_gap: f32,
    pub radical_gap_display: f32,
    pub radical_rule: f32,
    pub radical_extra: f32,
    pub stretch_gap_above: f32,
    pub stretch_gap_below: f32,
}

/// Ink bounding box, horizontal advance, and italic correction of one glyph in `em`.
#[derive(Clone, Copy, Default, Debug)]
pub struct Metrics {
    pub advance: f32,
    pub left: f32,
    pub right: f32,
    pub height: f32,
    pub depth: f32,
    pub italic: f32,
}

/// One connector piece of an assembled stretchy OpenType `MATH` glyph, in `em`.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub gid: u16,
    pub start: f32,
    pub end: f32,
    pub advance: f32,
    pub extender: bool,
}

/// Discrete size variants and multi-piece assembly recipe of a stretchy glyph.
#[derive(Clone, Debug, Default)]
pub struct Construction {
    pub variants: Vec<(u16, f32)>,
    pub parts: Vec<Part>,
}

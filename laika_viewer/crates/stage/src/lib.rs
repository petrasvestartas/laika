//! L6 `laika-viewer-stage`: OpenType `MATH` TeX typesetter (`NewCM` + `swash`),
//! `compas_fd` Force Density & `compas_tna` Thrust Network Analysis presentation engine,
//! LCS formula morphing, sign-colored matrices, and 3D-Left / 2D-Right `Scene3` bridge.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod actions_apply;
pub mod actions_style;
mod actions_transfer;
mod check;
pub mod deck;
mod deck_actions;
mod deck_content;
mod deck_fill;
mod deck_macros;
mod deck_matrix_flat;
mod deck_net;
mod deck_palette;
mod deck_parse;
mod deck_step;
mod deck_types;
mod deck_values;
pub mod draw;
pub mod eval;
pub mod flat;
pub mod font;
mod font_types;
pub mod geometry;
mod labels;
mod layout;
mod matrix;
mod matrix_labels;
mod morph;
pub mod net;
mod net_matrices;
mod object;
pub mod paint;
mod paint_atlas;
mod paint_frame;
mod paint_logos;
mod paint_prims;
mod paint_slide;
pub mod presentation;
pub mod run;
mod run_frame;
mod run_nav;
mod run_overlays;
mod run_step;
mod run_types;
pub mod spatial;
mod spatial_geom;
pub mod tex;
mod tex_box;
mod tex_commands;
mod tex_frac_delim;
mod tex_lexer;
mod tex_mbox;
mod tex_nodes;
mod tex_parse;
mod tex_prose;
mod tex_stretch;
mod tex_symbols;
mod tex_types;
pub mod tween;
pub mod view;

#[cfg(test)]
mod deck_tests;
#[cfg(test)]
mod tests;

pub use actions_style::matrix_name_key;
pub use font::Fonts;
pub use paint::{Atlas, Frame, Picture, paint_expr_at};
pub use presentation::Presentation;
pub use run::Stage;
pub use spatial::Scene3;

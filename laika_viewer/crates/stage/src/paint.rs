//! Public `paint` facade re-exporting `Atlas`, `Frame`, `Picture`, `paint`, and `paint_expr_at`.

pub use crate::paint_atlas::{Atlas, dilate_alpha};
pub use crate::paint_frame::{Frame, Picture, c32, picture};
pub use crate::paint_logos::paint_expr_at;
pub use crate::paint_slide::{paint, paint_draws, paint_with_options};

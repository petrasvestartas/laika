//! Public `paint` facade re-exporting `Atlas`, `Frame`, `Picture`, `paint`, and `paint_expr_at`.

pub use crate::paint_atlas::{Atlas, Picture, dilate_alpha, picture};
pub use crate::paint_frame::{Frame, c32};
pub use crate::paint_logos::paint_expr_at;
pub use crate::paint_slide::{paint, paint_with_options};

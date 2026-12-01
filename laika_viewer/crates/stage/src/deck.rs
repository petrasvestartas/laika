//! Public YAML deck facade re-exporting types, palettes, and `index`/`chapter`/`pictures` parsers.

pub use crate::deck_palette::{chapter_palette, default_palette, theme_palette};
pub use crate::deck_parse::{chapter, index};
pub use crate::deck_types::{
    Action, CameraSpec, Chapter, Content, FlatKind, FlatSpec, Grid, Index, Kind, MatrixSpec,
    ObjSpec, Override, PINNED, Pos, RowItem, Scalar, Slide, Step, Theme, plain,
};
pub use crate::deck_values::{num_text, pictures, pos};

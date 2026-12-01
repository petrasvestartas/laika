//! Public TeX typesetting facade re-exporting primitives, colour parsing, part-key
//! normalization, display/inline formula layout, wrapped prose, and code blocks.

pub use crate::tex_lexer::{hex, normalize_key};
pub use crate::tex_prose::{code, prose, typeset};
pub use crate::tex_types::{Expr, Prim, Rgba, Shape};

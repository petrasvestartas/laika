//! L3 `laika-viewer-doc`: authoritative CAD `Document`, hierarchical `Layer`s,
//! `SelectionState`, `DisplaySettings` (`<= 6` clipping planes), lossless `UndoStack`,
//! and `ScenePacket` GPU synchronization.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod display;
pub mod document;
pub mod layer;
pub mod selection;
pub mod sync;
pub mod undo;

pub use display::{
    CLIPPING_PLANE_NAME, ClipMode, DisplaySettings, MAX_CLIP_PLANES, clip_plane_from_mode,
    is_clipping_plane_name, world_clip_equation,
};
pub use document::{Document, EntityRecord};
pub use layer::Layer;
pub use selection::{SelectionMode, SelectionState};
pub use undo::MAX_UNDO_STEPS;

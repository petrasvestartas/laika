//! L3 `laika-viewer-doc`: authoritative CAD `Document` uniting `laika_rs::Session`,
//! hierarchical `Layer`s, `SelectionState`, `OrbitCamera`, `CPlane`, `DisplaySettings`,
//! and a bounded `64`-step lossless `UndoStack`.
//!
//! ```rust
//! use laika_viewer_doc::Document;
//! let mut doc = Document::new();
//! doc.snapshot_for_undo();
//! assert_eq!(doc.layers.len(), 1);
//! ```

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod bounds;
pub(crate) mod cache;
pub mod clip_doc;
pub mod display;
pub mod document;
pub mod ext;
pub mod layer;
pub mod selection;
pub mod session_load;
pub mod sync;
pub mod undo;

pub use clip_doc::{
    CLIPPING_PLANE_NAME, ClipMode, clip_plane_from_mode, is_clipping_plane_name,
    world_clip_equation,
};
pub use display::{
    DisplaySettings, GizmoSettings, MAX_CLIP_PLANES, SNAP_ALL, SNAP_CENTER, SNAP_END, SNAP_MID,
    SNAP_NEAR, SNAP_PERP, SNAP_VERTEX,
};
pub use document::{Document, EntityRecord};
pub use layer::Layer;
pub use selection::{ControlId, ControlNet, SelectionMode, SelectionState, SubTarget};
pub use undo::MAX_UNDO_STEPS;

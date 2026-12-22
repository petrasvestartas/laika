//! L3 `laika-viewer-doc`: authoritative CAD `Document` uniting `laika_rs::Session`,
//! hierarchical `Layer`s, `SelectionState`, `ControlNet`, `OrbitCamera`, `CPlane`,
//! `DisplaySettings`, headless CPU ray picking (`ray_pick`), `UndoStack`, and cached world rows.
//!
//! ```rust
//! use laika_viewer_doc::Document;
//! let mut doc = Document::new();
//! doc.snapshot_for_undo();
//! assert_eq!(doc.layers.len(), 1);
//! ```

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod array;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod array_bench;
pub(crate) mod array_convert;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod array_gpu_tests;
pub(crate) mod array_refresh;
pub(crate) mod array_sync;
#[cfg(test)]
mod array_tests;
pub mod bounds;
pub(crate) mod cache;
pub mod clip_doc;
pub mod control_net;
pub mod dirty;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod dirty_bench;
#[cfg(test)]
mod dirty_tests;
pub mod display;
pub mod document;
pub mod ext;
pub mod layer;
pub(crate) mod layer_rows;
pub mod pool_sync;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod pool_sync_tests;
pub mod ray_pick;
pub mod refresh;
pub mod selection;
pub mod session_load;
pub mod sync;
pub mod undo;
pub mod warm;
pub mod world;

pub use array::INSTANCE_ARRAY_KIND;
pub use clip_doc::{
    CLIPPING_PLANE_NAME, ClipMode, clip_plane_from_mode, is_clipping_plane_name,
    world_clip_equation,
};
pub use control_net::{ControlId, ControlNet};
pub use dirty::RowChange;
pub use display::{
    DisplaySettings, GizmoSettings, MAX_CLIP_PLANES, SNAP_ALL, SNAP_CENTER, SNAP_END, SNAP_MID,
    SNAP_NEAR, SNAP_PERP, SNAP_VERTEX,
};
pub use document::{Document, EntityRecord};
pub use layer::Layer;
pub use ray_pick::{ray_pick_packet, ray_pick_target, screen_ray_pick};
pub use selection::{SelectionMode, SelectionState, SubTarget};
pub use undo::MAX_UNDO_STEPS;
pub use world::row_geometry;

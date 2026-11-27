//! L3 `laika-viewer-doc`: scene `Document` wrapping `laika_rs::Session`, hierarchical
//! `Layer` table, `SelectionState`, `DisplaySettings`, bounded lossless `UndoStack`,
//! and `ScenePacket` synchronization.
//!
//! Layer boundary (`AGENTS.md`): zero dependencies on `egui`, `eframe`, `winit`, or `rfd`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod display;
pub mod document;
pub mod layer;
pub mod selection;

pub use display::DisplaySettings;
pub use document::{Document, EntityRecord, MAX_UNDO_STEPS};
pub use layer::Layer;
pub use selection::{SelectionMode, SelectionState};

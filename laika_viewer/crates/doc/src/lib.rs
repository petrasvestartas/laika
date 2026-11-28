//! L3 `laika-viewer-doc`: authoritative CAD `Document` uniting `laika_rs::Session`,
//! hierarchical `Layer`s, `SelectionState`, `OrbitCamera`, `CPlane`, `DisplaySettings`,
//! and a bounded `64`-step lossless `UndoStack`.
//!
//! Layer boundary (`AGENTS.md`): zero dependencies on `egui`, `eframe`, `winit`, or `rfd`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod display;
pub mod document;
pub mod layer;
pub mod selection;
pub mod sync;
pub mod undo;

pub use display::DisplaySettings;
pub use document::{Document, EntityRecord};
pub use layer::Layer;
pub use selection::{SelectionMode, SelectionState};
pub use undo::MAX_UNDO_STEPS;

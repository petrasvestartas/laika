//! Root `laika_viewer` library and WebAssembly crate re-exporting all `L0..L6` crates.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub use laika_viewer_doc as doc;
pub use laika_viewer_engine as engine;
pub use laika_viewer_geometry as geometry;
pub use laika_viewer_io as io;
pub use laika_viewer_mcp as mcp;
pub use laika_viewer_mesh as mesh;
pub use laika_viewer_model as model;
pub use laika_viewer_render as render;
pub use laika_viewer_stage as stage;
pub use laika_viewer_ui_egui as ui;

pub mod live;
pub mod scene;
pub mod stage_fetch;
pub mod stage_host;
pub mod text_overlay;
pub mod url_params;
#[cfg(target_arch = "wasm32")]
mod web_app;

#[cfg(target_arch = "wasm32")]
pub use web_app::{execute_command_json, reload_scene, run_web, ui_state_json};

//! Root `laika_viewer` library and WebAssembly crate re-exporting `L0..L6` crates
//! and providing the ergonomic [`Viewer`] end-user CAD & offscreen rendering API.
//!
//! ```rust
//! use laika_viewer::prelude::*;
//!
//! let mut viewer = Viewer::new();
//! let timber = viewer.add_layer("Timber", Rgba8::rgb(212, 180, 140), None);
//! viewer.set_active_layer(timber)?;
//! let beam = viewer.add_box([0.0, 0.0, 0.0], [1_200.0, 120.0, 160.0])?;
//! viewer.translate(&[beam], [0.0, 0.0, 40.0])?;
//! viewer.set_view("isometric")?;
//! viewer.fit_view(16.0 / 9.0)?;
//! assert_eq!(viewer.entities().len(), 1);
//! assert!(!viewer.to_laika_bytes()?.is_empty());
//! # Ok::<(), Error>(())
//! ```

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub use laika_viewer_doc as doc;
pub use laika_viewer_engine as engine;
pub use laika_viewer_geometry as geometry;
pub use laika_viewer_io as io;
#[cfg(feature = "mcp")]
pub use laika_viewer_mcp as mcp;
pub use laika_viewer_mesh as mesh;
pub use laika_viewer_model as model;
pub use laika_viewer_render as render;
#[cfg(feature = "stage")]
pub use laika_viewer_stage as stage;
#[cfg(feature = "ui")]
pub use laika_viewer_ui_egui as ui;

pub mod live;
pub mod prelude;
pub mod scene;
#[cfg(feature = "stage")]
pub mod stage_fetch;
#[cfg(feature = "stage")]
pub mod stage_host;
#[cfg(feature = "stage")]
mod stage_input;
#[cfg(feature = "stage")]
pub mod text_overlay;
pub mod url_params;
pub mod viewer;
pub mod viewer_ops;
#[cfg(all(target_arch = "wasm32", feature = "ui"))]
pub mod web_api;
#[cfg(all(target_arch = "wasm32", feature = "ui"))]
mod web_app;
#[cfg(all(target_arch = "wasm32", feature = "ui"))]
mod web_guard;
#[cfg(all(target_arch = "wasm32", feature = "ui"))]
mod web_loading;

pub use prelude::ViewPreset;
pub use viewer::Viewer;

#[cfg(all(target_arch = "wasm32", feature = "ui"))]
pub use web_api::{
    execute_command_json, export_scene_laika, load_scene_bytes, pick_viewport_json, reload_scene,
    scene_summary_json, ui_state_json,
};
#[cfg(all(target_arch = "wasm32", feature = "ui"))]
pub use web_app::run_web;

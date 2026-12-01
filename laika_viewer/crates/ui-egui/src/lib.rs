//! L6 `laika-viewer-ui-egui`: minimal Session Viewer-style `egui`/`eframe` CAD
//! interface sharing identical Rust code between native desktop (`apps/laika-viewer`)
//! and browser WebAssembly (`laika_viewer`).

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod command_dock;
pub mod completion;
pub mod dock_popup;
pub mod fonts;
pub mod keys;
pub mod layer_actions;
pub mod layer_widgets;
pub mod layers_panel;
pub mod number_box;
pub mod picking;
pub mod state;
pub mod theme;
pub mod viewport;
pub mod workbench;

pub use fonts::install_fonts;
pub use number_box::GizmoNumberBox;
pub use state::UiState;
pub use theme::apply_theme_tokens;
pub use viewport::ViewportTarget;
pub use workbench::LaikaWorkbench;

//! L6 `laika-viewer-ui-egui`: thin, data-driven `egui`/`eframe` CAD workbench sharing
//! identical Rust code between native desktop (`apps/laika-viewer`) and browser
//! WebAssembly (`laika_viewer`).

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod box_select;
pub mod controls;
pub mod hover;
pub mod lasso;
pub mod object_drag;
pub mod panels;
pub mod picking;
pub mod state;
pub mod theme;
pub mod touch;
pub mod viewport;
pub mod workbench;

pub use state::UiState;
pub use theme::apply_theme_tokens;
pub use viewport::ViewportTarget;
pub use workbench::LaikaWorkbench;

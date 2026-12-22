//! L6 `laika-viewer-ui-egui`: minimal Session Viewer-style `egui`/`eframe` CAD
//! interface sharing identical Rust code between native desktop (`apps/laika-viewer`)
//! and browser WebAssembly (`laika_viewer`).

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod box_select;
pub mod command_dock;
pub mod completion;
pub(crate) mod completion_verbs;
pub mod controls;
pub mod dock_popup;
pub mod fonts;
pub mod gizmo_session;
pub mod hover;
pub mod keys;
pub mod lasso;
pub mod layer_actions;
pub mod layer_graph;
pub(crate) mod layer_rollup;
pub mod layer_widgets;
pub mod layers_panel;
pub mod number_box;
pub mod object_drag;
pub(crate) mod packet_cull;
pub(crate) mod panel_layout;
pub mod picking;
pub mod stage_ext;
pub mod state;
#[cfg(test)]
mod tests_array_select;
#[cfg(test)]
mod tests_panel_layout;
#[cfg(test)]
mod tests_select_drag;
pub mod theme;
pub mod touch;
mod tree_view;
pub mod viewport;
pub mod viewport_input;
pub mod viewport_sync;
pub mod web_capture;
pub mod web_io;
pub mod workbench;

pub use fonts::install_fonts;
pub use number_box::GizmoNumberBox;
pub use panel_layout::PanelLayout;
pub use stage_ext::{
    ExtraVerb, StageIntegration, entity_label_anchor_mm, paint_fallback_cad_text,
    project_mm_to_rect,
};
pub use state::UiState;
pub use theme::apply_theme_tokens;
pub use viewport::ViewportTarget;
pub use workbench::LaikaWorkbench;

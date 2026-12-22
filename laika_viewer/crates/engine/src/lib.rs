//! L5 `laika-viewer-engine`: dotted lowercase command registry (`<area>.<thing>[.<variant>]`)
//! shared identically by the `egui` UI, CLI, scripts, and MCP server (`AGENTS.md`: zero
//! dialogs in programmatic calls).
//!
//! ```rust
//! use laika_viewer_doc::Document;
//! use laika_viewer_engine::{COMMANDS, run_command_line};
//! let mut doc = Document::new();
//! let out = run_command_line(&mut doc, "solid.box 100 200 300")?;
//! assert_eq!(COMMANDS.len(), 118);
//! assert_eq!(out.created.len(), 1);
//! # Ok::<(), laika_viewer_model::Error>(())
//! ```

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod aliases;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod bench_overlay_cull;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod bench_scene2;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod bench_scene2_scenes;
pub mod canonical_laika;
pub mod commands_array;
pub mod commands_clip;
pub mod commands_curves_ext;
pub mod commands_edit;
pub mod commands_edit_ext;
pub mod commands_explode_ext;
pub mod commands_file;
pub mod commands_gumball;
pub mod commands_layers;
pub mod commands_measure_ext;
pub mod commands_nurbs;
pub mod commands_project_ext;
pub mod commands_query_ext;
pub mod commands_render;
pub mod commands_scene;
pub mod commands_solids;
pub mod commands_solids_ext;
pub mod commands_split_ext;
pub mod commands_surfaces_ext;
pub mod commands_text;
pub mod commands_view;
pub mod parse;
pub mod registry;
pub mod spec;
pub mod surfacing_ext;
#[cfg(test)]
mod tests_edit_query;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests_hostile;
#[cfg(test)]
mod tests_modeling;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests_overlay_cull;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests_scene2;

pub use canonical_laika::save_canonical_laika;
pub use parse::run_command_line;
pub use registry::{COMMANDS, find_command, matching_commands, run_by_id};
pub use spec::{CommandOutput, CommandSpec, ParamSpec};

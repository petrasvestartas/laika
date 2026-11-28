//! L5 `laika-viewer-engine`: dotted lowercase command registry (`<area>.<thing>[.<variant>]`)
//! shared identically by the `egui` UI, CLI, scripts, and MCP server (`AGENTS.md`: zero
//! dialogs in programmatic calls).
//!
//! Layer boundary (`AGENTS.md`): zero dependencies on `egui`, `eframe`, `winit`, or `rfd`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod commands_edit;
pub mod commands_nurbs;
pub mod commands_scene;
pub mod commands_solids;
pub mod commands_view;
pub mod parse;
pub mod registry;
pub mod spec;

pub use parse::run_command_line;
pub use registry::{COMMANDS, find_command, matching_commands, run_by_id};
pub use spec::{CommandOutput, CommandSpec, ParamSpec};

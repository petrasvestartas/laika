//! Serializable pure-view `UiState` (`AGENTS.md`: only pure view state lives in the UI
//! shell, and `UiState` is `serde` data so CLI and MCP can inspect and drive it).

use crate::number_box::GizmoNumberBox;
use laika_viewer_geometry::GizmoHandle;
use serde::{Deserialize, Serialize};

const MAX_HISTORY_LINES: usize = 64;

const fn shown() -> bool {
    true
}

/// Pure UI view state decoupled from `Document` geometry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UiState {
    #[serde(default = "shown")]
    pub show_toolbar: bool,
    pub show_layers_panel: bool,
    pub show_inspector_panel: bool,
    pub show_command_dock: bool,
    pub show_gizmo: bool,
    pub command_input: String,
    pub status_line: String,
    pub history: Vec<String>,
    pub active_gizmo_handle: Option<GizmoHandle>,
    #[serde(default)]
    pub hovered_gizmo_handle: Option<GizmoHandle>,
    #[serde(default)]
    pub gizmo_number_box: Option<GizmoNumberBox>,
    pub stage_deck: Option<String>,
    pub frames_rendered: u64,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            show_toolbar: true,
            show_layers_panel: true,
            show_inspector_panel: true,
            show_command_dock: true,
            show_gizmo: true,
            command_input: String::new(),
            status_line: "Ready — type a dotted command (e.g. solid.box 120 240 600)".to_owned(),
            history: Vec::new(),
            active_gizmo_handle: None,
            hovered_gizmo_handle: None,
            gizmo_number_box: None,
            stage_deck: None,
            frames_rendered: 0,
        }
    }
}

impl UiState {
    pub fn push_log(&mut self, entry: String) {
        self.status_line.clone_from(&entry);
        if self.history.len() >= MAX_HISTORY_LINES {
            self.history.remove(0);
        }
        self.history.push(entry);
    }

    /// Priority-ordered Gumball handle to highlight (`dragged` > `typing` > `hovered`).
    pub fn highlighted_gizmo_handle(&self) -> Option<GizmoHandle> {
        self.active_gizmo_handle
            .or_else(|| self.gizmo_number_box.as_ref().map(|b| b.handle))
            .or(self.hovered_gizmo_handle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_state_round_trips_through_serde_json() {
        let mut s = UiState::default();
        s.push_log("solid.box -> Created Box #1".to_owned());
        let text = serde_json::to_string(&s).unwrap();
        let back: UiState = serde_json::from_str(&text).unwrap();
        assert_eq!(s, back);
    }
}

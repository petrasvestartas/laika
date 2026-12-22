//! Serializable pure-view `UiState` (`AGENTS.md`: only pure view state lives in the UI
//! shell, and `UiState` is `serde` data so CLI and MCP can inspect and drive it).

use crate::number_box::GizmoNumberBox;
use crate::panel_layout::PanelLayout;
use laika_viewer_geometry::GizmoHandle;
use serde::{Deserialize, Serialize};

const MAX_HISTORY_LINES: usize = 64;

const fn default_true() -> bool {
    true
}

/// Pure UI view state decoupled from `Document` geometry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UiState {
    #[serde(default)]
    pub show_toolbar: bool,
    #[serde(default)]
    pub show_layers_panel: bool,
    #[serde(default)]
    pub show_inspector_panel: bool,
    #[serde(default = "default_true")]
    pub show_command_dock: bool,
    #[serde(default = "default_true")]
    pub show_gizmo: bool,
    #[serde(default)]
    pub command_expanded: bool,
    /// Sides and sizes of the `Layers` panel and the command line.
    #[serde(default)]
    pub layout: PanelLayout,
    #[serde(default)]
    pub command_input: String,
    #[serde(default)]
    pub last_command: String,
    #[serde(default)]
    pub status_line: String,
    #[serde(default)]
    pub history: Vec<String>,
    #[serde(default)]
    pub completion_visible: bool,
    #[serde(default)]
    pub completion_index: usize,
    #[serde(default)]
    pub active_gizmo_handle: Option<GizmoHandle>,
    #[serde(default)]
    pub hovered_gizmo_handle: Option<GizmoHandle>,
    #[serde(default)]
    pub gizmo_number_box: Option<GizmoNumberBox>,
    #[serde(default)]
    pub stage_deck: Option<String>,
    #[serde(default)]
    pub stage_chapter: Option<usize>,
    #[serde(default)]
    pub stage_step: Option<usize>,
    #[serde(default)]
    pub stage_theme: Option<String>,
    #[serde(default)]
    pub active_osnap: Option<String>,
    #[serde(default)]
    pub active_box_mode: Option<String>,
    /// The scene was replaced and its shapes are not ready: keep the last picture on screen.
    #[serde(default)]
    pub preparing_scene: bool,
    pub frames_rendered: u64,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            show_toolbar: false,
            show_layers_panel: false,
            show_inspector_panel: false,
            show_command_dock: true,
            show_gizmo: true,
            command_expanded: false,
            layout: PanelLayout::default(),
            command_input: String::new(),
            last_command: String::new(),
            status_line: String::new(),
            history: Vec::new(),
            completion_visible: false,
            completion_index: 0,
            active_gizmo_handle: None,
            hovered_gizmo_handle: None,
            gizmo_number_box: None,
            stage_deck: None,
            stage_chapter: None,
            stage_step: None,
            stage_theme: None,
            active_osnap: None,
            active_box_mode: None,
            preparing_scene: false,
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

    pub fn record_command(&mut self, typed: &str, message: &str) {
        self.status_line = message.to_owned();
        let entry = format!("> {typed}\n{message}");
        if self.history.len() >= MAX_HISTORY_LINES {
            self.history.remove(0);
        }
        self.history.push(entry);
    }

    /// Priority-ordered Gumball handle to highlight (`dragged` > `typing` > `hovered`).
    pub fn highlighted_gizmo_handle(&self) -> Option<GizmoHandle> {
        if self.active_gizmo_handle.is_some() {
            return self.active_gizmo_handle;
        }
        if let Some(number_box) = &self.gizmo_number_box {
            return Some(number_box.handle);
        }
        self.hovered_gizmo_handle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_state_defaults_to_minimal_canvas_and_round_trips_serde_json() {
        let mut s = UiState::default();
        assert!(!s.show_toolbar);
        assert!(!s.show_layers_panel);
        assert!(!s.show_inspector_panel);
        assert!(s.show_command_dock);
        s.push_log("Arctic On".to_owned());
        let text = serde_json::to_string(&s).unwrap();
        let back: UiState = serde_json::from_str(&text).unwrap();
        assert_eq!(s, back);
    }
}

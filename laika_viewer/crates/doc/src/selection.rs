//! Object, edge, and face `SelectionState` with hover tracking and multi-select toggle.

use laika_viewer_model::EntityId;
use serde::{Deserialize, Serialize};

/// Granularity of viewport click picking (`Object`, sharp `Edge`, or source `Face`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SelectionMode {
    #[default]
    Object,
    Edge,
    Face,
}

/// Ordered selection set (`selected.last()` is the active gizmo pivot entity).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectionState {
    pub mode: SelectionMode,
    pub selected: Vec<EntityId>,
    pub hovered: Option<EntityId>,
    pub active_sub_id: Option<u32>,
}

impl SelectionState {
    pub fn clear(&mut self) {
        self.selected.clear();
        self.active_sub_id = None;
    }

    pub fn select_single(&mut self, id: EntityId, sub_id: Option<u32>) {
        self.selected.clear();
        self.selected.push(id);
        self.active_sub_id = sub_id;
    }

    pub fn toggle(&mut self, id: EntityId) {
        if let Some(pos) = self.selected.iter().position(|&x| x == id) {
            self.selected.remove(pos);
        } else {
            self.selected.push(id);
        }
    }

    pub fn contains(&self, id: EntityId) -> bool {
        self.selected.contains(&id)
    }

    pub fn primary(&self) -> Option<EntityId> {
        self.selected.last().copied()
    }
}

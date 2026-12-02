//! Object, sub-object (`Edge`, `Face`), and `Controls` (`F10`) `SelectionState`.

pub use crate::control_net::{ControlId, ControlNet};
use laika_viewer_model::EntityId;
use serde::{Deserialize, Serialize};

/// Granularity of viewport click picking (`Object`, sharp `Edge`, source `Face`, or `Controls`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SelectionMode {
    #[default]
    Object,
    Edge,
    Face,
    Controls,
}

/// Sub-object target inside the primary selected `EntityId`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubTarget {
    Edge(u32),
    Face(u32),
    Control(ControlId),
}

/// Ordered selection set (`selected.last()` is the active gizmo/control pivot entity).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectionState {
    pub mode: SelectionMode,
    pub selected: Vec<EntityId>,
    pub hovered: Option<EntityId>,
    pub active_sub_id: Option<u32>,
    #[serde(default)]
    pub sub_target: Option<SubTarget>,
    #[serde(default)]
    pub lasso_armed: bool,
}

impl SelectionState {
    pub fn clear(&mut self) {
        self.selected.clear();
        (self.active_sub_id, self.sub_target) = (None, None);
    }

    pub fn select_single(&mut self, id: EntityId, sub_id: Option<u32>) {
        self.selected.clear();
        self.selected.push(id);
        (self.active_sub_id, self.sub_target) = (sub_id, None);
    }

    pub fn select_sub(&mut self, id: EntityId, target: SubTarget) {
        self.selected.clear();
        self.selected.push(id);
        self.active_sub_id = match target {
            SubTarget::Edge(i) | SubTarget::Face(i) => Some(i),
            SubTarget::Control(_) => None,
        };
        self.sub_target = Some(target);
    }

    pub fn toggle(&mut self, id: EntityId) {
        if let Some(pos) = self.selected.iter().position(|&x| x == id) {
            self.selected.remove(pos);
        } else {
            self.selected.push(id);
        }
        self.sub_target = None;
    }

    pub fn contains(&self, id: EntityId) -> bool {
        self.selected.contains(&id)
    }

    pub fn primary(&self) -> Option<EntityId> {
        self.selected.last().copied()
    }

    /// Step out of active lasso / sub-object / `Controls` mode, or clear object selection.
    pub fn escape(&mut self) -> bool {
        if self.lasso_armed {
            self.lasso_armed = false;
            return true;
        }
        if self.sub_target.take().is_some() || self.mode != SelectionMode::Object {
            (self.active_sub_id, self.mode) = (None, SelectionMode::Object);
            return true;
        }
        let had = !self.selected.is_empty();
        self.clear();
        had
    }
}

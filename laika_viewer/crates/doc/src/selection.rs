//! Object, sub-object (`Edge`, `Face`), and `Controls` (`F10`) `SelectionState`.

pub use crate::control_net::{ControlId, ControlNet};
use laika_viewer_model::{CopyRef, EntityId};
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
    /// Single copies of instance arrays; a whole array is selected through `selected`.
    #[serde(default)]
    pub copies: Vec<CopyRef>,
    #[serde(default)]
    pub hovered_copy: Option<CopyRef>,
}

impl SelectionState {
    pub fn clear(&mut self) {
        self.selected.clear();
        self.copies.clear();
        (self.active_sub_id, self.sub_target) = (None, None);
    }

    pub fn select_single(&mut self, id: EntityId, sub_id: Option<u32>) {
        self.clear();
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

    pub fn select_copy(&mut self, c: CopyRef) {
        self.clear();
        self.copies.push(c);
    }

    pub fn toggle_copy(&mut self, c: CopyRef) {
        if let Some(pos) = self.copies.iter().position(|&x| x == c) {
            self.copies.remove(pos);
        } else {
            self.copies.push(c);
        }
        self.sub_target = None;
    }

    /// `c` alone or its whole array is selected.
    pub fn contains_copy(&self, c: CopyRef) -> bool {
        self.copies.contains(&c) || self.selected.contains(&c.entity)
    }

    pub fn is_empty(&self) -> bool {
        self.selected.is_empty() && self.copies.is_empty()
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
        let had = !self.is_empty();
        self.clear();
        had
    }
}

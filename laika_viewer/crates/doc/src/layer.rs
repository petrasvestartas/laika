//! Hierarchical CAD `Layer` table with inherited visibility, locking, and `Rgba8` tint.

use crate::document::Document;
use laika_viewer_model::{LayerId, Rgba8, ThemeTokens};
use serde::{Deserialize, Serialize};

/// Named organizational layer inside `Document`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layer {
    pub id: LayerId,
    pub name: String,
    pub parent: Option<LayerId>,
    pub visible: bool,
    pub locked: bool,
    pub color: Rgba8,
}

impl Layer {
    pub fn default_root(tokens: &ThemeTokens) -> Self {
        Self {
            id: LayerId::DEFAULT,
            name: "Default".to_owned(),
            parent: None,
            visible: true,
            locked: false,
            color: tokens.surface_clay,
        }
    }
}

impl Document {
    pub fn create_layer(
        &mut self,
        name: impl Into<String>,
        color: Rgba8,
        parent: Option<LayerId>,
    ) -> LayerId {
        let id = LayerId(self.next_layer);
        self.next_layer += 1;
        self.layers.push(Layer {
            id,
            name: name.into(),
            parent,
            visible: true,
            locked: false,
            color,
        });
        self.bump_revision();
        id
    }

    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        self.layers.iter().find(|l| l.id == id)
    }

    pub fn layer_mut(&mut self, id: LayerId) -> Option<&mut Layer> {
        self.layers.iter_mut().find(|l| l.id == id)
    }

    pub fn is_layer_visible(&self, id: LayerId) -> bool {
        !self.any_layer_ancestor(id, |l| !l.visible)
    }

    pub fn is_layer_locked(&self, id: LayerId) -> bool {
        self.any_layer_ancestor(id, |l| l.locked)
    }

    fn any_layer_ancestor(&self, mut id: LayerId, pred: impl Fn(&Layer) -> bool) -> bool {
        for _ in 0..32 {
            let Some(layer) = self.layer(id) else {
                return false;
            };
            if pred(layer) {
                return true;
            }
            let Some(parent) = layer.parent else {
                return false;
            };
            id = parent;
        }
        false
    }
}

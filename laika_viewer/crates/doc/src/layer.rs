//! Hierarchical CAD `Layer` table with inherited visibility, locking, and `Rgba8` tint.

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

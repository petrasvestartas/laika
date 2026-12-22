//! Deterministic entity, layer, and validated `<area>.<thing>[.<variant>]` command IDs.

use crate::error::{Error, Result};
use core::fmt;
use serde::{Deserialize, Serialize};

/// Non-zero 1-based monotonic identifier for a scene object inside `Document`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EntityId(pub u64);

impl EntityId {
    /// Pack into a 1-based GPU pick slot (`0` means empty background pixel).
    pub fn to_pick_slot(self) -> u32 {
        u32::try_from(self.0).unwrap_or(u32::MAX)
    }

    pub fn from_pick_slot(slot: u32) -> Option<Self> {
        if slot == 0 {
            return None;
        }
        Some(Self(u64::from(slot)))
    }
}

/// Stable identifier for a layer node (`LayerId(0)` is the default root layer).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct LayerId(pub u32);

impl LayerId {
    pub const DEFAULT: Self = Self(0);
}

/// Validated dotted lowercase command identifier (`<area>.<thing>[.<variant>]`, `AGENTS.md`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CommandId(String);

impl CommandId {
    pub fn parse(raw: &str) -> Result<Self> {
        let segments: Vec<&str> = raw.split('.').collect();
        if segments.len() != 2 && segments.len() != 3 {
            return Err(Error::invalid(format!(
                "command id `{raw}` must match <area>.<thing>[.<variant>]"
            )));
        }
        for segment in segments {
            let mut chars = segment.chars();
            let Some(first) = chars.next() else {
                return Err(Error::invalid(format!(
                    "command id `{raw}` has an empty segment"
                )));
            };
            if !first.is_ascii_lowercase() {
                return Err(Error::invalid(format!(
                    "segment `{segment}` in `{raw}` must start with a-z"
                )));
            }
            for c in chars {
                if !c.is_ascii_lowercase() && !c.is_ascii_digit() && c != '_' {
                    return Err(Error::invalid(format!(
                        "segment `{segment}` in `{raw}` may contain only a-z, 0-9, or '_'"
                    )));
                }
            }
        }
        Ok(Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CommandId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_id_enforces_dotted_lowercase_grammar() {
        assert!(CommandId::parse("solid.box").is_ok());
        assert!(CommandId::parse("view.display_mode.arctic").is_ok());
        assert!(CommandId::parse("Box").is_err());
        assert!(CommandId::parse("Solid.Box").is_err());
        assert!(CommandId::parse("a.b.c.d").is_err());
    }
}

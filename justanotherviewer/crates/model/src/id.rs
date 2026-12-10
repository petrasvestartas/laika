//! Deterministic entity, layer, and validated `<area>.<thing>[.<variant>]` command IDs.

use crate::error::{Error, Result};
use core::fmt;
use serde::{Deserialize, Serialize};

/// Non-zero 1-based monotonic identifier for a scene object inside Document
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EntityId(pub u64); // Declaration of data

// hidden ID image:     0 0 0 0 0
//                      0 3 3 0 0     ← object 3
//                      0 3 3 7 7     ← object 7
//                      0 0 0 7 7
impl EntityId {
    // The functions that belongs Struct

    /// ID -> GPU number
    /// Pack into a 1-based GPU pick slot (`0` means empty background pixel)
    pub fn to_pick_slot(self) -> u32 {
        if self.0 > u32::MAX as u64 {
            u32::MAX // any ID bigger than u32::MAX (4,294,967,295) becomes exactly u32::MAX
        } else {
            self.0 as u32
        }
    }

    ///  GPU number -> ID
    pub fn from_pick_slot(slot: u32) -> Option<Self> {
        if slot == 0 {
            None
        } else {
            Some(Self(slot as u64)) // Convert to u32 -> wrap to EntityId -> wrap to rust some because the selection can be empty 
        }
    }
}

/// Stable identifier for a layer node ("LayerId(0)" is the default root layer)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct LayerId(pub u32);

impl LayerId {
    pub const DEFAULT: Self = Self(0);
}

/// Validated dotted lowercase command identifier (`<area>.<thing>[.<variant>]`, `AGENTS.md`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CommandId(String);

// The format is <area>.<thing> or <area>.<thing>.<variant>.
impl CommandId {
    pub fn parse(raw: &str) -> Result<Self> {
        let segs: Vec<&str> = raw.split('.').collect();

        // If the number of parts is not 2 or 3 reject it
        if !(2..=3).contains(&segs.len()) {
            return Err(Error::invalid(format!(
                "command id `{raw}` must match <area>.<thing>[.<variant>]"
            )));
        }

        for seg in segs {
            let mut chars = seg.chars();
            let Some(first) = chars.next() else {
                return Err(Error::invalid(format!(
                    "command id `{raw}` has an empty segment"
                )));
            };

            if !first.is_ascii_lowercase() {
                return Err(Error::invalid(format!(
                    "segment `{seg}` in `{raw}` must start with a-z"
                )));
            }

            if !chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
                return Err(Error::invalid(format!(
                    "segment `{seg}` in `{raw}` may contain only a-z, 0-9, or '_'"
                )));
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

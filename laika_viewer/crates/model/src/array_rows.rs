//! Packet rows of instance-array copies: tagged pick slots, `(entity, index)` copy references,
//! and `ArrayRows`, the row ranges that resolve a picked row to its array and copy.

use crate::id::EntityId;
use serde::{Deserialize, Serialize};

/// A pick slot with this bit names the packet row of an array copy instead of an `EntityId`.
pub const COPY_SLOT_TAG: u32 = 0x8000_0000;

/// Pick slot of the packet row drawing an array copy.
pub const fn copy_slot(row: u32) -> u32 {
    COPY_SLOT_TAG | row
}

/// Copy `index` of the instance array `entity`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CopyRef {
    pub entity: EntityId,
    pub index: u32,
}

/// What a pick names: a whole object (`index: None`) or one copy of an instance array.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PickTarget {
    pub entity: EntityId,
    pub index: Option<u32>,
}

impl PickTarget {
    pub fn copy(self) -> Option<CopyRef> {
        let entity = self.entity;
        self.index.map(|index| CopyRef { entity, index })
    }
}

/// Packet rows `[first_row, first_row + count)` drawing the copies of `entity`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArraySpan {
    pub entity: EntityId,
    pub first_row: u32,
    pub count: u32,
}

/// Row ranges of every array in a packet, ascending by `first_row`: `O(log arrays)` row lookup.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ArrayRows {
    spans: Vec<ArraySpan>,
}

impl ArrayRows {
    /// Append the next array's rows; spans out of row order or overlapping are refused.
    pub fn push(&mut self, entity: EntityId, first_row: u32, count: u32) -> bool {
        let after = self
            .spans
            .last()
            .is_none_or(|s| s.first_row + s.count <= first_row);
        if after && count > 0 {
            self.spans.push(ArraySpan {
                entity,
                first_row,
                count,
            });
        }
        after
    }

    pub fn spans(&self) -> &[ArraySpan] {
        &self.spans
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    pub fn copy_at(&self, row: u32) -> Option<CopyRef> {
        let i = self
            .spans
            .partition_point(|s| s.first_row <= row)
            .checked_sub(1)?;
        let s = self.spans[i];
        (row - s.first_row < s.count).then_some(CopyRef {
            entity: s.entity,
            index: row - s.first_row,
        })
    }

    pub fn span_of(&self, entity: EntityId) -> Option<ArraySpan> {
        self.spans.iter().copied().find(|s| s.entity == entity)
    }

    pub fn row_of(&self, copy: CopyRef) -> Option<u32> {
        let s = self.span_of(copy.entity)?;
        (copy.index < s.count).then_some(s.first_row + copy.index)
    }

    /// Resolve a GPU or CPU pick slot: an `EntityId`, or a tagged copy row.
    pub fn target(&self, slot: u32) -> Option<PickTarget> {
        if slot & COPY_SLOT_TAG == 0 {
            let entity = EntityId::from_pick_slot(slot)?;
            return Some(PickTarget {
                entity,
                index: None,
            });
        }
        let c = self.copy_at(slot & !COPY_SLOT_TAG)?;
        Some(PickTarget {
            entity: c.entity,
            index: Some(c.index),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_resolve_tagged_slots_to_array_copies() {
        let mut rows = ArrayRows::default();
        assert!(rows.push(EntityId(4), 10, 3) && !rows.push(EntityId(5), 11, 2));
        assert!(rows.push(EntityId(6), 20, 2));
        let t = rows.target(copy_slot(21)).unwrap();
        assert_eq!(
            t.copy(),
            Some(CopyRef {
                entity: EntityId(6),
                index: 1
            })
        );
        assert_eq!(rows.target(copy_slot(13)), None);
        assert_eq!(
            rows.target(4).map(|t| (t.entity, t.index)),
            Some((EntityId(4), None))
        );
        assert_eq!(
            rows.row_of(CopyRef {
                entity: EntityId(4),
                index: 2
            }),
            Some(12)
        );
    }
}

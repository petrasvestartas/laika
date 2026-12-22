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
        let index = self.index?;
        Some(CopyRef {
            entity: self.entity,
            index,
        })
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
        if let Some(last) = self.spans.last()
            && last.first_row + last.count > first_row
        {
            return false;
        }
        if count > 0 {
            self.spans.push(ArraySpan {
                entity,
                first_row,
                count,
            });
        }
        true
    }

    pub fn spans(&self) -> &[ArraySpan] {
        &self.spans
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    /// The copy drawn by `row`, or `None` when no array owns that row.
    pub fn copy_at(&self, row: u32) -> Option<CopyRef> {
        // Binary search: count the spans starting at or before `row`; the last of them may own it.
        let started = self.spans.partition_point(|span| span.first_row <= row);
        if started == 0 {
            return None;
        }
        let span = self.spans[started - 1];
        let index = row - span.first_row;
        if index >= span.count {
            return None;
        }
        Some(CopyRef {
            entity: span.entity,
            index,
        })
    }

    pub fn span_of(&self, entity: EntityId) -> Option<ArraySpan> {
        for span in &self.spans {
            if span.entity == entity {
                return Some(*span);
            }
        }
        None
    }

    pub fn row_of(&self, copy: CopyRef) -> Option<u32> {
        let span = self.span_of(copy.entity)?;
        if copy.index >= span.count {
            return None;
        }
        Some(span.first_row + copy.index)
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
        let row = slot & !COPY_SLOT_TAG;
        let copy = self.copy_at(row)?;
        Some(PickTarget {
            entity: copy.entity,
            index: Some(copy.index),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_resolve_tagged_slots_to_array_copies() {
        let mut rows = ArrayRows::default();
        assert!(rows.push(EntityId(4), 10, 3));
        assert!(!rows.push(EntityId(5), 11, 2));
        assert!(rows.push(EntityId(6), 20, 2));

        let picked = rows.target(copy_slot(21)).unwrap();
        assert_eq!(picked.entity, EntityId(6));
        assert_eq!(picked.index, Some(1));
        assert_eq!(rows.row_of(picked.copy().unwrap()), Some(21));

        assert_eq!(rows.target(copy_slot(9)), None);
        assert_eq!(rows.target(copy_slot(13)), None);

        let object = rows.target(4).unwrap();
        assert_eq!(object.entity, EntityId(4));
        assert_eq!(object.index, None);
    }
}

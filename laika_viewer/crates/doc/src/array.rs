//! Instance arrays on `Document`: one record whose session object is the shared geometry, placed
//! `N` times by `InstanceArray`. Copy `k` draws at `world(record) * transforms[k]` in a packet row
//! after the record rows; editing it marks that row only.

use crate::dirty::RowChange;
use crate::document::Document;
use crate::layer_rows::LayerRows;
use crate::world::mat_mul;
use laika_rs::{AABB, Geometry, Xform};
use laika_viewer_mesh::fast_geometry_bounds;
use laika_viewer_model::{
    ArrayRows, CopyRef, EntityId, Error, InstanceArray, LayerId, Result, Rgba8,
};
use std::cell::{Ref, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

/// Record kind of an instance array.
pub const INSTANCE_ARRAY_KIND: &str = "InstanceArray";

/// Arrays by record id, their cached packet rows, the copies the packet last showed selected or
/// hovered, and the layer -> rows index.
#[derive(Default)]
pub(crate) struct ArrayStore {
    pub map: BTreeMap<EntityId, Rc<InstanceArray>>,
    layout: RefCell<(LayoutKey, ArrayRows)>,
    pub shown: RefCell<(Vec<CopyRef>, Option<CopyRef>)>,
    pub layer_rows: RefCell<LayerRows>,
}

type LayoutKey = (u64, usize, usize, usize);

impl ArrayStore {
    pub fn copy_total(&self) -> usize {
        self.map.values().map(|a| a.len()).sum()
    }

    /// Index a record row appended by `register_object` before it bumps `geom_revision`.
    pub fn index_new_row(&self, doc: &Document, row: usize) {
        if let (Some(rec), Ok(mut idx)) = (doc.records.get(row), self.layer_rows.try_borrow_mut()) {
            idx.append(doc.geom_revision, row, rec.layer);
        }
    }
}

impl Document {
    pub fn instance_array(&self, id: EntityId) -> Option<&InstanceArray> {
        let array = self.arrays.map.get(&id)?;
        Some(array)
    }

    pub fn is_instance_array(&self, id: EntityId) -> bool {
        self.arrays.map.contains_key(&id)
    }

    pub fn instance_arrays(&self) -> impl Iterator<Item = (EntityId, &InstanceArray)> {
        // `&**array` goes through the `Rc` to the array itself.
        self.arrays.map.iter().map(|(&id, array)| (id, &**array))
    }

    pub(crate) fn arrays_snapshot(&self) -> BTreeMap<EntityId, Rc<InstanceArray>> {
        self.arrays.map.clone()
    }

    /// Restore an undo snapshot; `true` when any array's copy count changed.
    pub(crate) fn restore_arrays(&mut self, map: &BTreeMap<EntityId, Rc<InstanceArray>>) -> bool {
        let shape = |m: &BTreeMap<EntityId, Rc<InstanceArray>>| -> Vec<(EntityId, usize)> {
            m.iter().map(|(&id, a)| (id, a.len())).collect()
        };
        let changed = shape(&self.arrays.map) != shape(map);
        self.arrays.map.clone_from(map);
        changed
    }

    /// Drop selection entries and arrays whose record is gone (after `rebuild_record_index`).
    pub(crate) fn prune_to_records(&mut self) {
        let ids = &self.id_index;
        self.selection.selected.retain(|s| ids.contains_key(s));
        self.selection
            .copies
            .retain(|c| ids.contains_key(&c.entity));
        self.arrays.map.retain(|id, _| ids.contains_key(id));
    }

    /// Packet rows: one per record, then one per array copy.
    pub fn packet_row_count(&self) -> usize {
        self.records.len() + self.arrays.copy_total()
    }

    /// Packet rows of every array's copies, ascending by record row.
    pub fn array_rows(&self) -> Ref<'_, ArrayRows> {
        let key = (
            self.geom_revision,
            self.records.len(),
            self.arrays.map.len(),
            self.arrays.copy_total(),
        );
        if let Ok(mut slot) = self.arrays.layout.try_borrow_mut()
            && slot.0 != key
        {
            let mut order: Vec<(usize, EntityId, usize)> = (self.arrays.map.iter())
                .filter_map(|(&id, a)| Some((self.row_of(id)?, id, a.len())))
                .collect();
            order.sort_unstable();
            let (mut rows, mut next) = (ArrayRows::default(), self.records.len() as u32);
            for (_, id, n) in order {
                rows.push(id, next, n as u32);
                next += n as u32;
            }
            *slot = (key, rows);
        }
        Ref::map(self.arrays.layout.borrow(), |s| &s.1)
    }

    pub fn copy_row(&self, c: CopyRef) -> Option<usize> {
        self.array_rows().row_of(c).map(|r| r as usize)
    }

    /// Add `geo` once on `layer` and draw it at every `transforms` placement (mm, column-major).
    pub fn add_instance_array(
        &mut self,
        geo: Geometry,
        array: InstanceArray,
        name: &str,
        layer: LayerId,
    ) -> Result<EntityId> {
        array.validate()?;
        let id = self.add_geometry(geo, name, layer)?;
        if let Some(rec) = self.record_mut(id) {
            rec.kind = INSTANCE_ARRAY_KIND.to_owned();
        }
        self.arrays.map.insert(id, Rc::new(array));
        self.bump_revision();
        Ok(id)
    }

    /// Replace the copies of an existing record (a loaded archive, or a new copy count).
    pub fn set_instance_array(&mut self, id: EntityId, array: InstanceArray) -> Result<()> {
        array.validate()?;
        let rec = self.record_mut(id).ok_or_else(|| not_found(id))?;
        rec.kind = INSTANCE_ARRAY_KIND.to_owned();
        self.arrays.map.insert(id, Rc::new(array));
        self.bump_revision();
        Ok(())
    }

    /// World placement of copy `c`: the record's world transform times its copy transform.
    pub fn copy_world_xform(&self, c: CopyRef) -> Option<Xform> {
        let t = self.instance_array(c.entity)?.xform(c.index as usize)?;
        let rec = self.record(c.entity)?;
        Some(Xform::from_matrix(mat_mul(
            &self.world_xform(&rec.guid).m,
            t,
        )))
    }

    pub fn copy_world_bounds(&self, c: CopyRef) -> Option<AABB> {
        let xf = self.copy_world_xform(c)?;
        let geo = self.session.get_object(&self.record(c.entity)?.guid)?;
        let mut b = fast_geometry_bounds(geo)?;
        b.transform(&xf);
        b.is_valid().then_some(b)
    }

    fn edit_copy(
        &mut self,
        c: CopyRef,
        change: RowChange,
        f: impl FnOnce(&mut InstanceArray, usize) -> Result<()>,
    ) -> Result<()> {
        if self.is_entity_locked(c.entity) {
            return Err(Error::invalid("instance array is locked"));
        }
        let row = self.copy_row(c).ok_or_else(|| not_found(c.entity))?;
        let arr = self
            .arrays
            .map
            .get_mut(&c.entity)
            .ok_or_else(|| not_found(c.entity))?;
        f(Rc::make_mut(arr), c.index as usize)?;
        self.touch_rows(change, [row]);
        Ok(())
    }

    /// Set copy `c`'s transform relative to the array's record (mm, column-major).
    pub fn set_copy_xform(&mut self, c: CopyRef, m: [f64; 16]) -> Result<()> {
        self.edit_copy(c, RowChange::Placement, |a, k| a.set_xform(k, m))
    }

    pub fn set_copy_color(&mut self, c: CopyRef, color: Option<Rgba8>) -> Result<()> {
        self.edit_copy(c, RowChange::Colour, |a, k| a.set_color(k, color))
    }

    pub fn set_copy_visible(&mut self, c: CopyRef, visible: bool) -> Result<()> {
        self.edit_copy(c, RowChange::Visibility, |a, k| a.set_hidden(k, !visible))
    }

    /// Apply the world-space `delta` to each copy; returns how many moved.
    pub fn transform_copies(&mut self, copies: &[CopyRef], delta: &Xform) -> usize {
        let bases: Vec<(CopyRef, [f64; 16])> = (copies.iter())
            .filter_map(|&c| Some((c, *self.instance_array(c.entity)?.xform(c.index as usize)?)))
            .collect();
        self.place_copies(delta, &bases)
    }

    /// Place each copy at the world-space `delta` applied to its `base` transform (a gizmo drag
    /// from pre-drag poses); returns how many moved.
    pub fn place_copies(&mut self, delta: &Xform, bases: &[(CopyRef, [f64; 16])]) -> usize {
        let mut moved = 0;
        for (c, t) in bases {
            let Some(rec) = self.record(c.entity) else {
                continue;
            };
            let w = self.world_xform(&rec.guid);
            let Some(w_inv) = w.inverse() else {
                continue;
            };
            let next = mat_mul(&w_inv.m, &mat_mul(&delta.m, &mat_mul(&w.m, t)));
            moved += usize::from(self.set_copy_xform(*c, next).is_ok());
        }
        moved
    }
}

pub(crate) fn not_found(id: EntityId) -> Error {
    Error::not_found(format!("instance array EntityId({}) not found", id.0))
}

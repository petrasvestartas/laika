//! Convert plain copies of one geometry into an instance array, explode an array back into plain
//! copies, the shape test that decides whether two objects are copies, and the selection rows,
//! bounds and export placements of arrays.

use crate::array::not_found;
use crate::document::{Document, EntityRecord};
use crate::world::mat_mul;
use laika_rs::{AABB, Geometry, Xform};
use laika_viewer_mesh::fast_geometry_bounds;
use laika_viewer_model::{CopyRef, EntityId, Error, InstanceArray, LayerId, Result, Rgba8};
use laika_viewer_render::ScenePacket;
use std::rc::Rc;

/// Protobuf bytes of `geo` with its guid and name cleared: equal bytes mean the same shape.
fn shape_bytes(geo: &Geometry) -> Vec<u8> {
    macro_rules! dump {
        ($g:expr) => {{
            let mut c = (**$g).clone();
            c.set_guid(String::new());
            c.name.clear();
            c.pb_dumps()
        }};
    }
    match geo {
        Geometry::OBB(g) => dump!(g),
        Geometry::BRep(g) => dump!(g),
        Geometry::Element(g) => dump!(g),
        Geometry::Line(g) => dump!(g),
        Geometry::Mesh(g) => dump!(g),
        Geometry::NurbsCurve(g) => dump!(g),
        Geometry::NurbsSurface(g) => dump!(g),
        Geometry::Plane(g) => dump!(g),
        Geometry::Point(g) => dump!(g),
        Geometry::PointCloud(g) => dump!(g),
        Geometry::Polyline(g) => dump!(g),
    }
}

fn same_rc(a: &Geometry, b: &Geometry) -> bool {
    macro_rules! eq {
        ($($v:ident),*) => {
            match (a, b) {
                $((Geometry::$v(x), Geometry::$v(y)) => Rc::ptr_eq(x, y),)*
                _ => false,
            }
        };
    }
    eq!(
        OBB,
        BRep,
        Element,
        Line,
        Mesh,
        NurbsCurve,
        NurbsSurface,
        Plane,
        Point,
        PointCloud,
        Polyline
    )
}

/// Fields every copy of an array shares with the array's record.
fn shared(rec: &EntityRecord) -> impl PartialEq + use<> {
    (
        rec.layer,
        rec.locked,
        rec.edge_color,
        rec.alpha.map(f32::to_bits),
        rec.text.clone(),
    )
}

impl Document {
    /// Replace the plain copies `ids` of one geometry (same shape, layer, edge colour, alpha
    /// and lock) by one instance array keeping each copy's world placement, face colour,
    /// visibility and name. The array record is appended last and selected.
    pub fn convert_to_instance_array(&mut self, ids: &[EntityId], name: &str) -> Result<EntityId> {
        let first = ids
            .first()
            .ok_or_else(|| Error::invalid("no copies to convert"))?;
        let rec0 = self
            .record(*first)
            .cloned()
            .ok_or_else(|| not_found(*first))?;
        let geo0 = self.session.get_object(&rec0.guid).cloned();
        let geo0 = geo0.ok_or_else(|| Error::invalid("only plain objects convert to an array"))?;
        let (key, mut shape) = (shared(&rec0), None);
        let n = ids.len();
        let (mut xf, mut colors, mut hidden, mut names) = (
            Vec::with_capacity(n),
            Vec::with_capacity(n),
            Vec::with_capacity(n),
            Vec::new(),
        );
        for &id in ids {
            let rec = self.record(id).ok_or_else(|| not_found(id))?;
            let geo = self.session.get_object(&rec.guid);
            let same = geo.is_some_and(|g| {
                same_rc(g, &geo0)
                    || *shape.get_or_insert_with(|| shape_bytes(&geo0)) == shape_bytes(g)
            });
            if self.is_instance_array(id) || shared(rec) != key || !same {
                return Err(Error::invalid(format!(
                    "`{}` is not a plain copy of `{}` on the same layer",
                    rec.name, rec0.name
                )));
            }
            xf.push(self.world_xform(&rec.guid).m);
            colors.push(rec.face_color.map(|[r, g, b, a]| Rgba8::new(r, g, b, a)));
            hidden.push(!rec.visible || !geo.is_some_and(Geometry::is_visible));
            names.push(rec.name.clone());
        }
        let array = InstanceArray::new(xf)?
            .with_colors(colors)?
            .with_hidden(hidden)?
            .with_names(names)?;
        if self.delete_entities(ids) != n {
            return Err(Error::invalid("some copies are locked"));
        }
        let label = if name.is_empty() {
            format!("{} array", rec0.name)
        } else {
            name.to_owned()
        };
        let id = self.add_instance_array(geo0, array, &label, rec0.layer)?;
        if let Some(rec) = self.record_mut(id) {
            (rec.edge_color, rec.alpha, rec.text) = (rec0.edge_color, rec0.alpha, rec0.text);
        }
        self.selection.select_single(id, None);
        Ok(id)
    }

    /// Replace the instance array `id` by plain copies, appended in copy order, each at its
    /// world placement with its colour, visibility and name.
    pub fn explode_instance_array(&mut self, id: EntityId) -> Result<Vec<EntityId>> {
        let arr = self
            .arrays
            .map
            .get(&id)
            .cloned()
            .ok_or_else(|| not_found(id))?;
        let rec = self.record(id).cloned().ok_or_else(|| not_found(id))?;
        if self.is_entity_locked(id) {
            return Err(Error::invalid("instance array is locked"));
        }
        let geo = self
            .session
            .get_object(&rec.guid)
            .cloned()
            .ok_or_else(|| not_found(id))?;
        let world = self.world_xform(&rec.guid);
        let mut out = Vec::with_capacity(arr.len());
        for (k, t) in arr.transforms().iter().enumerate() {
            let name = arr
                .name(k)
                .map_or_else(|| format!("{} {k}", rec.name), str::to_owned);
            let copy = self.add_geometry(geo.clone(), &name, rec.layer)?;
            let Some(c) = self.record_mut(copy) else {
                continue;
            };
            c.kind = crate::bounds::geometry_kind_label(&geo).to_owned();
            c.visible = rec.visible && !arr.is_hidden(k);
            c.face_color = arr
                .color(k)
                .map(|c| [c.r, c.g, c.b, c.a])
                .or(rec.face_color);
            (c.edge_color, c.alpha, c.locked) = (rec.edge_color, rec.alpha, rec.locked);
            c.text.clone_from(&rec.text);
            let guid = c.guid.clone();
            let m = mat_mul(&world.m, t);
            self.session.set_xform(&guid, Xform::from_matrix(m));
            out.push(copy);
        }
        self.arrays.map.remove(&id);
        self.delete_entities(&[id]);
        self.selection.selected = out.clone();
        self.bump_revision();
        Ok(out)
    }

    /// Create an array of `copies` placements of `geo` on `layer` (plain transforms, no colours).
    pub fn add_instance_array_from(
        &mut self,
        geo: Geometry,
        copies: Vec<[f64; 16]>,
        name: &str,
        layer: LayerId,
    ) -> Result<EntityId> {
        self.add_instance_array(geo, InstanceArray::new(copies)?, name, layer)
    }

    /// Packet rows drawing the selection: records, every copy of a selected array, and each
    /// selected copy.
    pub fn selected_rows(&self, pkt: &ScenePacket) -> Vec<usize> {
        let mut rows = Vec::new();
        for &id in &self.selection.selected {
            match pkt.array_rows.span_of(id) {
                Some(s) => rows.extend(s.first_row as usize..(s.first_row + s.count) as usize),
                None => rows.extend(self.row_of(id)),
            }
        }
        for &copy in &self.selection.copies {
            if let Some(row) = pkt.array_rows.row_of(copy) {
                rows.push(row as usize);
            }
        }
        rows
    }

    /// Merge the world bounds of the shown copies of every array (`all`), or of the selected
    /// arrays and copies.
    pub(crate) fn merge_copy_bounds(&self, acc: &mut AABB, all: bool) {
        let mut copies: Vec<CopyRef> = Vec::new();
        for (&id, a) in &self.arrays.map {
            if all || self.selection.selected.contains(&id) {
                for k in 0..a.len() {
                    if !a.is_hidden(k) {
                        let index = k as u32;
                        copies.push(CopyRef { entity: id, index });
                    }
                }
            }
        }
        if !all {
            copies.extend(&self.selection.copies);
        }
        copies.sort_unstable();
        let mut placed: Option<(EntityId, Xform, AABB)> = None;
        for c in copies {
            if placed.as_ref().is_none_or(|p| p.0 != c.entity) {
                placed = None;
                if let Some(rec) = self.record(c.entity)
                    && let Some(geo) = self.session.get_object(&rec.guid)
                    && let Some(local) = fast_geometry_bounds(geo)
                {
                    placed = Some((c.entity, self.world_xform(&rec.guid), local));
                }
            }
            let (Some((_, w, local)), Some(arr)) = (&placed, self.instance_array(c.entity)) else {
                continue;
            };
            let Some(t) = arr.xform(c.index as usize) else {
                continue;
            };
            let mut b = *local;
            b.transform(&Xform::from_matrix(mat_mul(&w.m, t)));
            *acc = if acc.is_valid() {
                AABB::merge(acc, &b)
            } else {
                b
            };
        }
    }

    /// Name and world placement of every shown copy of `id`, or of the plain record itself.
    pub fn placements(&self, id: EntityId) -> Vec<(String, Xform)> {
        let Some(rec) = self.record(id) else {
            return Vec::new();
        };
        let world = self.world_xform(&rec.guid);
        let Some(arr) = self.instance_array(id) else {
            return vec![(rec.name.clone(), world)];
        };
        let mut shown = Vec::new();
        for k in 0..arr.len() {
            if !arr.is_hidden(k)
                && let Some(xform) = arr.xform(k)
            {
                let name = match arr.name(k) {
                    Some(name) => name.to_owned(),
                    None => format!("{} {k}", rec.name),
                };
                shown.push((name, Xform::from_matrix(mat_mul(&world.m, xform))));
            }
        }
        shown
    }
}

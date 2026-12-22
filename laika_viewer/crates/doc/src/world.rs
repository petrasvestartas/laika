//! Per-row world transforms cached against `Session::revision` (`WorldRows`) and `InstanceRef`
//! rows resolved to their definitions.

use crate::bounds::geometry_kind_label;
use crate::document::Document;
use laika_rs::{Geometry, InstanceRef, Session, TreeNode, Xform};
use std::cell::{Ref, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// World transform of every record row, exact while its `key` matches the document.
#[derive(Default)]
pub(crate) struct WorldRows {
    pub key: (u64, u64, usize),
    pub parent: Vec<Xform>,
    pub world: Vec<Xform>,
    pub leaf: Vec<bool>,
    pub visible: Vec<bool>,
}

/// The geometry a row draws: the object itself, or the definition an instance places.
pub fn row_geometry<'a>(session: &'a Session, guid: &str) -> Option<&'a Geometry> {
    if let Some(object) = session.get_object(guid) {
        return Some(object);
    }
    let inst = session.instance_lookup.get(guid)?;
    session.definition_lookup.get(&inst.definition_guid)
}

/// Colour an instance carries over its definition's (`InstanceRef::FLAG_COLOR`).
fn instance_rgba(session: &Session, guid: &str) -> Option<[f32; 4]> {
    let inst = session.instance_lookup.get(guid)?;
    if inst.flags & InstanceRef::FLAG_COLOR == 0 {
        return None;
    }
    let c = &inst.color;
    Some([c.r, c.g, c.b, c.a].map(|v| v.clamp(0.0, 1.0)))
}

/// Colour of an instance, else of its tree node, else of the nearest coloured ancestor.
pub(crate) fn node_rgba(session: &Session, guid: &str) -> Option<[f32; 4]> {
    if let Some(rgba) = instance_rgba(session, guid) {
        return Some(rgba);
    }
    let node = session.get_node(guid)?;
    let mut color = node.borrow().color.clone();
    if color.is_none() {
        let ancestors = node.borrow().ancestors();
        color = ancestors.iter().find_map(|a| a.borrow().color.clone());
    }
    let c = color?;
    Some([c.r, c.g, c.b, c.a].map(|v| v.clamp(0.0, 1.0)))
}

/// Guids drawn as rows: `Session::order()` objects, then instances in `objects.instances` order.
pub(crate) fn row_guids(session: &Session) -> Vec<String> {
    let mut guids = session.order();
    guids.extend(
        session
            .objects
            .instances
            .iter()
            .map(|i| i.guid().to_owned()),
    );
    guids
}

/// Kind label, stored name and kernel visibility of a row guid.
pub(crate) fn row_label<'a>(s: &'a Session, guid: &str) -> Option<(&'static str, &'a str, bool)> {
    let Some(geo) = s.get_object(guid) else {
        let i = s.instance_lookup.get(guid)?;
        return Some(("Instance", &i.name, i.flags & InstanceRef::FLAG_HIDDEN == 0));
    };
    Some((geometry_kind_label(geo), geo.name(), geo.is_visible()))
}

/// Column-major `a * b` in the kernel's summation order, without allocating an `Xform`.
pub(crate) fn mat_mul(a: &[f64; 16], b: &[f64; 16]) -> [f64; 16] {
    let mut out = [0.0; 16];
    for j in 0..4 {
        for i in 0..4 {
            let mut sum = 0.0;
            for k in 0..4 {
                sum += a[k * 4 + i] * b[j * 4 + k];
            }
            out[j * 4 + i] = sum;
        }
    }
    out
}

pub(crate) type Node = Rc<RefCell<TreeNode>>;

pub(crate) fn node_world(
    session: &Session,
    node: &Node,
    memo: &mut HashMap<usize, Xform>,
    depth: u32,
) -> Xform {
    let key = Rc::as_ptr(node) as usize;
    if let Some(xf) = memo.get(&key) {
        return xf.clone();
    }
    let n = node.borrow();
    let up = match n.parent() {
        Some(p) if depth < 64 => node_world(session, &p, memo, depth + 1),
        _ => Xform::identity(),
    };
    let world = match session.xforms.get(&n.name) {
        Some(local) => &up * local,
        None => up,
    };
    memo.insert(key, world.clone());
    world
}

impl Document {
    pub(crate) fn world_key(&self) -> (u64, u64, usize) {
        (
            self.geom_revision,
            self.session.revision,
            self.records.len(),
        )
    }

    /// Row-aligned world transforms, recomputed in one tree pass only after an untracked `Session` edit.
    pub(crate) fn world_rows(&self) -> Ref<'_, WorldRows> {
        let key = self.world_key();
        if let Ok(mut rows) = self.world_rows.try_borrow_mut()
            && rows.key != key
        {
            let mut memo: HashMap<usize, Xform> = HashMap::new();
            let n = self.records.len();
            let mut fresh = WorldRows {
                key,
                parent: Vec::with_capacity(n),
                world: Vec::with_capacity(n),
                leaf: Vec::with_capacity(n),
                visible: Vec::with_capacity(n),
            };
            for rec in &self.records {
                let node = self.session.get_node(&rec.guid);
                let parent_node = node.as_ref().and_then(|nd| nd.borrow().parent());
                let parent = match parent_node {
                    Some(p) => node_world(&self.session, &p, &mut memo, 0),
                    None => Xform::identity(),
                };
                let world = match self.session.xforms.get(&rec.guid) {
                    Some(local) => &parent * local,
                    None => parent.clone(),
                };
                let is_leaf = node.is_none_or(|nd| nd.borrow().children().is_empty());
                let row_visible = row_label(&self.session, &rec.guid).is_some_and(|l| l.2);
                let is_visible = row_visible
                    && row_geometry(&self.session, &rec.guid).is_some_and(Geometry::is_visible);
                fresh.world.push(world);
                fresh.parent.push(parent);
                fresh.leaf.push(is_leaf);
                fresh.visible.push(is_visible);
            }
            *rows = fresh;
        }
        self.world_rows.borrow()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Document, ray_pick_packet};
    use laika_rs::{BRep, Geometry, InstanceRef, Session, Xform};
    use laika_viewer_model::LayerId;
    use std::rc::Rc;

    fn assert_rows_match_kernel(doc: &Document, pkt: &laika_viewer_render::ScenePacket) {
        for (row, rec) in doc.records.iter().enumerate() {
            let m = doc.session.world_xform(&rec.guid).m;
            assert_eq!(
                pkt.world_translations_mm[row],
                [m[12], m[13], m[14]],
                "{}",
                rec.name
            );
        }
    }

    #[test]
    fn session_instances_draw_one_cached_batch_at_their_world_placement_and_pick() {
        let mut s = Session::new("instances");
        let def = BRep::create_box(100.0, 100.0, 100.0);
        let def = s.add_definition(Geometry::BRep(Rc::new(def)));
        let group = s.add_group("Rack");
        s.set_xform("Rack", Xform::translation(0.0, 500.0, 0.0));
        for (x, parent) in [(0.0, None), (1_000.0, Some(&group))] {
            let (inst, at) = (
                InstanceRef::new(&def, Xform::identity()),
                Xform::translation(x, 0.0, 0.0),
            );
            s.add_instance(inst, at, parent).unwrap();
        }
        let mut doc = Document::new();
        doc.load_session(s, LayerId::DEFAULT);
        assert_eq!(doc.records.len(), 2);
        assert!(
            doc.records
                .iter()
                .all(|r| r.kind == "Instance" && r.visible)
        );
        let (mut pkt, bounds, _) = doc.build_scene_packet().unwrap();
        assert_eq!(doc.batch_cache.borrow().batch_count(), 1);
        assert_eq!(pkt.world_translations_mm[1], [1_000.0, 500.0, 0.0]);
        let hidden = laika_viewer_mesh::FLAG_HIDDEN;
        assert!(bounds.is_valid() && pkt.instances.iter().all(|i| i.flags & hidden == 0));
        assert_rows_match_kernel(&doc, &pkt);
        let hit = ray_pick_packet(&doc, &pkt, [1_000.0, 500.0, 1_000.0], [0.0, 0.0, -1.0], 1.0);
        assert_eq!(hit, Some(doc.records[1].id));
        let id = doc.records[1].id;
        doc.transform_entities(&[id], &Xform::translation(0.0, 0.0, 250.0));
        assert!(doc.refresh_packet_instances(&mut pkt));
        assert_eq!(pkt.world_translations_mm[1], [1_000.0, 500.0, 250.0]);
        assert_rows_match_kernel(&doc, &pkt);
    }

    #[test]
    fn previews_keep_world_rows_exact_and_copies_share_one_batch() {
        let mut doc = Document::new();
        let id = doc.add_brep(BRep::create_box(10.0, 10.0, 10.0), "box");
        let src = doc
            .session
            .get_object(&doc.records[0].guid)
            .cloned()
            .unwrap();
        for i in 1..4 {
            let src = src.clone();
            let copy = doc.add_geometry(src, "copy", LayerId::DEFAULT).unwrap();
            doc.transform_entities(&[copy], &Xform::translation(f64::from(i) * 20.0, 0.0, 0.0));
        }
        let (mut pkt, _, _) = doc.build_scene_packet().unwrap();
        assert_eq!(doc.batch_cache.borrow().batch_count(), 1);
        let base = doc.session.xform(&doc.records[0].guid);
        doc.place_xforms(
            &Xform::translation(0.0, 7.0, 0.0),
            [(id.unwrap(), &base)],
            false,
        );
        assert!(doc.refresh_packet_instances(&mut pkt));
        assert_eq!(pkt.world_translations_mm[0], [0.0, 7.0, 0.0]);
        assert_rows_match_kernel(&doc, &pkt);
        let guid = doc.records[2].guid.clone();
        doc.session
            .set_xform(&guid, Xform::translation(0.0, 0.0, 9.0));
        assert!(doc.refresh_packet_instances(&mut pkt));
        assert_rows_match_kernel(&doc, &pkt);
    }
}

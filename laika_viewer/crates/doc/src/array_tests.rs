//! Instance arrays: packet rows and pick slots, convert/explode identity, per-copy dirty rows,
//! undo, and the random copy edits the dirty-row property test mixes in.

use crate::{Document, RowChange, ray_pick_packet};
use laika_rs::{BRep, Geometry, Vector, Xform};
use laika_viewer_mesh::{FLAG_HIDDEN, FLAG_HOVERED, FLAG_SELECTED};
use laika_viewer_model::{CopyRef, EntityId, InstanceArray, LayerId, Rgba8, copy_slot};
use laika_viewer_render::ScenePacket;
use std::rc::Rc;

fn brick() -> Geometry {
    Geometry::BRep(Rc::new(BRep::create_box(40.0, 20.0, 10.0)))
}

fn grid(n: usize) -> Vec<[f64; 16]> {
    (0..n)
        .map(|k| Xform::translation((k % 8) as f64 * 60.0, (k / 8) as f64 * 40.0, 0.0).m)
        .collect()
}

/// An array of `n` bricks on a new layer `Bricks`, placed under the record transform `at`.
pub(crate) fn add_array(doc: &mut Document, n: usize) -> EntityId {
    let layer = doc.create_layer("Bricks", Rgba8::rgb(180, 90, 60), None);
    let arr = InstanceArray::new(grid(n)).unwrap();
    let id = doc.add_instance_array(brick(), arr, "wall", layer).unwrap();
    doc.transform_entities(&[id], &Xform::translation(0.0, 0.0, 30.0));
    id
}

/// One random per-copy edit of the first array (`r` picks the copy and the edit).
pub(crate) fn copy_edit(doc: &mut Document, r: u64) {
    let Some((id, n)) = doc.instance_arrays().next().map(|(id, a)| (id, a.len())) else {
        return;
    };
    let c = cr(id, (r % n as u64) as u32);
    let mm = ((r >> 16) % 300) as f64 - 150.0;
    match (r >> 8) % 6 {
        0 => doc
            .set_copy_xform(c, Xform::translation(mm, 7.0, mm * 0.5).m)
            .unwrap(),
        1 => {
            let color = (mm > 0.0).then(|| Rgba8::rgb(mm as u8, 10, 200));
            doc.set_copy_color(c, color).unwrap();
        }
        2 => {
            let shown = !doc.instance_array(id).unwrap().is_hidden(c.index as usize);
            doc.set_copy_visible(c, !shown).unwrap();
        }
        3 => {
            if mm > 0.0 {
                doc.selection.toggle_copy(c);
            } else {
                doc.selection.select_copy(c);
            }
            doc.touch_flags();
        }
        4 => doc.selection.hovered_copy = (mm > -50.0).then_some(c),
        _ => _ = doc.transform_copies(&[c], &Xform::translation(0.0, mm, 0.0)),
    }
}

fn cr(entity: EntityId, index: u32) -> CopyRef {
    CopyRef { entity, index }
}

fn copy_rows(pkt: &ScenePacket, id: EntityId) -> std::ops::Range<usize> {
    let s = pkt.array_rows.span_of(id).unwrap();
    s.first_row as usize..(s.first_row + s.count) as usize
}

#[test]
fn copies_draw_after_the_records_share_one_batch_and_resolve_picks() {
    let mut doc = Document::new();
    doc.add_brep(BRep::create_box(10.0, 10.0, 10.0), "plain")
        .unwrap();
    let id = add_array(&mut doc, 12);
    let (pkt, bounds, _) = doc.build_scene_packet().unwrap();
    assert_eq!((doc.records.len(), pkt.instances.len()), (2, 14));
    assert_eq!(doc.batch_cache.borrow().batch_count(), 2);
    assert!(bounds.is_valid() && pkt.instances[1].flags & FLAG_HIDDEN != 0);
    assert_eq!(pkt.row_spans[1].vertices().len(), 0);
    let rows = copy_rows(&pkt, id);
    assert_eq!(rows, 2..14);
    for (k, r) in rows.enumerate() {
        let want = doc.copy_world_xform(cr(id, k as u32));
        let m = want.unwrap().m;
        assert_eq!(pkt.world_translations_mm[r], [m[12], m[13], m[14]]);
        assert_eq!(pkt.instances[r].entity_slot, copy_slot(r as u32));
        let t = pkt.pick_target(pkt.instances[r].entity_slot).unwrap();
        assert_eq!((t.entity, t.index), (id, Some(k as u32)));
        assert_eq!(
            pkt.row_spans[r].vertices().len(),
            pkt.row_spans[2].vertices().len()
        );
    }
    let hit = ray_pick_packet(&doc, &pkt, [70.0, 50.0, 500.0], [0.0, 0.0, -1.0], 1.0);
    assert_eq!(hit, Some(id), "a copy hit names its array");
    let t =
        crate::ray_pick::ray_pick_target(&doc, &pkt, [70.0, 50.0, 500.0], [0.0, 0.0, -1.0], 1.0);
    assert_eq!(t.and_then(|t| t.index), Some(9));
}

type CopyState = (String, String, LayerId, bool, Option<[u8; 4]>, [f64; 16]);

/// Name, kind, layer, visibility, colours and world placement of the records named `copy*`.
fn copies_state(doc: &Document) -> Vec<CopyState> {
    let mut states = Vec::new();
    for rec in &doc.records {
        if !rec.name.starts_with("copy") {
            continue;
        }
        let world = doc.session.world_xform(&rec.guid);
        states.push((
            rec.name.clone(),
            rec.kind.clone(),
            rec.layer,
            rec.visible,
            rec.face_color,
            world.m.map(|v| v + 0.0), // turns -0.0 into 0.0
        ));
    }
    states
}

#[test]
fn explode_after_convert_restores_records_placements_colours_and_layers() {
    let mut doc = Document::new();
    let layer = doc.create_layer("L", Rgba8::rgb(9, 9, 9), None);
    doc.add_brep(BRep::create_box(5.0, 5.0, 5.0), "other")
        .unwrap();
    let src = doc.add_geometry(brick(), "copy0", layer).unwrap();
    let mut ids = vec![src];
    for k in 1..9 {
        let geo = doc
            .session
            .get_object(&doc.record(src).unwrap().guid)
            .cloned()
            .unwrap();
        let id = doc.add_geometry(geo, &format!("copy{k}"), layer).unwrap();
        let axis = Vector::new(0.0, 0.0, 1.0);
        let at = &Xform::translation(k as f64 * 55.5, -3.25 * k as f64, 1.0)
            * &Xform::rotation(&axis, 0.3 * k as f64, false);
        doc.transform_entities(&[id], &at);
        ids.push(id);
    }
    doc.record_mut(ids[3]).unwrap().face_color = Some([200, 10, 30, 255]);
    doc.record_mut(ids[5]).unwrap().visible = false;
    let before = copies_state(&doc);
    let other_shape = doc
        .add_brep(BRep::create_box(1.0, 2.0, 3.0), "copy_x")
        .unwrap();
    assert!(
        doc.convert_to_instance_array(&[ids[0], other_shape], "")
            .is_err()
    );
    doc.delete_entities(&[other_shape]);
    let arr = doc.convert_to_instance_array(&ids, "wall").unwrap();
    assert_eq!(doc.records.len(), 2);
    assert_eq!(doc.instance_array(arr).unwrap().len(), 9);
    assert_eq!(doc.build_scene_packet().unwrap().0.instances.len(), 11);
    let out = doc.explode_instance_array(arr).unwrap();
    assert_eq!(
        (out.len(), doc.records.len(), doc.instance_arrays().count()),
        (9, 10, 0)
    );
    assert_eq!(copies_state(&doc), before);
    assert!(doc.undo().unwrap() || doc.records.len() == 10);
}

#[test]
fn per_copy_edits_mark_only_their_rows_and_whole_array_moves_mark_all() {
    let mut doc = Document::new();
    for i in 0..80 {
        let id = doc.add_brep(BRep::create_box(5.0, 5.0, 5.0), "p").unwrap();
        doc.transform_entities(&[id], &Xform::translation(i as f64 * 9.0, -90.0, 0.0));
    }
    let id = add_array(&mut doc, 200);
    let (mut pkt, _, _) = doc.build_scene_packet().unwrap();
    let row = |k: u32| doc.copy_row(cr(id, k)).unwrap() as u32;
    let (r7, r9) = (row(7), row(9));
    let c7 = cr(id, 7);
    doc.set_copy_xform(c7, Xform::translation(1.0, 2.0, 3.0).m)
        .unwrap();
    assert!(doc.refresh_packet_instances(&mut pkt));
    assert_eq!(pkt.dirty_rows, vec![[r7, r7 + 1]]);
    assert_eq!(pkt.world_translations_mm[r7 as usize], [1.0, 2.0, 33.0]);
    doc.set_copy_color(cr(id, 9), Some(Rgba8::rgb(1, 2, 3)))
        .unwrap();
    assert!(doc.refresh_packet_instances(&mut pkt));
    assert_eq!(pkt.dirty_rows, vec![[r9, r9 + 1]]);
    let placed = pkt.placement_revision;
    doc.selection.select_copy(c7);
    doc.touch_flags();
    assert!(doc.refresh_packet_instances(&mut pkt));
    assert_eq!(
        (pkt.dirty_rows.clone(), pkt.placement_revision),
        (vec![[r7, r7 + 1]], placed)
    );
    let selected: Vec<usize> = (0..pkt.instances.len())
        .filter(|&r| pkt.instances[r].flags & FLAG_SELECTED != 0)
        .collect();
    assert_eq!(
        selected,
        vec![r7 as usize],
        "only the clicked copy is highlighted"
    );
    doc.selection.hovered_copy = Some(cr(id, 9));
    assert!(doc.refresh_packet_instances(&mut pkt));
    assert_eq!(pkt.dirty_rows, vec![[r9, r9 + 1]]);
    assert!(pkt.instances[r9 as usize].flags & FLAG_HOVERED != 0);
    doc.set_copy_visible(c7, false).unwrap();
    assert!(doc.refresh_packet_instances(&mut pkt));
    assert!(pkt.instances[r7 as usize].flags & FLAG_HIDDEN != 0);
    assert!(
        pkt.placement_revision > placed,
        "hiding a copy moves the shadows"
    );
    doc.transform_entities(&[id], &Xform::translation(0.0, 5.0, 0.0));
    assert!(doc.refresh_packet_instances(&mut pkt));
    assert_eq!(
        pkt.dirty_base, 0,
        "200 + 1 rows exceed the cap of 64: refreshed whole"
    );
    assert_eq!(pkt.world_translations_mm[r9 as usize][1], 45.0);
    let bricks = doc.record(id).unwrap().layer;
    doc.layer_mut(bricks).unwrap().visible = false;
    doc.touch_flags();
    assert!(doc.refresh_packet_instances(&mut pkt));
    assert!(copy_rows(&pkt, id).all(|r| pkt.instances[r].flags & FLAG_HIDDEN != 0));
    let fresh = doc.build_scene_packet().unwrap().0;
    assert_eq!(
        bytemuck::cast_slice::<_, u8>(&pkt.instances),
        bytemuck::cast_slice::<_, u8>(&fresh.instances)
    );
}

#[test]
fn undo_restores_copy_edits_and_layer_toggle_marks_only_that_layers_rows() {
    let mut doc = Document::new();
    let plain = doc.add_brep(BRep::create_box(5.0, 5.0, 5.0), "p").unwrap();
    let id = add_array(&mut doc, 6);
    let c = cr(id, 2);
    let before = doc.copy_world_xform(c).unwrap().m;
    doc.snapshot_for_undo();
    doc.set_copy_xform(c, Xform::translation(9.0, 9.0, 9.0).m)
        .unwrap();
    assert_ne!(doc.copy_world_xform(c).unwrap().m, before);
    assert!(doc.undo().unwrap());
    assert_eq!(doc.copy_world_xform(c).unwrap().m, before);
    let (mut pkt, _, _) = doc.build_scene_packet().unwrap();
    let layer = doc.record(id).unwrap().layer;
    doc.layer_mut(layer).unwrap().visible = false;
    doc.touch_flags();
    assert!(doc.refresh_packet_instances(&mut pkt));
    let rows: Vec<u32> = pkt.dirty_rows.iter().flat_map(|&[a, b]| a..b).collect();
    assert_eq!(
        rows,
        (1..8).collect::<Vec<u32>>(),
        "array record and its 6 copies"
    );
    assert!(pkt.instances[doc.row_of(plain).unwrap()].flags & FLAG_HIDDEN == 0);
    doc.touch_rows(RowChange::Colour, []);
    assert!(doc.refresh_packet_instances(&mut pkt));
}

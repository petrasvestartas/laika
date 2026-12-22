//! Dirty-row refresh against a from-scratch rebuild: seeded random edits through the session
//! hierarchy, undo/redo and untracked edits, the full-refresh threshold and placement revisions.

use crate::world::{Node, WorldRows};
use crate::{Document, RowChange};
use laika_rs::{BRep, Geometry, InstanceRef, Session, Xform};
use laika_viewer_model::{EntityId, LayerId, Rgba8};
use laika_viewer_render::ScenePacket;
use std::rc::Rc;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn mm(&mut self) -> f64 {
        self.below(400) as f64 - 200.0
    }
}

/// `24` instances under two nested groups, `boxes` plain solids on layer `A`, one translucent.
fn scene(boxes: usize) -> (Document, [Node; 2]) {
    let mut s = Session::new("rows");
    let def = s.add_definition(Geometry::BRep(Rc::new(BRep::create_box(40.0, 40.0, 40.0))));
    let rack = s.add_group("Rack");
    s.set_xform("Rack", Xform::translation(0.0, 500.0, 0.0));
    let shelf = s.add_group_with("Shelf", Some(&rack));
    s.set_xform("Shelf", Xform::translation(0.0, 0.0, 100.0));
    for i in 0..24 {
        let parent = [None, Some(&rack), Some(&shelf)][i % 3];
        let at = Xform::translation(i as f64 * 60.0, 0.0, 0.0);
        s.add_instance(InstanceRef::new(&def, Xform::identity()), at, parent)
            .unwrap();
    }
    let mut doc = Document::new();
    doc.load_session(s, LayerId::DEFAULT);
    doc.active_layer = doc.create_layer("A", Rgba8::rgb(90, 140, 200), None);
    for i in 0..boxes {
        let id = doc
            .add_brep(BRep::create_box(30.0, 30.0, 30.0 + i as f64), "b")
            .unwrap();
        let at = Xform::translation(i as f64 * 50.0, -300.0, (i % 5) as f64 * 20.0);
        doc.transform_entities(&[id], &at);
    }
    if let Some(last) = doc.records.last_mut() {
        last.alpha = Some(0.5);
    }
    doc.bump_revision();
    (doc, [rack, shelf])
}

/// A rebuild that recomputes every world transform, with the solid bounds reduced row by row.
fn rebuilt(doc: &Document) -> ScenePacket {
    *doc.world_rows.borrow_mut() = WorldRows::default();
    let (mut pkt, _, _) = doc.build_scene_packet().unwrap();
    pkt.solid_blocks = Default::default();
    pkt
}

fn row_bytes(p: &ScenePacket, r: usize) -> (&[u8], [f64; 3]) {
    (
        bytemuck::bytes_of(&p.instances[r]),
        p.world_translations_mm[r],
    )
}

fn random_edit(doc: &mut Document, rng: &mut Rng, groups: &[Node; 2]) {
    let n = doc.records.len();
    let id = doc.records[rng.below(n)].id;
    match rng.below(14) {
        0 => {
            let mut ids: Vec<(EntityId, Xform)> = Vec::new();
            for _ in 0..1 + rng.below(3) {
                let rec = &doc.records[rng.below(n)];
                ids.push((rec.id, doc.session.xform(&rec.guid)));
            }
            let d = Xform::translation(rng.mm(), rng.mm(), rng.mm());
            doc.place_xforms(&d, ids.iter().map(|(i, x)| (*i, x)), rng.below(2) == 0);
        }
        1 => {
            doc.snapshot_for_undo();
            doc.transform_entities(&[id], &Xform::translation(rng.mm(), 0.0, rng.mm()));
        }
        2 => {
            let rec = doc.record_mut(id).unwrap();
            rec.visible = !rec.visible;
            doc.touch_entities(RowChange::Visibility, &[id]);
        }
        3 => {
            let layer = doc.layers[rng.below(doc.layers.len())].id;
            let l = doc.layer_mut(layer).unwrap();
            l.visible = !l.visible;
            doc.touch_flags();
        }
        4 => {
            match rng.below(3) {
                0 => doc.selection.toggle(id),
                1 => doc.selection.select_single(id, None),
                _ => doc.selection.clear(),
            }
            doc.touch_flags();
        }
        5 => doc.selection.hovered = (rng.below(3) > 0).then_some(id),
        6 => {
            let c = (rng.below(3) > 0).then(|| [rng.below(255) as u8, 40, 90, 255]);
            let (rec, edge) = (doc.record_mut(id).unwrap(), rng.below(2) == 0);
            *(if edge {
                &mut rec.edge_color
            } else {
                &mut rec.face_color
            }) = c;
            doc.touch_entities(RowChange::Colour, &[id]);
        }
        7 => {
            let at = Xform::translation(rng.mm(), rng.mm(), 0.0).m;
            doc.place_node_xform(&groups[rng.below(2)], at, rng.below(2) == 0);
        }
        8 => _ = doc.undo().unwrap(),
        12 | 13 => crate::array_tests::copy_edit(doc, rng.next()),
        9 => _ = doc.redo().unwrap(),
        10 => {
            let guid = doc.record(id).unwrap().guid.clone();
            doc.session
                .set_xform(&guid, Xform::translation(rng.mm(), 7.0, 0.0));
        }
        _ => {
            doc.record_mut(id).unwrap().edge_color = Some([200, 10, 10, 255]);
            doc.bump_instance_revision();
        }
    }
}

#[test]
fn random_edits_refresh_to_the_same_rows_as_a_rebuild() {
    for seed in [1_u64, 7, 2026] {
        let (mut doc, groups) = scene(12);
        crate::array_tests::add_array(&mut doc, 40);
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let (mut pkt, _, _) = doc.build_scene_packet().unwrap();
        let (mut incremental, mut rebuilds) = (0, 0);
        for step in 0..400 {
            random_edit(&mut doc, &mut rng, &groups);
            let before = pkt.clone();
            if pkt.geom_revision != doc.geom_revision {
                pkt = doc.build_scene_packet().unwrap().0;
            } else if !doc.refresh_packet_instances(&mut pkt) {
                (pkt, rebuilds) = (doc.build_scene_packet().unwrap().0, rebuilds + 1);
            } else if pkt.dirty_base != 0 {
                incremental += 1;
                let inside = |r: usize| {
                    let r = r as u32;
                    pkt.dirty_rows.iter().any(|&[a, b]| a <= r && r < b)
                };
                for r in 0..pkt.instances.len() {
                    let moved = row_bytes(&before, r) != row_bytes(&pkt, r);
                    assert!(
                        !moved || inside(r),
                        "seed {seed} step {step}: row {r} not uploaded"
                    );
                }
            }
            let fresh = rebuilt(&doc);
            for r in 0..fresh.instances.len() {
                assert_eq!(
                    row_bytes(&pkt, r),
                    row_bytes(&fresh, r),
                    "seed {seed} step {step} row {r}"
                );
            }
            assert_eq!(
                pkt.solid_bounds(),
                fresh.solid_bounds(),
                "seed {seed} step {step}"
            );
            if pkt.dirty_base != 0 {
                let z = fresh.solid_bounds().map(|(lo, _)| lo[2]);
                assert_eq!(pkt.solid_min_z_mm, z, "seed {seed} step {step}");
            }
        }
        assert!(
            incremental > 200,
            "seed {seed}: {incremental} incremental refreshes"
        );
        assert!(
            rebuilds > 0,
            "seed {seed}: the translucent row never forced a rebuild"
        );
    }
}

#[test]
fn group_move_marks_only_its_subtree_and_keeps_world_rows_exact() {
    let (mut doc, [rack, _]) = scene(4);
    let (mut pkt, _, _) = doc.build_scene_packet().unwrap();
    let key = doc.world_rows.borrow().key;
    doc.place_node_xform(&rack, Xform::translation(0.0, 900.0, 0.0).m, false);
    assert_ne!(doc.world_rows.borrow().key, key);
    assert_eq!(
        doc.world_rows.borrow().key,
        doc.world_key(),
        "cache stays exact"
    );
    assert!(doc.refresh_packet_instances(&mut pkt));
    let covered: u32 = pkt.dirty_rows.iter().map(|[a, b]| b - a).sum();
    assert!(pkt.dirty_base != 0 && covered < 24, "{:?}", pkt.dirty_rows);
    let fresh = rebuilt(&doc);
    assert_eq!(pkt.world_translations_mm, fresh.world_translations_mm);
    assert_eq!(pkt.world_translations_mm[1][1], 900.0);
}

#[test]
fn more_dirty_rows_than_the_cap_refresh_the_whole_packet() {
    let (mut doc, _) = scene(400);
    let n = doc.records.len();
    let cap = crate::dirty::dirty_row_cap(n);
    let (mut pkt, _, _) = doc.build_scene_packet().unwrap();
    doc.touch_rows(RowChange::Colour, 0..cap);
    assert!(doc.refresh_packet_instances(&mut pkt));
    assert_eq!(
        pkt.dirty_base,
        pkt.revision - 1,
        "exactly the cap stays incremental"
    );
    doc.touch_rows(RowChange::Colour, 0..cap + 1);
    assert!(doc.refresh_packet_instances(&mut pkt));
    assert_eq!((pkt.dirty_base, pkt.dirty_rows.len()), (0, 0));
    let ids: Vec<EntityId> = doc.records.iter().map(|r| r.id).collect();
    doc.selection.selected = ids;
    doc.touch_flags();
    assert!(doc.refresh_packet_instances(&mut pkt));
    assert_eq!(pkt.dirty_base, 0, "selecting every row is refreshed whole");
}

#[test]
fn selection_and_colour_keep_the_placement_revision_and_moves_bump_it() {
    let (mut doc, _) = scene(6);
    let (mut pkt, _, _) = doc.build_scene_packet().unwrap();
    let placed = pkt.placement_revision;
    let id = doc.records[3].id;
    doc.selection.select_single(id, None);
    doc.touch_flags();
    assert!(doc.refresh_packet_instances(&mut pkt));
    doc.record_mut(id).unwrap().face_color = Some([1, 2, 3, 255]);
    doc.touch_entities(RowChange::Colour, &[id]);
    assert!(doc.refresh_packet_instances(&mut pkt));
    assert_eq!(pkt.placement_revision, placed);
    assert_eq!(pkt.dirty_rows, vec![[3, 4]]);
    doc.transform_entities(&[id], &Xform::translation(5.0, 0.0, 0.0));
    assert!(doc.refresh_packet_instances(&mut pkt));
    assert_eq!(pkt.placement_revision, doc.revision);
    doc.layers[0].visible = false;
    doc.touch_flags();
    let before = pkt.placement_revision;
    assert!(doc.refresh_packet_instances(&mut pkt));
    assert!(pkt.placement_revision > before, "a layer lamp hides rows");
}

//! Instance-array copies in the viewport: click and double-click picks, Window selection of one
//! copy, and a Gumball drag that moves only the selected copy.

use crate::box_select::{BoxMode, select_entities_in_box};
use crate::controls::{apply_click_pick, apply_selection_set};
use crate::gizmo_session::GizmoDragSession;
use eframe::egui;
use laika_viewer_doc::Document;
use laika_viewer_engine::run_by_id;
use laika_viewer_geometry::{GizmoAxis, GizmoHandle, StandardView, project_anchored_pixels};
use laika_viewer_model::{CopyRef, EntityId, PickTarget};
use laika_viewer_render::{PickFilter, PickHit};
use serde_json::json;

fn grid() -> (Document, EntityId) {
    let mut doc = Document::new();
    let src = run_by_id(
        &mut doc,
        "solid.box",
        &json!({ "dx": 40, "dy": 40, "dz": 10 }),
    );
    let src = src.unwrap().created[0];
    let p = json!({ "id": src.0, "grid": [3, 1, 1], "spacing": [300, 0, 0] });
    let arr = run_by_id(&mut doc, "array.create", &p).unwrap().created[0];
    doc.selection.select_single(src, None);
    run_by_id(&mut doc, "transform.delete", &json!({})).unwrap();
    doc.camera.set_standard_view(StandardView::Top);
    doc.camera.orthographic = true;
    run_by_id(&mut doc, "view.fit", &json!({})).unwrap();
    (doc, arr)
}

fn hit(entity: EntityId, index: Option<u32>) -> Option<PickHit> {
    let (sub_id, distance_px_sq, is_edge) = (0, 0, false);
    Some(PickHit {
        entity,
        sub_id,
        distance_px_sq,
        is_edge,
        index,
    })
}

#[test]
fn click_selects_one_copy_shift_adds_and_a_copy_free_hit_selects_the_array() {
    let (mut doc, arr) = grid();
    let vp = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
    let any = PickFilter::Any;
    apply_click_pick(&mut doc, vp, None, hit(arr, Some(1)), any, false, false);
    let c = |index| CopyRef { entity: arr, index };
    assert_eq!(
        (doc.selection.copies.clone(), doc.selection.selected.len()),
        (vec![c(1)], 0)
    );
    apply_click_pick(&mut doc, vp, None, hit(arr, Some(2)), any, true, false);
    assert_eq!(doc.selection.copies, vec![c(1), c(2)]);
    apply_click_pick(&mut doc, vp, None, hit(arr, Some(2)), any, true, false);
    assert_eq!(doc.selection.copies, vec![c(1)]);
    apply_click_pick(&mut doc, vp, None, hit(arr, None), any, false, false);
    assert_eq!(
        (doc.selection.selected.clone(), doc.selection.copies.len()),
        (vec![arr], 0)
    );
    let both = [
        PickTarget {
            entity: arr,
            index: Some(0),
        },
        PickTarget {
            entity: arr,
            index: None,
        },
    ];
    assert_eq!(
        apply_selection_set(&mut doc.selection, &both, false, false),
        2
    );
    assert_eq!(
        apply_selection_set(&mut doc.selection, &both[..1], false, true),
        1
    );
}

#[test]
fn window_around_one_copy_selects_that_copy_and_its_drag_moves_only_it() {
    let (mut doc, arr) = grid();
    let (pkt, _, _) = doc.build_scene_packet().unwrap();
    let vp = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
    let anchor = doc.camera.target_mm();
    let mvp = doc.camera.view_proj_anchored(800.0 / 600.0, anchor);
    for index in 0..3 {
        let c = CopyRef { entity: arr, index };
        let b = doc.copy_world_bounds(c).unwrap();
        let mid = [b.cx, b.cy, b.cz];
        let s = project_anchored_pixels(mid, anchor, &mvp, 800.0, 600.0).unwrap();
        let at = egui::pos2(s[0] as f32, s[1] as f32);
        let r = egui::Rect::from_center_size(at, egui::vec2(90.0, 90.0));
        let found = select_entities_in_box(&doc, &pkt, vp, r, BoxMode::Window);
        assert_eq!(
            found,
            vec![PickTarget {
                entity: arr,
                index: Some(index)
            }]
        );
    }
    doc.selection.select_copy(CopyRef {
        entity: arr,
        index: 1,
    });
    let g = doc.active_gizmo_with_packet(&pkt).unwrap();
    let before = [0, 2].map(|k| {
        doc.copy_world_xform(CopyRef {
            entity: arr,
            index: k,
        })
    });
    let (x0, dn, tx) = (
        g.origin_mm[0],
        [0.0, 0.0, -1.0],
        GizmoHandle::Translate(GizmoAxis::X),
    );
    let ray = |x: f64| ([x, g.origin_mm[1], 500.0], dn);
    let mut s = GizmoDragSession::begin(&doc, &g, tx, ray(x0), 600.0).unwrap();
    assert!(s.update(&mut doc, ray(x0 + 55.0), false));
    s.finish(&mut doc);
    let moved = doc
        .copy_world_xform(CopyRef {
            entity: arr,
            index: 1,
        })
        .unwrap();
    assert!((moved.m[12] - 355.0).abs() < 1e-6, "{}", moved.m[12]);
    let after = [0, 2].map(|k| {
        doc.copy_world_xform(CopyRef {
            entity: arr,
            index: k,
        })
    });
    assert_eq!(before.map(|x| x.unwrap().m), after.map(|x| x.unwrap().m));
    assert!(doc.undo().unwrap());
    let back = doc
        .copy_world_xform(CopyRef {
            entity: arr,
            index: 1,
        })
        .unwrap();
    assert!((back.m[12] - 300.0).abs() < 1e-6);
}

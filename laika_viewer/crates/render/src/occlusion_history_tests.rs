use crate::device::{DisplayStyle, RenderDevice};
use crate::occlusion_tests::{Frames, boxes, drawn, front, opts, phase1, wall_and_crowd};
use crate::packet::ScenePacket;
use laika_viewer_geometry::OrbitCamera;

#[test]
fn disocclusion_after_a_pan_is_drawn_on_the_first_frame() {
    let Ok(rd) = RenderDevice::open_headless() else {
        return;
    };
    let (pkt, o) = (wall_and_crowd(), opts(DisplayStyle::Shaded, None));
    let (mut on, mut off) = (Frames::new(&rd, true), Frames::new(&rd, false));
    for _ in 0..2 {
        on.draw(&rd, &pkt, &front(5.2), &o);
    }
    let hidden = on.draw(&rd, &pkt, &front(5.2), &o).1;
    // A `2.4 m` pan is no camera cut: the crowd's far right edge appears beside the wall.
    let (a, args) = on.draw(&rd, &pkt, &front(7.6), &o);
    assert!(phase1(&hidden) && phase1(&args));
    assert!(
        drawn(&args) > args[24] + 36 * 50,
        "phase 2 adds newly visible boxes"
    );
    assert!(
        a == off.draw(&rd, &pkt, &front(7.6), &o).0,
        "picture changed"
    );
}

#[test]
fn camera_cuts_and_geometry_changes_reset_visibility_history() {
    let Ok(rd) = RenderDevice::open_headless() else {
        return;
    };
    let (pkt, o) = (wall_and_crowd(), opts(DisplayStyle::Shaded, None));
    let (mut on, mut off) = (Frames::new(&rd, true), Frames::new(&rd, false));
    let turned = OrbitCamera {
        yaw_rad: 0.0,
        ..front(3.1)
    };
    let steps = [
        (front(3.1), false),
        (front(3.1), true),
        (turned.clone(), false),
        (turned, true),
    ];
    for (i, (cam, mode)) in steps.iter().enumerate() {
        let (a, args) = on.draw(&rd, &pkt, cam, &o);
        assert_eq!(phase1(&args), *mode, "step {i}");
        assert!(
            a == off.draw(&rd, &pkt, cam, &o).0,
            "step {i}: picture changed"
        );
    }
    let mut moved = pkt.clone();
    moved.geom_revision = 2;
    for translation in &mut moved.world_translations_mm[..32 * 32] {
        translation[1] = 25_000.0;
    }
    for (i, mode) in [false, true].into_iter().enumerate() {
        let (a, args) = on.draw(&rd, &moved, &front(3.1), &o);
        assert_eq!(phase1(&args), mode, "geometry step {i}");
        assert!(
            a == off.draw(&rd, &moved, &front(3.1), &o).0,
            "geometry step {i}"
        );
    }
}

#[test]
fn small_sparse_and_unoccluded_scenes_skip_occlusion() {
    let Ok(rd) = RenderDevice::open_headless() else {
        return;
    };
    let o = opts(DisplayStyle::Shaded, None);
    let small = boxes(&[[0.0; 3], [400.0, 0.0, 0.0]], 2);
    let sparse = ScenePacket {
        row_spans: Vec::new(),
        ..wall_and_crowd()
    };
    for pkt in [small, sparse] {
        let mut on = Frames::new(&rd, true);
        on.draw(&rd, &pkt, &front(0.2), &o);
        assert!(!on.comp.gpu.occlusion_active());
    }
    // One layer of `180 × 180` boxes seen from above: nothing hides anything.
    let cells: Vec<_> = (0..180 * 180)
        .map(|i| [300.0 * f64::from(i % 180), 300.0 * f64::from(i / 180), 0.0])
        .collect();
    let (pkt, mut on) = (boxes(&cells, cells.len()), Frames::new(&rd, true));
    let top = OrbitCamera {
        target_m: [27.0, 27.0, 0.0],
        distance_m: 60.0,
        pitch_rad: 1.5,
        ..front(3.1)
    };
    for _ in 0..3 {
        let args = on.draw(&rd, &pkt, &top, &o).1;
        assert!(on.comp.gpu.occlusion_active());
        assert!(!phase1(&args), "nothing is hidden: no phase 1");
    }
}

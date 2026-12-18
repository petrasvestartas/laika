//! GPU parity of the compute point rasterizer with hardware splats: the `u64` and `u32` paths
//! at `1 px` and default disc sizes, EDL, scene-depth occlusion, clipping planes, hidden rows,
//! selection and hover highlights, and point picking.

use crate::device::{DisplayStyle, RenderOptions};
use crate::pick::pick_id_at;
use crate::points_cs::{PointPath, PointRasterMode};
use crate::points_test_util::{TestFrame, camera, diff_pixels, shared_device, two_clouds};
use laika_viewer_geometry::OrbitCamera;
use laika_viewer_geometry::laika_rs::{BRep, Geometry};
use laika_viewer_mesh::{
    ExtractLimits, FLAG_HIDDEN, FLAG_HOVERED, FLAG_SELECTED, GpuVertex, InstanceRow, MarkerDot,
    extract_geometry,
};
use laika_viewer_model::EntityId;
use std::rc::Rc;

const VIEWS: [(f64, f64, f64); 3] = [(1.1, -2.1, 0.6), (0.45, 0.4, 0.25), (2.4, 1.3, 1.35)];
const BG: [u8; 4] = [242, 242, 240, 255];

fn opts(point_size: f32, edl: f32) -> RenderOptions {
    RenderOptions {
        style: DisplayStyle::Shaded,
        show_grid: false,
        lighting: true,
        point_size,
        edl_strength: edl,
        ..RenderOptions::default()
    }
}

fn covered(img: &[u8]) -> usize {
    img.chunks(4).filter(|p| *p != BG).count()
}

/// Render with splats, then each compute path, and require identical pixels.
fn assert_parity(
    frame: &mut TestFrame,
    pkt: &crate::ScenePacket,
    cam: &OrbitCamera,
    o: &RenderOptions,
) -> usize {
    let mut modes = vec![(PointRasterMode::Compute32, PointPath::Compute32)];
    if frame.composer.section.edl.points.supports_u64() {
        modes.push((PointRasterMode::Compute64, PointPath::Compute64));
    }
    frame.composer.section.edl.points.lod.enabled = false;
    frame.composer.section.edl.points.mode = PointRasterMode::Splat;
    let splat = frame.render(pkt, cam, o);
    for (mode, path) in modes {
        frame.composer.section.edl.points.mode = mode;
        let img = frame.render(pkt, cam, o);
        assert_eq!(frame.composer.section.edl.points.last_path(), path);
        assert_eq!(diff_pixels(&splat, &img), 0, "{mode:?} differs from splats");
    }
    covered(&splat)
}

#[test]
fn compute_paths_match_splats_pixel_for_pixel_with_and_without_edl() {
    let Some(device) = shared_device() else {
        return;
    };
    let mut frame = TestFrame::new(device, 480, 320);
    let pkt = two_clouds(150);
    for (size, edl) in [(0.25, 0.0), (1.0, 0.0), (0.25, 0.3), (1.0, 0.3)] {
        for (d, yaw, pitch) in VIEWS {
            let n = assert_parity(&mut frame, &pkt, &camera(d, yaw, pitch), &opts(size, edl));
            assert!(n > 2_000, "only {n} point pixels at {size} px, edl {edl}");
        }
    }
    let cam = camera(1.1, -2.1, 0.6);
    frame.composer.section.edl.points.mode = PointRasterMode::Auto;
    let plain = frame.render(&pkt, &cam, &opts(1.0, 0.0));
    let lit = frame.render(&pkt, &cam, &opts(1.0, 0.6));
    assert!(
        diff_pixels(&plain, &lit) > 500,
        "EDL must darken depth steps"
    );
}

#[test]
fn clouds_spanning_two_marker_chunks_match_splats() {
    let Some(device) = shared_device() else {
        return;
    };
    let mut frame = TestFrame::new(device, 320, 240);
    let pkt = two_clouds(1_500);
    assert!(pkt.markers.len() > crate::points_cs::CHUNK_POINTS);
    assert!(assert_parity(&mut frame, &pkt, &camera(9.0, 0.7, 0.9), &opts(0.25, 0.3)) > 10_000);
}

#[test]
fn occlusion_clipping_hidden_rows_and_highlights_match_splats() {
    let Some(device) = shared_device() else {
        return;
    };
    let mut frame = TestFrame::new(device, 400, 300);
    let mut pkt = two_clouds(120);
    let brep = Geometry::BRep(Rc::new(BRep::create_box(160.0, 160.0, 160.0)));
    let b = extract_geometry(
        &brep,
        3,
        [0.8, 0.7, 0.6, 1.0],
        [0.1; 4],
        ExtractLimits::default(),
    )
    .unwrap();
    pkt.vertices = b
        .vertices
        .iter()
        .map(|v| GpuVertex {
            object_row: 3,
            ..*v
        })
        .collect();
    pkt.indices = b.indices;
    pkt.instances.push(InstanceRow::default());
    pkt.world_translations_mm.push([-120.0, 60.0, 40.0]);
    let cam = camera(1.0, -1.9, 0.5);
    let mut o = opts(1.0, 0.0);
    let full = assert_parity(&mut frame, &pkt, &cam, &o);
    o.clip_planes[0] = [1.0, 0.2, 0.0, -15.0];
    o.clip_count = 1;
    let clipped = assert_parity(&mut frame, &pkt, &cam, &o);
    assert!(clipped < full);
    pkt.instances[0].flags |= FLAG_SELECTED;
    pkt.instances[1].flags |= FLAG_HIDDEN;
    pkt.instances[2].flags |= FLAG_HOVERED;
    pkt.revision = 2;
    assert!(assert_parity(&mut frame, &pkt, &cam, &o) < clipped);
}

#[test]
fn picking_returns_the_point_the_compute_path_drew() {
    let Some(device) = shared_device() else {
        return;
    };
    let mut frame = TestFrame::new(device, 320, 240);
    let mut pkt = two_clouds(1);
    pkt.markers = (0..64_u32)
        .map(|k| MarkerDot {
            position: [
                (k % 8) as f32 * 40.0 - 140.0,
                (k / 8) as f32 * 40.0 - 140.0,
                0.0,
            ],
            radius_px: -40.0,
            color_rgba: u32::from_le_bytes([10 + k as u8 * 3, 200, 30, 255]),
            normal_oct: 0x8000_8001,
            object_row: 0,
            sub_id: 1_000 + k,
        })
        .collect();
    pkt.instances.truncate(1);
    pkt.instances[0].entity_slot = EntityId(41).to_pick_slot();
    pkt.world_translations_mm.truncate(1);
    let cam = camera(0.9, -1.4, 1.2);
    let o = opts(1.0, 0.0);
    frame.composer.section.edl.points.mode = PointRasterMode::Compute32;
    let img = frame.render(&pkt, &cam, &o);
    assert_eq!(
        frame.composer.section.edl.points.last_path(),
        PointPath::Compute32
    );
    let [w, h] = frame.size;
    let mut checked = 0;
    for (i, px) in img.chunks(4).enumerate().step_by(97) {
        if px[1] != 200 || px[2] != 30 {
            continue;
        }
        let (x, y) = ((i as u32) % w, (i as u32) / w);
        let hit = pick_id_at(&frame.rd, &frame.composer.gpu, w, h, x, y)
            .unwrap()
            .unwrap();
        assert_eq!(hit.entity, EntityId(41));
        assert_eq!(
            hit.sub_id,
            1_000 + u32::from((px[0] - 10) / 3),
            "pixel ({x}, {y})"
        );
        checked += 1;
    }
    assert!(checked >= 8, "only {checked} point pixels sampled");
}

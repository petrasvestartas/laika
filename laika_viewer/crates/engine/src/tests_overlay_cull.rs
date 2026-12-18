//! Overlay culling on real documents: the timber floor (`assets/scenes/view_floor.pb`) and the
//! showcase NURBS vault (`doc.demo_scene`) render byte-identical with culling off, frustum only and
//! frustum plus ink pyramid, across views, display styles and a section plane.

use crate::run_by_id;
use laika_viewer_doc::Document;
use laika_viewer_geometry::OrbitCamera;
use laika_viewer_model::{LayerId, ThemeTokens};
use laika_viewer_render::{
    DisplayStyle, RenderDevice, RenderOptions, ScenePacket, render_scene_on, snapshot_composer,
};
use serde_json::json;

const W: u32 = 480;
const H: u32 = 270;

fn floor() -> Document {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/scenes/view_floor.pb"
    );
    let bytes = std::fs::read(path).unwrap();
    let mut doc = Document::new();
    doc.load_session(
        laika_viewer_io::decode_session_pb(&bytes).unwrap(),
        LayerId::DEFAULT,
    );
    doc
}

fn vault() -> Document {
    let mut doc = Document::new();
    run_by_id(&mut doc, "doc.demo_scene", &json!({})).unwrap();
    doc
}

/// The fitted view, a low view across the scene and a close view inside it.
fn views(doc: &mut Document) -> (ScenePacket, Vec<OrbitCamera>) {
    let (pkt, bounds, _) = doc.build_scene_packet().unwrap();
    doc.camera
        .fit_bounds(&bounds, f64::from(W) / f64::from(H))
        .unwrap();
    let fit = doc.camera.clone();
    let low = OrbitCamera {
        pitch_rad: 0.05,
        ..fit.clone()
    };
    let close = OrbitCamera {
        distance_m: fit.distance_m * 0.25,
        yaw_rad: fit.yaw_rad + 0.7,
        ..fit.clone()
    };
    (pkt, vec![fit, low, close])
}

fn check(rd: &RenderDevice, mut doc: Document, name: &str) {
    let (pkt, cams) = views(&mut doc);
    let mut comps: Vec<_> = (0..3).map(|_| snapshot_composer(rd)).collect();
    for (m, c) in comps.iter_mut().enumerate() {
        let o = &mut c.gpu.overlay;
        (o.enabled, o.occlusion, o.min_items, o.hzb_min_items) = (m > 0, m > 1, 0, 0);
    }
    let styles = [
        DisplayStyle::ShadedEdges,
        DisplayStyle::Arctic,
        DisplayStyle::Wireframe,
        DisplayStyle::XRay,
        DisplayStyle::Realistic,
    ];
    let (cp, bg) = (doc.cplane.clone(), ThemeTokens::wood_light().viewport_bg);
    let mut ran = 0;
    for (v, cam) in cams.iter().enumerate() {
        let cut = Some([-1.0, 0.0, 0.0, cam.target_m[0] * 1000.0]);
        for style in styles {
            for sec in [None, cut] {
                let ao = style == DisplayStyle::Arctic;
                let o = RenderOptions::from_legacy(style, 1.0, sec, false, ao);
                let mut img = comps
                    .iter_mut()
                    .map(|c| render_scene_on(c, rd, &pkt, cam, &cp, [W, H], bg, &o, None).unwrap());
                let off = img.next().unwrap();
                let at = format!("{name}: view {v} {style:?} section {}", sec.is_some());
                assert!(img.all(|on| on == off), "culling changed pixels: {at}");
                ran += usize::from(comps[2].gpu.overlay.live().contains(&true));
            }
        }
    }
    assert!(ran > 10, "{name}: culling ran in {ran} frames");
}

#[test]
fn overlay_culling_keeps_the_timber_floor_and_the_vault_byte_identical() {
    let Ok(rd) = RenderDevice::open_headless() else {
        return;
    };
    check(&rd, floor(), "timber floor");
    check(&rd, vault(), "NURBS vault");
}

//! GPU scene v2 on real documents: the timber floor (`assets/scenes/view_floor.pb`) and the
//! showcase NURBS vault (`doc.demo_scene`) render byte-identical as v1 and v2 packets, with
//! occlusion on and off and on the plain GPU path, across views, display styles and a section plane.

use crate::run_by_id;
use laika_viewer_doc::Document;
use laika_viewer_doc::pool_sync::SceneV2;
use laika_viewer_geometry::OrbitCamera;
use laika_viewer_model::{LayerId, ThemeTokens};
use laika_viewer_render::{
    DisplayStyle, GizmoDrawState, GpuPath, RenderDevice, RenderOptions, ScenePacket,
    render_scene_on, snapshot_composer,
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
    let session = laika_viewer_io::decode_session_pb(&bytes).unwrap();
    doc.load_session(session, LayerId::DEFAULT);
    doc
}

fn vault() -> Document {
    let mut doc = Document::new();
    run_by_id(&mut doc, "doc.demo_scene", &json!({})).unwrap();
    doc
}

/// v1 and v2 packets of `doc`, its fitted view, a low view and a close view.
fn packets(doc: &mut Document) -> ([ScenePacket; 2], Vec<OrbitCamera>) {
    doc.gpu_scene_v2 = SceneV2::Off;
    let (v1, bounds, _) = doc.build_scene_packet().unwrap();
    doc.gpu_scene_v2 = SceneV2::On;
    let v2 = doc.build_scene_packet().unwrap().0;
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
    ([v1, v2], vec![fit.clone(), low, close, fit])
}

fn check(rd: &RenderDevice, mut doc: Document, name: &str) {
    let ([v1, v2], cams) = packets(&mut doc);
    assert!(
        v1.row_mesh.is_empty() && !v2.pool.meshes.is_empty(),
        "{name}"
    );
    assert!(
        v2.vertices.len() < v1.vertices.len(),
        "{name}: pooled rows drop their vertices"
    );
    let styles = [
        DisplayStyle::ShadedEdges,
        DisplayStyle::Shaded,
        DisplayStyle::Arctic,
        DisplayStyle::Wireframe,
        DisplayStyle::XRay,
        DisplayStyle::Realistic,
    ];
    let (cp, bg) = (doc.cplane.clone(), ThemeTokens::wood_light().viewport_bg);
    for occlusion in [true, false] {
        let mut comps = [snapshot_composer(rd), snapshot_composer(rd)];
        for c in &mut comps {
            c.gpu.cull.occlusion = occlusion;
        }
        // Without occlusion, the first composer draws as phones do.
        if !occlusion {
            comps[0].apply_path(GpuPath::Plain);
        }
        for (v, cam) in cams.iter().enumerate() {
            let cut = Some([-1.0, 0.0, 0.0, cam.target_m[0] * 1000.0]);
            for style in styles {
                for sec in [None, cut] {
                    let ao = style == DisplayStyle::Arctic;
                    let o = RenderOptions::from_legacy(style, 1.0, sec, false, ao);
                    let [a, b] = &mut comps;
                    let p1 = render_scene_on(a, rd, &v1, cam, &cp, [W, H], bg, &o, None).unwrap();
                    let p2 = render_scene_on(b, rd, &v2, cam, &cp, [W, H], bg, &o, None).unwrap();
                    assert!(b.gpu.scene2_live(), "{name}");
                    let sorts = a.gpu.cull.active() || a.gpu.overlay.live().contains(&true);
                    assert!(
                        occlusion || !sorts,
                        "{name}: the plain path ran a compute step"
                    );
                    let at = format!(
                        "view {v} {style:?} section {} occlusion {occlusion}",
                        sec.is_some()
                    );
                    assert!(p1 == p2, "{name}: v2 changed pixels: {at}");
                }
            }
        }
    }
}

#[test]
fn gpu_scene_v2_keeps_the_timber_floor_and_the_vault_byte_identical() {
    let Ok(rd) = RenderDevice::open_headless() else {
        return;
    };
    check(&rd, floor(), "timber floor");
    check(&rd, vault(), "NURBS vault");
}

/// `size`: edge of a square plate lying below a plate of `1000 mm`.
fn plates(rd: &RenderDevice, size: Option<f64>, orthographic: bool) -> Vec<u8> {
    let mut doc = Document::new();
    let mut plate = |edge: f64, z: f64| {
        let params = json!({"origin": [0.0, 0.0, z], "dx": edge, "dy": edge, "dz": 20.0});
        run_by_id(&mut doc, "solid.box", &params).unwrap();
    };
    plate(1000.0, 0.0);
    if let Some(edge) = size {
        plate(edge, -600.0);
    }
    doc.selection.selected.clear();
    doc.touch_flags();
    let camera = OrbitCamera {
        target_m: [0.0; 3],
        distance_m: 4.0,
        yaw_rad: 0.13,
        pitch_rad: 1.56,
        orthographic,
        ..OrbitCamera::default()
    };
    let (pkt, _, _) = doc.build_scene_packet().unwrap();
    let mut options = doc.display.to_render_options();
    options.show_grid = false;
    options.ground_shadow = false;
    let mut composer = snapshot_composer(rd);
    let (cp, bg) = (doc.cplane.clone(), ThemeTokens::wood_light().viewport_bg);
    render_scene_on(
        &mut composer,
        rd,
        &pkt,
        &camera,
        &cp,
        [W, H],
        bg,
        &options,
        None,
    )
    .unwrap()
}

#[test]
fn an_edge_just_behind_a_nearer_outline_leaves_no_dashes() {
    let Ok(rd) = RenderDevice::open_headless() else {
        return;
    };
    // The lower plate ends a fraction of a pixel inside the outline of the upper one.
    for (orthographic, sizes) in [
        (true, [980.0, 988.0, 992.0]),
        (false, [1130.0, 1138.0, 1146.0]),
    ] {
        let alone = plates(&rd, None, orthographic);
        for size in sizes {
            let both = plates(&rd, Some(size), orthographic);
            let mut dashes = 0;
            for (a, b) in alone.iter().zip(&both) {
                if a.abs_diff(*b) > 40 {
                    dashes += 1;
                }
            }
            assert!(
                dashes <= 12,
                "{size} mm, parallel view {orthographic}: {dashes}"
            );
        }
    }
}

#[test]
fn the_gumball_has_no_bright_rim() {
    let Ok(rd) = RenderDevice::open_headless() else {
        return;
    };
    let doc = Document::new();
    let (packet, _, _) = doc.build_scene_packet().unwrap();
    let gizmo = GizmoDrawState {
        gizmo: laika_viewer_geometry::Gizmo::world_at([0.0; 3]),
        active_handle: None,
    };
    let opts = RenderOptions {
        show_grid: false,
        ..RenderOptions::default()
    };
    let grey = laika_viewer_model::Rgba8::rgb(128, 128, 128);
    let picture = laika_viewer_render::render_scene_with_options(
        &rd,
        &packet,
        &doc.camera,
        &doc.cplane,
        W,
        H,
        grey,
        &opts,
        Some(&gizmo),
    )
    .unwrap();
    // The brightest Gumball colour has a channel of 239, and mixing with grey only lowers it.
    let mut drawn = 0;
    for pixel in picture.chunks(4) {
        let brightest = pixel[0].max(pixel[1]).max(pixel[2]);
        assert!(brightest <= 240, "{pixel:?}");
        if brightest > 200 {
            drawn += 1;
        }
    }
    assert!(drawn > 100, "{drawn}");
}

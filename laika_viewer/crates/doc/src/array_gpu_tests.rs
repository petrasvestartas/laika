//! Instance arrays on the GPU: every copy of a grid picks as `(array, index)`, a selected copy is
//! the only one highlighted, and an array draws the same pixels as its exploded plain copies.

use crate::Document;
use crate::array_tests::add_array;
use laika_viewer_geometry::{StandardView, project_anchored_pixels};
use laika_viewer_model::{CopyRef, EntityId, Rgba8};
use laika_viewer_render::{
    FrameComposer, RenderDevice, ScenePacket, pick_id_at, render_scene_with_options,
};
use std::sync::OnceLock;

const W: u32 = 960;
const H: u32 = 540;

/// One label-free device for these tests (debug labels race in the Vulkan loader); `None`
/// without an adapter, and the tests then return early.
pub(crate) fn device() -> Option<RenderDevice> {
    static DEVICE: OnceLock<Option<RenderDevice>> = OnceLock::new();
    DEVICE.get_or_init(open_quiet).clone()
}

fn open_quiet() -> Option<RenderDevice> {
    let inst = wgpu::Instance::new(wgpu::InstanceDescriptor {
        flags: wgpu::InstanceFlags::empty(),
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let options = wgpu::RequestAdapterOptions::default();
    let adapter = pollster::block_on(inst.request_adapter(&options)).ok()?;
    let limits = wgpu::Limits::default().using_resolution(adapter.limits());
    let desc = wgpu::DeviceDescriptor {
        required_limits: limits,
        ..Default::default()
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&desc)).ok()?;
    Some(RenderDevice::from_parts(device, queue))
}

/// 24 bricks in an 8 × 3 grid, framed from the top.
pub(crate) fn scene() -> (Document, EntityId) {
    let mut doc = Document::new();
    let id = add_array(&mut doc, 24);
    doc.camera.set_standard_view(StandardView::Top);
    doc.camera.orthographic = true;
    let b = doc.selection_or_scene_bounds();
    doc.camera
        .fit_bounds(&b, f64::from(W) / f64::from(H))
        .unwrap();
    (doc, id)
}

pub(crate) fn render(rd: &RenderDevice, doc: &Document, pkt: &ScenePacket) -> Vec<u8> {
    let (bg, opts) = (Rgba8::rgb(255, 255, 255), doc.display.to_render_options());
    let cam = &doc.camera;
    render_scene_with_options(rd, pkt, cam, &doc.cplane, W, H, bg, &opts, None).unwrap()
}

/// Screen pixel of the centre of copy `c`.
pub(crate) fn copy_pixel(doc: &Document, c: CopyRef) -> [f64; 2] {
    let b = doc.copy_world_bounds(c).unwrap();
    let anchor = doc.camera.target_mm();
    let mvp = doc
        .camera
        .view_proj_anchored(f64::from(W) / f64::from(H), anchor);
    let mid = [b.cx, b.cy, b.cz + b.hz];
    project_anchored_pixels(mid, anchor, &mvp, f64::from(W), f64::from(H)).unwrap()
}

#[test]
fn gpu_pick_returns_the_array_and_copy_index_for_every_copy_of_a_grid() {
    let Some(rd) = device() else {
        return;
    };
    let (doc, id) = scene();
    let (pkt, _, _) = doc.build_scene_packet().unwrap();
    let mut comp = FrameComposer::new(&rd, wgpu::TextureFormat::Rgba8Unorm);
    comp.gpu.upload(&rd, &pkt, doc.camera.target_mm());
    let opts = doc.display.to_render_options();
    let cp = &doc.cplane;
    comp.gpu
        .prepare_frame_opts(&rd, &doc.camera, cp, [W, H], &opts, None);
    for index in 0..24 {
        let c = CopyRef { entity: id, index };
        let [x, y] = copy_pixel(&doc, c).map(|v| v.round() as u32);
        let hit = pick_id_at(&rd, &comp.gpu, W, H, x, y).unwrap().unwrap();
        let hit = hit.resolve(&pkt.array_rows).unwrap();
        assert_eq!(
            (hit.entity, hit.index),
            (id, Some(index)),
            "copy {index} at {x},{y}"
        );
    }
}

#[test]
fn selecting_one_copy_highlights_only_that_copy() {
    let Some(rd) = device() else {
        return;
    };
    let (mut doc, id) = scene();
    let (pkt, _, _) = doc.build_scene_packet().unwrap();
    let plain = render(&rd, &doc, &pkt);
    let c = CopyRef {
        entity: id,
        index: 9,
    };
    doc.selection.select_copy(c);
    doc.touch_flags();
    let (pkt, _, _) = doc.build_scene_packet().unwrap();
    let lit = render(&rd, &doc, &pkt);
    let (b, [cx, cy]) = (doc.copy_world_bounds(c).unwrap(), copy_pixel(&doc, c));
    let mm_px = f64::from(H) / (2.0 * doc.camera.ortho_half_height_mm());
    let reach = b.hx.max(b.hy) * mm_px + 8.0;
    let mut changed = 0;
    for (i, (a, b)) in plain.as_chunks::<4>().0.iter().zip(lit.as_chunks::<4>().0).enumerate() {
        if a != b {
            let (x, y) = ((i as u32 % W) as f64, (i as u32 / W) as f64);
            assert!(
                (x - cx).abs() < reach && (y - cy).abs() < reach,
                "pixel {x},{y}"
            );
            changed += 1;
        }
    }
    assert!(changed > 50, "only {changed} pixels changed");
}

#[test]
fn an_array_draws_the_same_pixels_as_its_exploded_plain_copies() {
    let Some(rd) = device() else {
        return;
    };
    let (mut doc, id) = scene();
    let (pkt, _, _) = doc.build_scene_packet().unwrap();
    let array = render(&rd, &doc, &pkt);
    doc.explode_instance_array(id).unwrap();
    doc.selection.clear();
    doc.touch_flags();
    let (pkt, _, _) = doc.build_scene_packet().unwrap();
    assert!(pkt.array_rows.is_empty());
    let plain = render(&rd, &doc, &pkt);
    let differ = (array.as_chunks::<4>().0.iter())
        .zip(plain.as_chunks::<4>().0)
        .filter(|(a, b)| a != b);
    assert_eq!(differ.count(), 0);
}

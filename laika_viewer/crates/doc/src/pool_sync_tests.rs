//! GPU scene v2 with instance arrays: the copies of an array share one pool mesh, draw the same
//! pixels as the v1 packet, and pick as `(array, index)` through the pulled pick draw.

use crate::array_gpu_tests::{copy_pixel, device, render, scene};
use crate::pool_sync::SceneV2;
use laika_viewer_model::CopyRef;
use laika_viewer_render::{FrameComposer, pick_id_at};

const W: u32 = 960;
const H: u32 = 540;

#[test]
fn array_copies_share_one_pool_mesh_and_auto_keeps_small_scenes_v1() {
    let (mut doc, _) = scene();
    doc.gpu_scene_v2 = SceneV2::On;
    let (pkt, _, _) = doc.build_scene_packet().unwrap();
    let copies = &pkt.row_mesh[pkt.row_mesh.len() - 24..];
    assert_eq!(pkt.pool.meshes.len(), 1);
    assert!(copies.iter().all(|&m| m == 0));
    assert!(pkt.vertices.is_empty() && pkt.indices.is_empty());
    doc.gpu_scene_v2 = SceneV2::Auto;
    let (pkt, _, _) = doc.build_scene_packet().unwrap();
    assert!(pkt.row_mesh.is_empty() && pkt.pool.meshes.is_empty());
}

#[test]
fn pooled_array_draws_the_v1_pixels_and_picks_every_copy() {
    let Some(rd) = device() else {
        return;
    };
    let (mut doc, id) = scene();
    doc.gpu_scene_v2 = SceneV2::Off;
    let (v1, _, _) = doc.build_scene_packet().unwrap();
    doc.gpu_scene_v2 = SceneV2::On;
    let (v2, _, _) = doc.build_scene_packet().unwrap();
    assert!(!v2.pool.meshes.is_empty());
    assert!(render(&rd, &doc, &v1) == render(&rd, &doc, &v2));
    let mut comp = FrameComposer::new(&rd, wgpu::TextureFormat::Rgba8Unorm);
    comp.gpu.upload(&rd, &v2, doc.camera.target_mm());
    assert!(comp.gpu.scene2_live());
    let opts = doc.display.to_render_options();
    comp.gpu
        .prepare_frame_opts(&rd, &doc.camera, &doc.cplane, [W, H], &opts, None);
    for index in 0..24 {
        let c = CopyRef { entity: id, index };
        let [x, y] = copy_pixel(&doc, c).map(|v| v.round() as u32);
        let hit = pick_id_at(&rd, &comp.gpu, W, H, x, y).unwrap().unwrap();
        let hit = hit.resolve(&v2.array_rows).unwrap();
        assert_eq!((hit.entity, hit.index), (id, Some(index)), "copy {index}");
    }
}

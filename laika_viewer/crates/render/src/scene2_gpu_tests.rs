//! GPU scene v2 on the device: pool memory for instanced rows, cluster culling below chunk
//! culling, picks on instanced rows and dirty-row uploads that never touch the pool.

use crate::device::{DisplayStyle, RenderDevice, RenderOptions};
use crate::dirty_rows::{RANGE_GAP_ROWS, row_ranges};
use crate::occlusion_tests::{Frames, boxes, drawn, front, opts};
use crate::packet::ScenePacket;
use crate::packet_pool::pooled;
use crate::pick::{map_buffer_sync, pick_id_at};
use crate::points_test_util::shared_device;
use crate::scene_gpu::SceneGpu;
use crate::scene2::{InstanceCull, instance_cull};
use crate::scene2_tests::{args2, shapes};
use crate::snapshot::render_scene_with_options;
use laika_viewer_geometry::laika_rs::{BRep, Geometry};
use laika_viewer_geometry::{CPlane, OrbitCamera, StandardView};
use laika_viewer_mesh::{ExtractLimits, InstanceRow, extract_geometry};
use laika_viewer_model::Rgba8;
use std::rc::Rc;

fn upload(rd: &RenderDevice, pkt: &ScenePacket, cam: &OrbitCamera) -> SceneGpu {
    let mut gpu = SceneGpu::new(rd, wgpu::TextureFormat::Rgba8Unorm);
    gpu.upload(rd, pkt, cam.target_mm());
    let style = DisplayStyle::Shaded;
    gpu.prepare_frame(
        rd,
        cam,
        &CPlane::world_xy(),
        320,
        200,
        style,
        1.0,
        None,
        None,
    );
    gpu
}

fn read_cull(rd: &RenderDevice, gpu: &SceneGpu, n: usize) -> Vec<InstanceCull> {
    let size = 32 * n as u64;
    let dst = rd.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = rd.device.create_command_encoder(&Default::default());
    enc.copy_buffer_to_buffer(&gpu.scene2.bufs.cull, 0, &dst, 0, size);
    rd.queue.submit(Some(enc.finish()));
    bytemuck::cast_slice(&map_buffer_sync(&rd.device, &dst).unwrap()).to_vec()
}

#[test]
fn ten_thousand_instanced_boxes_store_one_mesh_and_their_rows() {
    let Some(rd) = shared_device() else {
        return;
    };
    let n = 10_000;
    let cells: Vec<_> = (0..n)
        .map(|r| [300.0 * (r % 100) as f64, 300.0 * (r / 100) as f64, 0.0])
        .collect();
    let v1 = boxes(&cells, n);
    let v2 = pooled(&v1);
    let one = pooled(&boxes(&cells[..1], 1)).pool.gpu_bytes();
    let gpu = upload(&rd, &v2, &OrbitCamera::default());
    assert!(gpu.scene2_live());
    assert_eq!(
        (v2.pool.meshes.len(), v2.vertices.len(), v2.indices.len()),
        (1, 0, 0)
    );
    let s2 = &gpu.scene2;
    let stored = s2.pool_bytes + s2.cull_bytes + 112 * n as u64;
    assert_eq!(s2.pool_bytes, one);
    assert!(stored <= one + n as u64 * (32 + 112), "{stored} B");
    let v1_bytes = 24 * v1.vertices.len() as u64 + 4 * v1.indices.len() as u64;
    assert!(s2.pool_bytes * 1000 < v1_bytes, "v1 geometry {v1_bytes} B");
}

#[test]
fn cluster_culling_draws_fewer_triangles_than_chunk_culling() {
    let Some(rd) = shared_device() else {
        return;
    };
    // A wall of boxes up to `z = 4 m` hides most of a sphere crowd behind it.
    let mut cells = Vec::new();
    for (x, z) in (0..32 * 20).map(|i| (i % 32, i / 32)) {
        cells.push([200.0 * f64::from(x), 0.0, 200.0 * f64::from(z)]);
    }
    let walls = boxes(&cells, cells.len());
    let crowd: Vec<_> = (0..16 * 14)
        .map(|i| {
            [
                400.0 * f64::from(i % 16),
                800.0 + 400.0 * f64::from(i / 224),
                400.0 * f64::from((i / 16) % 14),
            ]
        })
        .collect();
    let mut v1 = shapes(BRep::create_sphere(150.0), &crowd, crowd.len());
    crate::scene2_tests::append(&mut v1, &walls);
    let v2 = pooled(&v1);
    for occl in [false, true] {
        // Without occlusion a closer camera leaves part of the crowd outside the frustum.
        let cam = OrbitCamera {
            distance_m: if occl { 12.0 } else { 2.0 },
            ..front(3.1)
        };
        let o = opts(DisplayStyle::Shaded, None);
        let (mut a, mut b) = (Frames::new(&rd, occl), Frames::new(&rd, occl));
        let (mut chunk, mut pa, mut pb) = (Vec::new(), Vec::new(), Vec::new());
        for _ in 0..3 {
            (pa, chunk) = a.draw(&rd, &v1, &cam, &o);
            pb = b.draw(&rd, &v2, &cam, &o).0;
        }
        assert!(pa == pb, "occlusion {occl}: same picture");
        let cluster = args2(&rd, &b);
        assert_eq!(b.comp.gpu.occlusion_active(), occl);
        assert!(!occl || cluster[14] == 1, "phase 1 pays behind the wall");
        let (c1, c2) = (drawn(&chunk) / 3, cluster[0] / 3);
        assert!(c2 < c1, "occlusion {occl}: {c2} < {c1}");
    }
}

#[test]
fn picks_on_instanced_rows_return_the_row_and_its_mesh_triangle() {
    let Some(rd) = shared_device() else {
        return;
    };
    let cells = [[0.0, 0.0, 0.0], [600.0, 0.0, 0.0], [0.0, 600.0, 0.0]];
    let v1 = shapes(BRep::create_box(200.0, 200.0, 200.0), &cells, 3);
    let v2 = pooled(&v1);
    let top = OrbitCamera {
        target_m: [0.3, 0.3, 0.0],
        distance_m: 1.6,
        pitch_rad: 1.5,
        ..OrbitCamera::default()
    };
    let (g1, g2) = (upload(&rd, &v1, &top), upload(&rd, &v2, &top));
    assert!(g2.scene2_live());
    let mut hits = 0;
    for y in (6..200).step_by(14) {
        for x in (6..320).step_by(14) {
            let a = pick_id_at(&rd, &g1, 320, 200, x, y).unwrap();
            let b = pick_id_at(&rd, &g2, 320, 200, x, y).unwrap();
            assert_eq!(a.map(|h| h.entity), b.map(|h| h.entity), "({x}, {y})");
            let Some(hit) = b else {
                continue;
            };
            if hit.is_edge || hit.distance_px_sq != 0 {
                continue;
            }
            hits += 1;
            let row = v2
                .instances
                .iter()
                .position(|i| i.entity_slot == hit.entity.to_pick_slot());
            let tri = row.and_then(|r| v2.row_tris(r).nth(hit.sub_id as usize));
            let Some(t) = tri else {
                panic!("({x}, {y}): triangle {} of row {row:?}", hit.sub_id);
            };
            let (ndc_x, ndc_y) = (
                (f64::from(x) + 0.5) / 160.0 - 1.0,
                1.0 - (f64::from(y) + 0.5) / 100.0,
            );
            let ray = top.screen_ray_mm(ndc_x, ndc_y, 1.6);
            let at = row.map_or([0.0; 3], |r| v2.world_translations_mm[r]);
            let world = t.map(|p| core::array::from_fn(|k| f64::from(p[k]) + at[k]));
            assert!(
                ray_hits(ray, world),
                "({x}, {y}): the ray misses triangle {}",
                hit.sub_id
            );
        }
    }
    assert!(hits >= 10, "{hits} hits");
}

#[test]
fn a_moved_row_uploads_its_rows_and_never_the_pool() {
    let Some(rd) = shared_device() else {
        return;
    };
    let cells: Vec<_> = (0..4096)
        .map(|r| [300.0 * (r % 64) as f64, 300.0 * (r / 64) as f64, 0.0])
        .collect();
    let mut pkt = pooled(&boxes(&cells, 4096));
    let cam = OrbitCamera::default();
    let mut gpu = upload(&rd, &pkt, &cam);
    for (k, r) in [7_usize, 2048, 2049].into_iter().enumerate() {
        pkt.instances[r].model[0] = 2.0 + k as f32;
        pkt.world_translations_mm[r][2] += 500.0;
        let sorted = [r as u32];
        (pkt.dirty_rows, pkt.dirty_base) = (row_ranges(&sorted, RANGE_GAP_ROWS), pkt.revision);
        pkt.revision += 1;
        gpu.upload(&rd, &pkt, cam.target_mm());
        assert_eq!(gpu.row_upload_bytes, 112 + 16 + 32, "row {r}");
        let got = read_cull(&rd, &gpu, 4096);
        let want = instance_cull(&pkt.instances[r], 0, &pkt.pool.meshes, r as u32);
        assert_eq!(got[r], want);
        let fresh = upload(&rd, &pkt, &cam);
        assert!(
            got == read_cull(&rd, &fresh, 4096),
            "range writes equal a whole upload"
        );
    }
}

/// Möller–Trumbore with a small barycentric margin for pixel centres on a shared edge.
fn ray_hits((o, d): ([f64; 3], [f64; 3]), [a, b, c]: [[f64; 3]; 3]) -> bool {
    let sub = |p: [f64; 3], q: [f64; 3]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let cross = |p: [f64; 3], q: [f64; 3]| {
        [
            p[1] * q[2] - p[2] * q[1],
            p[2] * q[0] - p[0] * q[2],
            p[0] * q[1] - p[1] * q[0],
        ]
    };
    let dot = |p: [f64; 3], q: [f64; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let (e1, e2) = (sub(b, a), sub(c, a));
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-12 {
        return false;
    }
    let s = sub(o, a);
    let u = dot(s, p) / det;
    let q = cross(s, e1);
    let v = dot(d, q) / det;
    let m = 0.02;
    u >= -m && v >= -m && u + v <= 1.0 + m
}

/// The default look: a face is `0.55 + 0.45 |n . L|` as bright as its colour.
#[test]
fn default_shading_lights_each_box_face_softly() {
    let Ok(rd) = RenderDevice::open_headless() else {
        return;
    };
    let g = Geometry::BRep(Rc::new(BRep::create_box(200.0, 200.0, 200.0)));
    let grey = [0.8, 0.8, 0.8, 1.0];
    let b = extract_geometry(&g, 0, grey, [0.1; 4], ExtractLimits::default()).unwrap();
    let pkt = ScenePacket {
        revision: 1,
        vertices: b.vertices,
        indices: b.indices,
        instances: vec![InstanceRow::default()],
        world_translations_mm: vec![[0.0; 3]],
        ..ScenePacket::default()
    };
    let (cp, white) = (CPlane::world_xy(), Rgba8::rgb(255, 255, 255));
    let opts = RenderOptions {
        show_grid: false,
        ..RenderOptions::default()
    };
    for (view, facing) in [
        (StandardView::Top, 0.842_2),
        (StandardView::Front, 0.421_1),
        (StandardView::Right, 0.336_9),
    ] {
        let mut cam = OrbitCamera::default();
        cam.set_standard_view(view);
        cam.target_m = [0.0; 3];
        let px = render_scene_with_options(&rd, &pkt, &cam, &cp, 64, 64, white, &opts, None);
        let red = f64::from(px.unwrap()[(32 * 64 + 32) * 4]);
        let expected = 255.0 * 0.8 * (0.55 + 0.45 * facing);
        assert!((red - expected).abs() <= 2.0, "{view:?}: {red}");
    }
}

use crate::cull::{CHUNK_INDICES, CullPass, build_chunks};
use crate::device::{DisplayStyle, RenderDevice};
use crate::packet::{RowSpan, ScenePacket};
use crate::pick::map_buffer_sync;
use crate::scene_gpu::SceneGpu;
use crate::snapshot::render_scene_rgba8;
use laika_viewer_geometry::laika_rs::{BRep, Geometry};
use laika_viewer_geometry::{CPlane, OrbitCamera};
use laika_viewer_mesh::{ExtractLimits, GpuVertex, InstanceRow, extract_geometry};
use laika_viewer_model::ThemeTokens;
use std::rc::Rc;

const SIDE: usize = 20;

/// `SIDE²` boxes on a `300 mm` grid; the last `3 * SIDE` rows are translucent and drawn last.
fn brick_field() -> ScenePacket {
    let brep = Geometry::BRep(Rc::new(BRep::create_box(200.0, 200.0, 200.0)));
    let b = extract_geometry(
        &brep,
        0,
        [0.8, 0.7, 0.6, 1.0],
        [0.1; 4],
        ExtractLimits::default(),
    )
    .unwrap();
    let mut pkt = ScenePacket {
        revision: 1,
        geom_revision: 1,
        ..ScenePacket::default()
    };
    let first_trans = SIDE * SIDE - 3 * SIDE;
    for r in 0..SIDE * SIDE {
        if r == first_trans {
            pkt.opaque_index_count = pkt.indices.len() as u32;
            pkt.has_translucent = true;
        }
        let (v0, i0) = (pkt.vertices.len() as u32, pkt.indices.len() as u32);
        let row = r as u32;
        pkt.vertices.extend(b.vertices.iter().map(|v| GpuVertex {
            object_row: row,
            ..*v
        }));
        pkt.indices.extend(b.indices.iter().map(|i| v0 + i));
        let span = [i0, pkt.indices.len() as u32];
        pkt.row_spans.push(RowSpan {
            idx: span,
            ..RowSpan::default()
        });
        let alpha = if r >= first_trans { 0.5 } else { 1.0 };
        let tint_rgba = [1.0, 1.0, 1.0, alpha];
        pkt.instances.push(InstanceRow {
            tint_rgba,
            ..InstanceRow::default()
        });
        let (x, y) = ((r % SIDE) as f64 * 300.0, (r / SIDE) as f64 * 300.0);
        pkt.world_translations_mm.push([x, y, 100.0]);
    }
    pkt
}

/// Near the first box; `pitch` 0 looks across the field, 1.4 looks down on a few boxes.
fn corner_camera(pitch_rad: f64) -> OrbitCamera {
    OrbitCamera {
        target_m: [0.3, 0.3, 0.1],
        distance_m: 1.2,
        pitch_rad,
        ..OrbitCamera::default()
    }
}

#[test]
fn chunks_tile_the_index_buffer_in_draw_order_and_stop_at_the_opaque_split() {
    let mut pkt = brick_field();
    let (extra, big) = (2 * CHUNK_INDICES + 6, pkt.row_spans[0].idx[1]);
    pkt.indices.splice(0..0, (0..extra).map(|i| i % 8));
    for sp in &mut pkt.row_spans {
        sp.idx = [sp.idx[0] + extra, sp.idx[1] + extra];
    }
    pkt.row_spans[0].idx[0] = 0;
    pkt.opaque_index_count += extra;
    let (chunks, opaque) = build_chunks(&pkt, pkt.opaque_index_count).unwrap();
    assert_eq!(chunks.len(), SIDE * SIDE + 2);
    assert_eq!(chunks[1].count, CHUNK_INDICES);
    assert_eq!(chunks[2].count, big + 6);
    assert_eq!(chunks[opaque as usize].first, pkt.opaque_index_count);
    assert!(
        chunks
            .windows(2)
            .all(|w| w[0].first + w[0].count == w[1].first)
    );
    assert!(build_chunks(&pkt, pkt.opaque_index_count + 3).is_none());
    let sparse = ScenePacket {
        indices: [0, 1, 2].repeat(64),
        row_spans: (0..64)
            .map(|r| RowSpan {
                idx: [3 * r, 3 * r + 3],
                ..RowSpan::default()
            })
            .collect(),
        instances: vec![InstanceRow::default(); 64],
        ..pkt.clone()
    };
    assert!(
        build_chunks(&sparse, 192).is_none(),
        "chunks under 32 indices are not culled"
    );
    pkt.row_spans.pop();
    assert!(build_chunks(&pkt, pkt.opaque_index_count).is_none());
}

#[test]
fn gpu_culling_draws_fewer_indices_and_leaves_the_picture_unchanged() {
    let Ok(rd) = RenderDevice::open_headless() else {
        return;
    };
    let (pkt, cp) = (brick_field(), CPlane::world_xy());
    let bg = ThemeTokens::wood_light().viewport_bg;
    let uncull = ScenePacket {
        row_spans: Vec::new(),
        ..pkt.clone()
    };
    for (pitch, st) in [0.0, 1.4]
        .map(|p| [(p, DisplayStyle::Shaded), (p, DisplayStyle::Arctic)])
        .concat()
    {
        let cam = corner_camera(pitch);
        let render = |p: &ScenePacket| {
            render_scene_rgba8(&rd, p, &cam, &cp, 320, 200, bg, st, 1.0, None, None, true).unwrap()
        };
        assert!(
            render(&pkt) == render(&uncull),
            "{st:?} at pitch {pitch}: picture changed"
        );
    }

    let args = cull_args(&rd, &pkt, &corner_camera(1.4)).1;
    let (opaque, trans) = (args[0], args[5]);
    assert_eq!(
        args[7], opaque,
        "translucent indices follow the opaque ones"
    );
    assert!(opaque > 0 && opaque + trans < pkt.indices.len() as u32 / 10);
    assert!(args[10..20].iter().all(|&w| w == 0));

    let whole = OrbitCamera {
        target_m: [3.0, 3.0, 0.1],
        distance_m: 20.0,
        pitch_rad: 1.2,
        ..OrbitCamera::default()
    };
    let args = cull_args(&rd, &pkt, &whole).1;
    assert!(
        args[..10].iter().all(|&w| w == 0),
        "most survive: no compaction"
    );
    let (all, op) = (pkt.indices.len() as u32, pkt.opaque_index_count);
    assert_eq!(args[10..20], [op, 1, 0, 0, 0, all - op, 1, op, 0, 0]);
}

/// Encode the cull pass for `cam`; returns the compacted indices and the `24` argument words.
fn cull_args(rd: &RenderDevice, pkt: &ScenePacket, cam: &OrbitCamera) -> (Vec<u32>, Vec<u32>) {
    let mut gpu = SceneGpu::new(rd, wgpu::TextureFormat::Rgba8Unorm);
    gpu.upload(rd, pkt, cam.target_mm());
    let (cp, st) = (CPlane::world_xy(), DisplayStyle::Shaded);
    gpu.prepare_frame(rd, cam, &cp, 320, 200, st, 1.0, None, None);
    assert!(gpu.cull.active());
    let bytes = 4 * pkt.indices.len() as u64;
    let read = |size| {
        rd.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cull-read"),
            size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        })
    };
    let (out, args) = (read(bytes), read(96));
    let mut enc = rd.device.create_command_encoder(&Default::default());
    gpu.cull.encode(&mut enc);
    enc.copy_buffer_to_buffer(&gpu.cull.out_buf, 0, &out, 0, bytes);
    enc.copy_buffer_to_buffer(&gpu.cull.args_buf, 0, &args, 0, 96);
    rd.queue.submit(Some(enc.finish()));
    let words = |b| bytemuck::cast_slice(&map_buffer_sync(&rd.device, b).unwrap()).to_vec();
    (words(&out), words(&args))
}

/// `90,000` rows of 12 stacked triangles: `352` blocks of `256` chunks, so each scan thread sums two.
#[test]
fn multi_block_scan_compacts_rows_in_order_across_scan_slices() {
    let Ok(rd) = RenderDevice::open_headless() else {
        return;
    };
    let (side, tri) = (300u32, [[0.0, 0.0, 0.0], [8.0, 0.0, 0.0], [0.0, 8.0, 0.0]]);
    let tpl = brick_field().vertices[0];
    let first_trans = side * side - 3 * side;
    let mut pkt = ScenePacket {
        revision: 1,
        geom_revision: 1,
        has_translucent: true,
        opaque_index_count: 36 * first_trans,
        ..ScenePacket::default()
    };
    for r in 0..side * side {
        let v = tri.map(|position| GpuVertex {
            position,
            object_row: r,
            ..tpl
        });
        pkt.vertices.extend(v);
        pkt.indices.extend([3 * r, 3 * r + 1, 3 * r + 2].repeat(12));
        pkt.row_spans.push(RowSpan {
            idx: [36 * r, 36 * r + 36],
            ..RowSpan::default()
        });
        let alpha = if r >= first_trans { 0.5 } else { 1.0 };
        pkt.instances.push(InstanceRow {
            tint_rgba: [1.0, 1.0, 1.0, alpha],
            ..InstanceRow::default()
        });
        let (x, y) = (f64::from(r % side) * 10.0, f64::from(r / side) * 10.0);
        pkt.world_translations_mm.push([x, y, 0.0]);
    }
    let cam = OrbitCamera {
        target_m: [1.5, 2.5, 0.0],
        distance_m: 1.2,
        pitch_rad: 1.5,
        ..OrbitCamera::default()
    };
    let (out, args) = cull_args(&rd, &pkt, &cam);
    let (opaque, total) = (args[0], args[0] + args[5]);
    let rows: Vec<u32> = out[..total as usize].chunks(3).map(|t| t[0] / 3).collect();
    assert!(
        out[..total as usize]
            .chunks(3)
            .all(|t| t[0] % 3 == 0 && t[1..] == [t[0] + 1, t[0] + 2])
    );
    assert!(rows.windows(2).all(|w| w[0] <= w[1]), "draw order kept");
    assert!(rows[0] < 256 * 256 && rows[rows.len() - 1] >= first_trans);
    let mut split = rows.iter().enumerate();
    assert!(split.all(|(i, &r)| (r >= first_trans) == (3 * i as u32 >= opaque)));
    assert!(args[10..20].iter().all(|&w| w == 0));
    let bg = ThemeTokens::wood_light().viewport_bg;
    let uncull = ScenePacket {
        row_spans: Vec::new(),
        ..pkt.clone()
    };
    let (cp, st) = (CPlane::world_xy(), DisplayStyle::Shaded);
    let render = |p: &ScenePacket| {
        render_scene_rgba8(&rd, p, &cam, &cp, 320, 200, bg, st, 1.0, None, None, false).unwrap()
    };
    assert!(render(&pkt) == render(&uncull), "picture changed");
}

/// Devices opened, used and dropped on many threads at once must not crash the Vulkan loader.
#[test]
fn headless_devices_open_on_many_threads_at_once() {
    if RenderDevice::open_headless().is_err() {
        return;
    }
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                let rd = RenderDevice::open_headless().unwrap();
                CullPass::new(&rd.device);
            });
        }
    });
}

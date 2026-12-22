//! Ignored GPU benchmark: splats vs compute (`u64`, `u32`) with LOD off and on, on a synthetic
//! octree terrain. `LAIKA_BENCH_POINTS=10,50` (millions), `LAIKA_BENCH_ADAPTER=nvidia|intel`,
//! `LAIKA_BENCH_FRAMES=30`; run with `--ignored --nocapture`. Times are GPU timestamps around one
//! whole frame (clear, LOD, raster, resolve, EDL), median of the timed frames.

use crate::device::{DisplayStyle, MAX_GPU_BUFFER_BYTES, RenderDevice, RenderOptions};
use crate::packet::ScenePacket;
use crate::pick::map_buffer_sync;
use crate::points_cs::{PointLod, PointPath, PointRasterMode};
use crate::points_cs_pipes::POINT_RASTER_FEATURES;
use crate::points_test_util::{TestFrame, camera};
use laika_viewer_mesh::{CloudNode, InstanceRow, MarkerDot, NO_PARENT, morton_shuffle};

const EXTENT_MM: f32 = 200_000.0;
const NODE_POINTS: usize = 16_384;

fn hash(mut x: u64) -> u64 {
    x = (x ^ (x >> 33)).wrapping_mul(0xff51_afd7_ed55_8ccd);
    x = (x ^ (x >> 33)).wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    x ^ (x >> 33)
}

fn unit(seed: u64) -> f32 {
    (hash(seed) >> 40) as f32 / (1_u64 << 24) as f32
}

/// A Potree-like quadtree over a `200 m` terrain: level `l` has `4^l` nodes of `16,384` points,
/// the last level takes the remainder, and every node is Morton-shuffled.
fn terrain(total: usize) -> ScenePacket {
    let mut markers = Vec::with_capacity(total);
    let mut nodes = Vec::new();
    let radius = -(EXTENT_MM * EXTENT_MM / total as f32).sqrt();
    let mut level = 0_u32;
    while markers.len() < total {
        let side = 1_usize << level;
        let left = total - markers.len();
        let per = if left > side * side * NODE_POINTS * 5 / 4 {
            NODE_POINTS
        } else {
            left.div_ceil(side * side)
        };
        let cell = EXTENT_MM / side as f32;
        let level_first = nodes.len()
            - if level == 0 {
                0
            } else {
                (side / 2) * (side / 2)
            };
        for n in 0..side * side {
            let (cx, cy) = ((n % side) as f32 * cell, (n / side) as f32 * cell);
            let first = markers.len();
            for k in 0..per.min(total - markers.len()) {
                let s = (first + k) as u64 * 2;
                let (x, y) = (
                    cx + unit(s) * cell - EXTENT_MM / 2.0,
                    cy + unit(s + 1) * cell - EXTENT_MM / 2.0,
                );
                let z = 6_000.0 * (x * 4.0e-5).sin() * (y * 3.0e-5).cos() + 400.0 * unit(s ^ 77);
                let g = (110.0 + z * 0.012).clamp(0.0, 255.0) as u8;
                markers.push(MarkerDot {
                    position: [x, y, z],
                    radius_px: radius,
                    color_rgba: u32::from_le_bytes([g / 2 + 40, g, 90, 255]),
                    normal_oct: 0x8000_8001,
                    object_row: 0,
                    sub_id: markers.len() as u32,
                });
            }
            morton_shuffle(&mut markers[first..], first as u64);
            let parent = if level == 0 {
                NO_PARENT
            } else {
                let (px, py) = ((n % side) / 2, (n / side) / 2);
                (level_first + py * (side / 2) + px) as u32
            };
            let count = (markers.len() - first) as u32;
            let spacing_mm = cell / (per as f32).sqrt();
            nodes.push(CloudNode {
                first: first as u32,
                count,
                parent,
                level,
                spacing_mm,
            });
        }
        level += 1;
    }
    ScenePacket {
        doc_id: 99,
        revision: 1,
        geom_revision: 1,
        has_point_cloud: true,
        markers,
        cloud_nodes: nodes,
        instances: vec![InstanceRow::default()],
        world_translations_mm: vec![[0.0; 3]],
        ..ScenePacket::default()
    }
}

fn open(adapter_name: &str) -> (RenderDevice, String) {
    let inst = &crate::device::HEADLESS_INSTANCE;
    let adapters = pollster::block_on(inst.enumerate_adapters(wgpu::Backends::all()));
    let adapter = adapters
        .into_iter()
        .find(|a| a.get_info().name.to_lowercase().contains(adapter_name))
        .unwrap();
    let al = adapter.limits();
    let mut limits = wgpu::Limits::default().using_resolution(al.clone());
    limits.max_buffer_size = al.max_buffer_size.min(MAX_GPU_BUFFER_BYTES);
    limits.max_storage_buffer_binding_size =
        al.max_storage_buffer_binding_size.min(MAX_GPU_BUFFER_BYTES);
    let ts = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: adapter.features() & (POINT_RASTER_FEATURES | ts),
        required_limits: limits,
        ..Default::default()
    }))
    .unwrap();
    (
        RenderDevice::from_parts(device, queue),
        adapter.get_info().name,
    )
}

/// Median GPU milliseconds of `frames` frames.
fn time_frames(
    frame: &mut TestFrame,
    pkt: &ScenePacket,
    opts: &RenderOptions,
    frames: usize,
) -> f64 {
    let rd = frame.rd.clone();
    let qs = rd.device.create_query_set(&wgpu::QuerySetDescriptor {
        label: Some("pts-bench"),
        ty: wgpu::QueryType::Timestamp,
        count: 2,
    });
    let usage = wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC;
    let resolve = rd.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 16,
        usage,
        mapped_at_creation: false,
    });
    let read_usage = wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ;
    let read = rd.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 16,
        usage: read_usage,
        mapped_at_creation: false,
    });
    let cam = camera(260.0, -2.2, 0.75);
    let mut ms = Vec::new();
    for i in 0..frames + 10 {
        let mut enc = rd.device.create_command_encoder(&Default::default());
        enc.write_timestamp(&qs, 0);
        frame.encode(&mut enc, pkt, &cam, opts);
        enc.write_timestamp(&qs, 1);
        enc.resolve_query_set(&qs, 0..2, &resolve, 0);
        enc.copy_buffer_to_buffer(&resolve, 0, &read, 0, 16);
        rd.queue.submit(Some(enc.finish()));
        let raw = map_buffer_sync(&rd.device, &read).unwrap();
        let t = |k: usize| u64::from_le_bytes(raw[8 * k..8 * k + 8].try_into().unwrap());
        if i >= 10 {
            ms.push(
                t(1).saturating_sub(t(0)) as f64
                    * f64::from(rd.queue.get_timestamp_period())
                    * 1.0e-6,
            );
        }
    }
    ms.sort_by(f64::total_cmp);
    ms[ms.len() / 2]
}

#[test]
#[ignore = "benchmark: needs a GPU, minutes and gigabytes"]
fn points_benchmark() {
    let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_owned());
    let adapter = env("LAIKA_BENCH_ADAPTER", "nvidia").to_lowercase();
    let frames: usize = env("LAIKA_BENCH_FRAMES", "30").parse().unwrap();
    let (rd, name) = open(&adapter);
    println!(
        "adapter: {name}, u64 atomics: {}",
        rd.device.features().contains(POINT_RASTER_FEATURES)
    );
    for millions in env("LAIKA_BENCH_POINTS", "10").split(',') {
        let total = millions.trim().parse::<usize>().unwrap() * 1_000_000;
        let mut pkt = terrain(total);
        let mut frame = TestFrame::new(rd.clone(), 1920, 1080);
        let base = RenderOptions {
            style: DisplayStyle::Shaded,
            show_grid: false,
            ..RenderOptions::default()
        };
        frame.composer.section.edl.points.mode = PointRasterMode::Compute32;
        frame.render(&pkt, &camera(260.0, -2.2, 0.75), &base);
        pkt.markers = Vec::new();
        pkt.cloud_nodes = Vec::new();
        let mut modes = vec![
            (PointRasterMode::Splat, false),
            (PointRasterMode::Compute32, false),
        ];
        modes.push((PointRasterMode::Compute32, true));
        if frame.composer.section.edl.points.supports_u64() {
            modes.extend([
                (PointRasterMode::Compute64, false),
                (PointRasterMode::Compute64, true),
            ]);
        }
        for size in [0.25_f32, 1.0] {
            let opts = RenderOptions {
                point_size: size,
                ..base
            };
            for &(mode, lod) in &modes {
                let points = &mut frame.composer.section.edl.points;
                points.mode = mode;
                points.lod = PointLod {
                    enabled: lod,
                    ..PointLod::default()
                };
                let ms = time_frames(&mut frame, &pkt, &opts, frames);
                // Untimed frame with counters: LOD-selected points and points in kept batches.
                let path = frame.composer.section.edl.points.last_path();
                let (mut lod_pts, mut kept) = (total as u64, total as u64);
                if path != PointPath::Splat {
                    frame.composer.section.edl.points.stats = true;
                    frame.render(&pkt, &camera(260.0, -2.2, 0.75), &opts);
                    let s = frame.stats();
                    (lod_pts, kept) = (u64::from(s[5]), u64::from(s[3]) * 128);
                    frame.composer.section.edl.points.stats = false;
                }
                let m = |n: u64| n as f64 * 1.0e-6;
                let (lod_m, kept_m) = (m(lod_pts), m(kept));
                println!(
                    "| {millions}M | {size} | {path:?} | {lod} | {lod_m:.2}M | ≤{kept_m:.2}M | {ms:.2} |"
                );
            }
        }
    }
}

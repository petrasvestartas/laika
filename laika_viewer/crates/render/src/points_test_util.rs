//! Shared fixtures for the compute point tests: synthetic clouds, a reusable offscreen frame
//! whose `FrameComposer` can switch rasterizers, and statistics readback.

use crate::composer::FrameComposer;
use crate::device::{MAX_GPU_BUFFER_BYTES, RenderDevice, RenderOptions};
use crate::packet::ScenePacket;
use crate::pick::map_buffer_sync;
use crate::points_cs_pipes::POINT_RASTER_FEATURES;
use crate::snapshot::{create_depth_texture, create_tex_2d};
use laika_viewer_geometry::{CPlane, OrbitCamera};
use laika_viewer_mesh::{InstanceRow, MarkerDot, morton_shuffle};
use laika_viewer_model::Rgba8;
use std::sync::OnceLock;

/// One label-free device for every compute point test. Parallel tests naming many buffers raced
/// inside the Vulkan loader's `vkSetDebugUtilsObjectNameEXT` (intermittent `SIGSEGV`), so this
/// instance skips debug labels and validation, and the tests share it. `None` without an adapter
/// (GPU-less CI): the tests then return early, like the other GPU tests.
pub fn shared_device() -> Option<RenderDevice> {
    static DEVICE: OnceLock<Option<RenderDevice>> = OnceLock::new();
    DEVICE.get_or_init(open_quiet).clone()
}

fn open_quiet() -> Option<RenderDevice> {
    let inst = wgpu::Instance::new(wgpu::InstanceDescriptor {
        flags: wgpu::InstanceFlags::empty(),
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = pollster::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .ok()?;
    let al = adapter.limits();
    let mut limits = wgpu::Limits::default().using_resolution(al.clone());
    limits.max_buffer_size = al.max_buffer_size.min(MAX_GPU_BUFFER_BYTES);
    limits.max_storage_buffer_binding_size =
        al.max_storage_buffer_binding_size.min(MAX_GPU_BUFFER_BYTES);
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: adapter.features() & POINT_RASTER_FEATURES,
        required_limits: limits,
        ..Default::default()
    }))
    .ok()?;
    Some(RenderDevice::from_parts(device, queue))
}

/// `side²` points on a `side × spacing` wavy sheet centred on the origin, as one cloud row.
pub fn wave_cloud(side: usize, spacing: f32, row: u32, seed: u32) -> Vec<MarkerDot> {
    let half = side as f32 * spacing * 0.5;
    let mut out = Vec::with_capacity(side * side);
    for j in 0..side {
        for i in 0..side {
            let (x, y) = (i as f32 * spacing - half, j as f32 * spacing - half);
            let z = 60.0 * (x * 0.004 + seed as f32).sin() * (y * 0.003).cos();
            let c = [
                (i * 255 / side) as u8,
                (j * 255 / side) as u8,
                (seed * 70 % 255) as u8,
                255,
            ];
            out.push(MarkerDot {
                position: [x, y, z],
                radius_px: -spacing,
                color_rgba: u32::from_le_bytes(c),
                normal_oct: 0x8000_8001,
                object_row: row,
                sub_id: (j * side + i) as u32,
            });
        }
    }
    morton_shuffle(&mut out, u64::from(seed));
    out
}

/// Three rows: a cloud, a second cloud rotated, scaled and shifted into it, and two CAD points.
pub fn two_clouds(side: usize) -> ScenePacket {
    let mut markers = wave_cloud(side, 4.0, 0, 1);
    markers.extend(wave_cloud(side, 3.0, 1, 2));
    for (k, p) in [[-80.0, 10.0, 90.0], [70.0, -40.0, 120.0]]
        .into_iter()
        .enumerate()
    {
        markers.push(MarkerDot {
            position: p,
            radius_px: 4.0,
            color_rgba: 0xff20_40e0,
            normal_oct: 0x8000_8000,
            object_row: 2,
            sub_id: k as u32,
        });
    }
    let (c, s) = (0.8_f32, 0.6_f32);
    let rotated = InstanceRow {
        model: [
            1.2 * c,
            1.2 * s,
            0.0,
            0.0,
            -1.2 * s,
            1.2 * c,
            0.0,
            0.0,
            0.0,
            0.0,
            1.2,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
        ],
        entity_slot: 2,
        ..InstanceRow::default()
    };
    let slot = |entity_slot| InstanceRow {
        entity_slot,
        ..InstanceRow::default()
    };
    ScenePacket {
        doc_id: 1,
        revision: 1,
        geom_revision: 1,
        has_point_cloud: true,
        markers,
        instances: vec![slot(1), rotated, slot(3)],
        world_translations_mm: vec![[0.0; 3], [30.0, 20.0, 15.0], [0.0; 3]],
        ..ScenePacket::default()
    }
}

/// A camera at `distance_m` looking at the origin from yaw `yaw` and pitch `pitch` (radians).
pub fn camera(distance_m: f64, yaw: f64, pitch: f64) -> OrbitCamera {
    OrbitCamera {
        target_m: [0.0; 3],
        distance_m,
        yaw_rad: yaw,
        pitch_rad: pitch,
        ..OrbitCamera::default()
    }
}

/// A reusable offscreen frame; `composer.section.edl.points` selects the rasterizer.
pub struct TestFrame {
    pub rd: RenderDevice,
    pub composer: FrameComposer,
    pub size: [u32; 2],
    color: wgpu::Texture,
    color_v: wgpu::TextureView,
    depth_v: wgpu::TextureView,
    readback: wgpu::Buffer,
}

impl TestFrame {
    pub fn new(rd: RenderDevice, w: u32, h: u32) -> Self {
        let fmt = wgpu::TextureFormat::Rgba8Unorm;
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        let color = create_tex_2d(&rd.device, "pts-test-color", w, h, fmt, usage);
        let depth = create_depth_texture(&rd.device, w, h);
        let readback = rd.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("pts-test-readback"),
            size: u64::from(w * 4).div_ceil(256) * 256 * u64::from(h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            composer: FrameComposer::new(&rd, fmt),
            color_v: color.create_view(&Default::default()),
            depth_v: depth.create_view(&Default::default()),
            color,
            readback,
            size: [w, h],
            rd,
        }
    }

    /// Encode one frame without reading it back (benchmarks wrap this in timestamps).
    pub fn encode(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        pkt: &ScenePacket,
        cam: &OrbitCamera,
        opts: &RenderOptions,
    ) {
        let bg = Rgba8::new(242, 242, 240, 255);
        let (cv, dv) = (&self.color_v, &self.depth_v);
        let cp = CPlane::world_xy();
        self.composer.encode_cad_frame(
            &self.rd, enc, pkt, cv, dv, cam, &cp, self.size, 1.0, bg, opts, None,
        );
    }

    /// Render one frame and return tightly packed `RGBA8` rows.
    pub fn render(
        &mut self,
        pkt: &ScenePacket,
        cam: &OrbitCamera,
        opts: &RenderOptions,
    ) -> Vec<u8> {
        let [w, h] = self.size;
        let bpr = (w * 4).div_ceil(256) * 256;
        let mut enc = self.rd.device.create_command_encoder(&Default::default());
        self.encode(&mut enc, pkt, cam, opts);
        enc.copy_texture_to_buffer(
            self.color.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bpr),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.rd.queue.submit(Some(enc.finish()));
        let raw = map_buffer_sync(&self.rd.device, &self.readback).unwrap();
        raw.chunks(bpr as usize)
            .flat_map(|r| &r[..(w * 4) as usize])
            .copied()
            .collect()
    }

    /// The compute statistics of the last frame (`PointRaster::stats` must be on).
    pub fn stats(&self) -> [u32; 8] {
        let src = self.composer.section.edl.points.stats_buffer().unwrap();
        let dst = self.rd.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("pts-stats-readback"),
            size: 32,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self.rd.device.create_command_encoder(&Default::default());
        enc.copy_buffer_to_buffer(src, 0, &dst, 0, 32);
        self.rd.queue.submit(Some(enc.finish()));
        let raw = map_buffer_sync(&self.rd.device, &dst).unwrap();
        core::array::from_fn(|i| u32::from_le_bytes(raw[4 * i..4 * i + 4].try_into().unwrap()))
    }
}

/// Number of differing pixels between two `RGBA8` images.
pub fn diff_pixels(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4).zip(b.chunks(4)).filter(|(p, q)| p != q).count()
}

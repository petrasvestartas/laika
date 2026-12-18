//! GPU buffers of the compute point rasterizer: per-chunk positions and batches, the node table
//! and its LOD flags, kept-batch lists and indirect arguments, the per-pixel `(id, depth)` buffer,
//! statistics, and cached bind groups.

use crate::device::RenderDevice;
use crate::pipelines::{empty_buf, upload_or_dummy};
use crate::points_cs_data::{MAX_LEVELS, PointTables, chunk_positions};
use crate::points_cs_pipes::{PointPipes, bind_group};
use crate::scene_gpu::SceneGpu;
use laika_viewer_mesh::MarkerDot;

/// Marker chunks bound by one resolve draw (`points_resolve.wgsl` `dots0..dots3`).
pub const RESOLVE_SLOTS: usize = 4;
pub const STAT_SLOTS: u64 = 8;

pub struct ChunkGpu {
    pub pos: wgpu::Buffer,
    pub batches: wgpu::Buffer,
    pub params: wgpu::Buffer,
    /// `[0]` = kept batches this frame, then their indices (`points_compact.wgsl`).
    pub kept: wgpu::Buffer,
    /// Indirect `(x, y, 1)` workgroup counts of the raster dispatch.
    pub args: wgpu::Buffer,
    pub count: u32,
}

/// Cached bind groups, rebuilt when a bound buffer or the depth view changes.
#[derive(Default)]
pub struct PointBindings {
    key: Vec<wgpu::Buffer>,
    depth: Option<wgpu::TextureView>,
    pub frame: Option<wgpu::BindGroup>,
    pub lod: Option<wgpu::BindGroup>,
    pub raster: Vec<wgpu::BindGroup>,
    pub compact: Vec<wgpu::BindGroup>,
    pub resolve: Vec<wgpu::BindGroup>,
}

pub struct PointBuffers {
    pub chunks: Vec<ChunkGpu>,
    pub nodes: wgpu::Buffer,
    pub flags: wgpu::Buffer,
    pub stats: wgpu::Buffer,
    pub lod_params: wgpu::Buffer,
    pub resolve_params: Vec<wgpu::Buffer>,
    pub pix: wgpu::Buffer,
    pub size: [u32; 2],
    pub level_start: [u32; MAX_LEVELS + 1],
    pub splat_runs: Vec<[u32; 2]>,
    pub chunk_len: usize,
    pub raster_flags: u32,
    dummy: wgpu::Buffer,
    pub bind: PointBindings,
}

/// Largest buffer the device lets one storage binding see.
pub fn storage_cap(dev: &wgpu::Device) -> u64 {
    let l = dev.limits();
    l.max_storage_buffer_binding_size.min(l.max_buffer_size)
}

fn storage(dev: &wgpu::Device, label: &str, bytes: u64) -> wgpu::Buffer {
    let usage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC;
    empty_buf(dev, label, usage, bytes.max(16))
}

fn uniform(dev: &wgpu::Device, label: &str, bytes: u64) -> wgpu::Buffer {
    empty_buf(dev, label, wgpu::BufferUsages::UNIFORM, bytes)
}

impl PointBuffers {
    /// Upload `tables`, or `None` when a table would not fit one storage binding.
    pub fn upload(
        rd: &RenderDevice,
        t: PointTables,
        dots: &[MarkerDot],
        chunk_len: usize,
    ) -> Option<Self> {
        let (dev, cap) = (&rd.device, storage_cap(&rd.device));
        let ro = wgpu::BufferUsages::STORAGE;
        let fits = |n: usize, elem: u64| (n as u64).saturating_mul(elem) <= cap;
        if !fits(t.nodes.len(), 48)
            || !fits(chunk_len, 12)
            || t.chunk_batches.iter().any(|b| !fits(b.len() + 1, 32))
        {
            return None;
        }
        let indirect = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT;
        let mut chunks = Vec::with_capacity(t.chunk_batches.len());
        for (k, list) in t.chunk_batches.iter().enumerate() {
            if list.is_empty() {
                continue;
            }
            let pos = upload_or_dummy(dev, "pts-pos", &chunk_positions(dots, k, chunk_len), ro, 16);
            let params = uniform(dev, "pts-raster-ubo", 32);
            let base = (k * chunk_len) as u32;
            rd.queue
                .write_buffer(&params, 8, bytemuck::cast_slice(&[list.len() as u32, base]));
            chunks.push(ChunkGpu {
                pos,
                batches: upload_or_dummy(dev, "pts-batches", list, ro, 32),
                params,
                kept: storage(dev, "pts-kept", 4 * (list.len() as u64 + 1)),
                args: empty_buf(dev, "pts-args", indirect, 16),
                count: list.len() as u32,
            });
        }
        let groups = dots
            .len()
            .div_ceil(chunk_len)
            .div_ceil(RESOLVE_SLOTS)
            .max(1);
        Some(Self {
            chunks,
            nodes: upload_or_dummy(dev, "pts-nodes", &t.nodes, ro, 48),
            flags: storage(dev, "pts-flags", 4 * t.nodes.len() as u64),
            stats: storage(dev, "pts-stats", 4 * STAT_SLOTS),
            lod_params: uniform(dev, "pts-lod-ubo", 16 + 16 * 9),
            resolve_params: (0..groups)
                .map(|_| uniform(dev, "pts-resolve-ubo", 16))
                .collect(),
            pix: storage(dev, "pts-pix", 16),
            size: [0, 0],
            level_start: t.level_start,
            splat_runs: t.splat_runs,
            chunk_len,
            raster_flags: u32::MAX,
            dummy: storage(dev, "pts-dummy", 32),
            bind: PointBindings::default(),
        })
    }

    /// Resize the pixel buffer; `false` when `w × h × 8 B` exceeds one storage binding.
    pub fn resize(&mut self, rd: &RenderDevice, [w, h]: [u32; 2], marker_count: usize) -> bool {
        if self.size == [w, h] {
            return true;
        }
        let bytes = u64::from(w) * u64::from(h) * 8;
        if bytes > storage_cap(&rd.device) {
            return false;
        }
        self.pix = storage(&rd.device, "pts-pix", bytes);
        self.size = [w, h];
        self.raster_flags = u32::MAX;
        for (g, buf) in self.resolve_params.iter().enumerate() {
            let first = g * RESOLVE_SLOTS * self.chunk_len;
            let end = (first + RESOLVE_SLOTS * self.chunk_len).min(marker_count);
            let p = [w, first as u32, self.chunk_len as u32, end as u32];
            rd.queue.write_buffer(buf, 0, bytemuck::cast_slice(&p));
        }
        true
    }

    /// Write `size` and the per-frame flags into every chunk's raster uniform when they change.
    pub fn write_raster_flags(&mut self, rd: &RenderDevice, flags: u32) {
        if self.raster_flags != flags {
            for c in &self.chunks {
                rd.queue
                    .write_buffer(&c.params, 0, bytemuck::cast_slice(&self.size));
                rd.queue
                    .write_buffer(&c.params, 16, bytemuck::bytes_of(&flags));
            }
            self.raster_flags = flags;
        }
    }

    pub fn write_lod(&self, rd: &RenderDevice, budget: u32, spacing_px: f32, flags: u32) {
        let mut words = vec![
            budget,
            spacing_px.to_bits(),
            self.level_start[MAX_LEVELS],
            flags,
        ];
        words.extend(self.level_start);
        words.resize(4 + 4 * 9, self.level_start[MAX_LEVELS]);
        rd.queue
            .write_buffer(&self.lod_params, 0, bytemuck::cast_slice(&words));
    }

    /// Rebuild cached bind groups when a scene buffer, a marker chunk or the depth view changed.
    pub fn bind(
        &mut self,
        dev: &wgpu::Device,
        pipes: &PointPipes,
        gpu: &SceneGpu,
        depth: &wgpu::TextureView,
    ) {
        let mut key = vec![
            gpu.frame_buf.clone(),
            gpu.instance_buf.clone(),
            gpu.translation_buf.clone(),
            self.pix.clone(),
        ];
        key.extend(gpu.marker_chunks.iter().map(|(b, _)| b.clone()));
        if self.bind.key == key && self.bind.depth.as_ref() == Some(depth) {
            return;
        }
        let res = wgpu::Buffer::as_entire_binding;
        let group = |label, layout, list: &[wgpu::BindingResource<'_>]| {
            bind_group(dev, label, layout, list)
        };
        let frame = [
            res(&gpu.frame_buf),
            res(&gpu.instance_buf),
            res(&gpu.translation_buf),
        ];
        let tex = wgpu::BindingResource::TextureView(depth);
        let raster = self
            .chunks
            .iter()
            .map(|c| {
                let list = [
                    res(&c.params),
                    res(&self.pix),
                    res(&c.pos),
                    res(&c.batches),
                    res(&self.nodes),
                    res(&c.kept),
                    tex.clone(),
                ];
                group("pts-raster-bg", &pipes.raster_bgl, &list)
            })
            .collect();
        let compact = self
            .chunks
            .iter()
            .map(|c| {
                let list = [
                    res(&c.params),
                    res(&c.batches),
                    res(&self.nodes),
                    res(&self.flags),
                    res(&c.kept),
                    res(&c.args),
                    res(&self.stats),
                ];
                group("pts-compact-bg", &pipes.compact_bgl, &list)
            })
            .collect();
        let lod = [
            res(&self.lod_params),
            res(&self.nodes),
            res(&self.flags),
            res(&self.stats),
        ];
        let resolve = self
            .resolve_params
            .iter()
            .enumerate()
            .map(|(g, p)| {
                let mut list = vec![res(p), res(&self.pix)];
                for s in 0..RESOLVE_SLOTS {
                    let chunk = gpu.marker_chunks.get(g * RESOLVE_SLOTS + s);
                    list.push(res(chunk.map_or(&self.dummy, |(b, _)| b)));
                }
                group("pts-resolve-bg", &pipes.resolve_bgl, &list)
            })
            .collect();
        self.bind = PointBindings {
            frame: Some(group("pts-frame-bg", &pipes.frame_bgl, &frame)),
            lod: Some(group("pts-lod-bg", &pipes.lod_bgl, &lod)),
            raster,
            compact,
            resolve,
            key,
            depth: Some(depth.clone()),
        };
    }
}

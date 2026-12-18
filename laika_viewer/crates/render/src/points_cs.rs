//! `PointRaster`: compute-shader point-cloud rasterization (Schütz, Kerbl & Wimmer 2021) with a
//! GPU octree LOD. Devices with 64-bit atomics keep the nearest point per pixel with one
//! `atomicMax`; WebGPU uses a `u32` depth pass and an id pass. A full-screen resolve then writes
//! colour and depth, so EDL, section caps and ribbons treat the result like splats.

use crate::device::{RenderDevice, RenderOptions};
use crate::nurbs_pass::MAX_VBO_CHUNK_BYTES;
use crate::packet::ScenePacket;
use crate::points_cs_data::build_point_tables;
use crate::points_cs_gpu::{PointBuffers, storage_cap};
use crate::points_cs_pipes::PointPipes;
use crate::scene_gpu::SceneGpu;
use laika_viewer_mesh::MarkerDot;

/// Which rasterizer draws cloud points; `Auto` picks the fastest one the device supports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PointRasterMode {
    #[default]
    Auto,
    Splat,
    Compute64,
    Compute32,
}

/// The rasterizer that drew the cloud points of the last frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PointPath {
    #[default]
    Splat,
    Compute64,
    Compute32,
}

/// GPU LOD: refine a node while its point spacing exceeds `spacing_px`, within `budget` points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointLod {
    pub enabled: bool,
    pub budget: u32,
    pub spacing_px: f32,
}

impl Default for PointLod {
    fn default() -> Self {
        Self {
            enabled: true,
            budget: 12_000_000,
            spacing_px: 1.0,
        }
    }
}

/// Above this `RenderOptions::point_size`, `Auto` keeps hardware splats: every point then covers
/// a large pixel square, which the rasterizer's fixed-function units fill faster than a loop.
pub const AUTO_MAX_POINT_SIZE: f32 = 1.0;

/// Markers in one `128 MiB` marker chunk; positions and ids use the same chunks.
pub const CHUNK_POINTS: usize = MAX_VBO_CHUNK_BYTES / size_of::<MarkerDot>();

pub struct PointRaster {
    pub mode: PointRasterMode,
    pub lod: PointLod,
    /// Count batches and LOD selections into the statistics buffer (tests and benchmarks).
    pub stats: bool,
    pipes: PointPipes,
    pub(crate) bufs: Option<PointBuffers>,
    key: Option<[u64; 3]>,
    point_size: f32,
    last: PointPath,
}

impl PointRaster {
    pub fn new(
        dev: &wgpu::Device,
        fmt: wgpu::TextureFormat,
        scene_bgl: &wgpu::BindGroupLayout,
    ) -> Self {
        Self {
            mode: mode_from_env(),
            lod: PointLod::default(),
            stats: false,
            pipes: PointPipes::new(dev, fmt, scene_bgl),
            bufs: None,
            key: None,
            point_size: 1.0,
            last: PointPath::Splat,
        }
    }

    pub fn supports_u64(&self) -> bool {
        self.pipes.raster64.is_some()
    }

    pub fn last_path(&self) -> PointPath {
        self.last
    }

    /// Build and upload this geometry revision's tables when the compute path may run.
    pub fn prepare(&mut self, rd: &RenderDevice, pkt: &ScenePacket, opts: &RenderOptions) {
        self.point_size = opts.point_size;
        if self.wanted() == PointPath::Splat {
            return;
        }
        let changed = self.key.is_none_or(|[doc, geom, rev]| {
            doc != pkt.doc_id
                || geom != pkt.geom_revision
                || (pkt.geom_revision == 0 && (rev != pkt.revision || pkt.revision == 0))
        });
        if changed {
            self.key = Some([pkt.doc_id, pkt.geom_revision, pkt.revision]);
            self.bufs = build_point_tables(pkt, CHUNK_POINTS)
                .and_then(|t| PointBuffers::upload(rd, t, &pkt.markers, CHUNK_POINTS));
        }
    }

    /// Cloud points will be drawn as splats this frame (`prepare` has set the point size).
    pub(crate) fn wants_splats(&self) -> bool {
        self.wanted() == PointPath::Splat
    }

    fn wanted(&self) -> PointPath {
        let compute = if self.supports_u64() {
            PointPath::Compute64
        } else {
            PointPath::Compute32
        };
        match self.mode {
            PointRasterMode::Splat => PointPath::Splat,
            PointRasterMode::Auto if self.point_size > AUTO_MAX_POINT_SIZE => PointPath::Splat,
            PointRasterMode::Compute32 => PointPath::Compute32,
            PointRasterMode::Auto | PointRasterMode::Compute64 => compute,
        }
    }

    /// Record the LOD and raster dispatches. `false` means the caller draws splats instead.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn encode(
        &mut self,
        rd: &RenderDevice,
        enc: &mut wgpu::CommandEncoder,
        gpu: &SceneGpu,
        depth: &wgpu::TextureView,
        size: [u32; 2],
        depth_test: bool,
    ) -> bool {
        self.last = PointPath::Splat;
        let path = self.wanted();
        let usable = path != PointPath::Splat && markers_bindable(&rd.device, gpu);
        let Some(b) = self
            .bufs
            .as_mut()
            .filter(|b| usable && !b.chunks.is_empty())
        else {
            return false;
        };
        if !b.resize(rd, size, gpu.marker_count() as usize) {
            return false;
        }
        let flags = u32::from(depth_test) | u32::from(self.stats) << 1;
        b.write_raster_flags(rd, flags);
        let lod_flags = u32::from(self.lod.enabled) | u32::from(self.stats) << 1;
        b.write_lod(rd, self.lod.budget, self.lod.spacing_px, lod_flags);
        b.bind(&rd.device, &self.pipes, gpu, depth);
        let (Some(frame), Some(lod)) = (&b.bind.frame, &b.bind.lod) else {
            return false;
        };
        enc.clear_buffer(&b.pix, 0, None);
        for c in &b.chunks {
            enc.clear_buffer(&c.kept, 0, Some(4));
        }
        if self.stats {
            enc.clear_buffer(&b.stats, 0, None);
        }
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("points-cs"),
            timestamp_writes: None,
        });
        pass.set_bind_group(0, frame, &[]);
        pass.set_pipeline(&self.pipes.lod);
        pass.set_bind_group(1, lod, &[]);
        pass.dispatch_workgroups(1, 1, 1);
        // One thread per batch keeps the selected, shown, in-frustum ones and writes the
        // indirect raster size, so culled batches cost no raster workgroup at all.
        for (c, bg) in b.chunks.iter().zip(&b.bind.compact) {
            pass.set_bind_group(1, bg, &[]);
            pass.set_pipeline(&self.pipes.compact);
            let groups = c.count.div_ceil(128);
            let gx = groups.clamp(1, 32_768);
            pass.dispatch_workgroups(gx, groups.div_ceil(gx), 1);
            pass.set_pipeline(&self.pipes.args);
            pass.dispatch_workgroups(1, 1, 1);
        }
        let p = &self.pipes;
        let stages = match (path, &p.raster64) {
            (PointPath::Compute64, Some(r64)) => [Some(r64), None],
            _ => [Some(&p.depth32), Some(&p.id32)],
        };
        for pipe in stages.into_iter().flatten() {
            pass.set_pipeline(pipe);
            for (c, bg) in b.chunks.iter().zip(&b.bind.raster) {
                pass.set_bind_group(1, bg, &[]);
                pass.dispatch_workgroups_indirect(&c.args, 0);
            }
        }
        self.last = if stages[1].is_some() {
            PointPath::Compute32
        } else {
            PointPath::Compute64
        };
        true
    }

    /// Resolve the point buffer, then draw the splat-only marker runs (CAD `Point`s) on top.
    pub(crate) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, gpu: &'a SceneGpu) {
        let Some(b) = &self.bufs else {
            return;
        };
        pass.set_bind_group(0, gpu.frame_bind_group(), &[]);
        pass.set_pipeline(&self.pipes.resolve);
        for bg in &b.bind.resolve {
            pass.set_bind_group(1, bg, &[]);
            pass.draw(0..3, 0..1);
        }
        if b.splat_runs.is_empty() {
            return;
        }
        pass.set_pipeline(&gpu.point_pipe);
        let cl = b.chunk_len;
        for &[s, e] in &b.splat_runs {
            let (mut at, end) = (s as usize, e as usize);
            while at < end {
                let k = at / cl;
                let stop = end.min((k + 1) * cl);
                if let Some((buf, _)) = gpu.marker_chunks.get(k) {
                    pass.set_vertex_buffer(0, buf.slice(..));
                    pass.draw(0..4, (at - k * cl) as u32..(stop - k * cl) as u32);
                }
                at = stop;
            }
        }
    }

    /// Statistics: batches seen, LOD-skipped, culled, kept; `[5]` LOD points, `[6]` LOD nodes.
    pub fn stats_buffer(&self) -> Option<&wgpu::Buffer> {
        self.bufs.as_ref().map(|b| &b.stats)
    }
}

/// `true` when every marker chunk can be read as one storage binding by the resolve.
pub fn markers_bindable(dev: &wgpu::Device, gpu: &SceneGpu) -> bool {
    let cap = storage_cap(dev);
    gpu.marker_chunks
        .iter()
        .all(|(b, _)| b.usage().contains(wgpu::BufferUsages::STORAGE) && b.size() <= cap)
}

/// `LAIKA_POINT_RASTER=splat|compute|compute64|compute32` overrides `Auto` for benchmarks.
fn mode_from_env() -> PointRasterMode {
    match std::env::var("LAIKA_POINT_RASTER").as_deref() {
        Ok("splat") => PointRasterMode::Splat,
        Ok("compute64" | "compute") => PointRasterMode::Compute64,
        Ok("compute32") => PointRasterMode::Compute32,
        _ => PointRasterMode::Auto,
    }
}

//! `CullPass`: GPU frustum culling of `<= 1024`-triangle index chunks, compacted in draw order and
//! drawn with `draw_indexed_indirect`: compacted pair at bytes `0`/`20`, full-buffer pair at `40`/`60`.

use crate::packet::ScenePacket;
use crate::pass_util::{bind, cs_entry as entry};
use crate::pipelines::empty_buf;
use crate::shaders::CULL_WGSL;
use bytemuck::{Pod, Zeroable};
use wgpu::{BufferBindingType as B, BufferUsages as U};

/// Indices per chunk: `1024` whole triangles, so a chunk never splits one.
pub const CHUNK_INDICES: u32 = 3072;
const MAX_GROUPS: u32 = 65_535;
const IBO_USAGE: U = U::STORAGE.union(U::INDEX).union(U::COPY_SRC);

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct CullChunk {
    pub lo: [f32; 3],
    pub row: u32,
    pub hi: [f32; 3],
    pub first: u32,
    pub count: u32,
    pub pad: [u32; 3],
}

const _: () = assert!(core::mem::size_of::<CullChunk>() == 48);

/// Chunks sorted by first index with local-space bounds; `None` when spans do not tile `indices`
/// exactly, a chunk would straddle the opaque/translucent split, or chunks average under `32`
/// indices: testing one reads about `180 B`, more than drawing that many indices costs.
pub fn build_chunks(pkt: &ScenePacket, opaque: u32) -> Option<(Vec<CullChunk>, u32)> {
    if pkt.row_spans.len() != pkt.instances.len() || pkt.indices.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(pkt.row_spans.len());
    for (row, sp) in pkt.row_spans.iter().enumerate() {
        let (mut s, e) = (sp.idx[0], sp.idx[1]);
        while s < e {
            let n = (e - s).min(CHUNK_INDICES);
            let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
            for &i in pkt.indices.get(s as usize..(s + n) as usize)? {
                let p = pkt.vertices.get(i as usize)?.position;
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
            let row = u32::try_from(row).ok()?;
            out.push(CullChunk {
                lo,
                row,
                hi,
                first: s,
                count: n,
                pad: [0; 3],
            });
            s += n;
        }
    }
    out.sort_unstable_by_key(|c| c.first);
    let mut next = 0;
    for c in &out {
        if c.first != next {
            return None;
        }
        next += c.count;
    }
    let split = out.partition_point(|c| c.first < opaque);
    let on_edge = out.get(split).map_or(next, |c| c.first) == opaque;
    let dense = 32 * out.len() <= pkt.indices.len();
    (next as usize == pkt.indices.len() && on_edge && dense).then_some((out, split as u32))
}

pub(crate) fn groups(n: u32) -> (u32, u32) {
    (n.clamp(1, MAX_GROUPS), n.div_ceil(MAX_GROUPS).max(1))
}

pub struct CullPass {
    /// Off draws the full index buffer exactly as before; the picture is identical either way.
    pub enabled: bool,
    /// Off keeps frustum culling only (`OcclusionPass`); the picture is identical either way.
    pub occlusion: bool,
    pub(crate) supported: bool,
    max_binding: u64,
    pub(crate) frame_bgl: wgpu::BindGroupLayout,
    pub(crate) bgl: wgpu::BindGroupLayout,
    pub(crate) pipes: [wgpu::ComputePipeline; 3],
    pub(crate) params: wgpu::Buffer,
    chunk_buf: wgpu::Buffer,
    offset_buf: wgpu::Buffer,
    pub(crate) out_buf: wgpu::Buffer,
    pub(crate) args_buf: wgpu::Buffer,
    pub(crate) dispatch_buf: wgpu::Buffer,
    pub(crate) bgs: Option<BindGroups>,
    chunks: u32,
    index_bytes: u64,
}

impl CullPass {
    pub fn new(dev: &wgpu::Device) -> Self {
        let storage = |read_only| B::Storage { read_only };
        let (ro, rw, uni) = (storage(true), storage(false), B::Uniform);
        let frame_bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cull-frame-bgl"),
            entries: &[entry(0, uni), entry(1, ro), entry(2, ro)],
        });
        let bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cull-bgl"),
            entries: &[(0, uni), (1, ro), (2, ro), (3, rw), (4, rw), (5, rw)]
                .map(|(b, t)| entry(b, t)),
        });
        let layout = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cull-layout"),
            bind_group_layouts: &[Some(&frame_bgl), Some(&bgl)],
            immediate_size: 0,
        });
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cull.wgsl"),
            source: wgpu::ShaderSource::Wgsl(CULL_WGSL.into()),
        });
        let pipe = |entry_point| {
            dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry_point),
                layout: Some(&layout),
                module: &module,
                entry_point: Some(entry_point),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let lim = dev.limits();
        let (st, ind) = (U::STORAGE, U::INDIRECT);
        Self {
            enabled: true,
            occlusion: true,
            supported: lim.max_compute_workgroups_per_dimension >= MAX_GROUPS
                && lim.max_storage_buffers_per_shader_stage >= 7,
            max_binding: lim.max_storage_buffer_binding_size,
            frame_bgl,
            bgl,
            pipes: [pipe("cs_cull"), pipe("cs_scan"), pipe("cs_compact")],
            params: empty_buf(dev, "cull-params", U::UNIFORM, 32),
            chunk_buf: empty_buf(dev, "cull-chunks", st, 48),
            offset_buf: empty_buf(dev, "cull-offsets", st, 16),
            out_buf: empty_buf(dev, "cull-ibo", IBO_USAGE, 16),
            args_buf: empty_buf(dev, "cull-args", st | ind | U::COPY_SRC, ARGS_BYTES),
            dispatch_buf: empty_buf(dev, "cull-dispatch", ind, 36),
            bgs: None,
            chunks: 0,
            index_bytes: 0,
        }
    }

    pub fn active(&self) -> bool {
        self.enabled && self.bgs.is_some()
    }

    /// The `128` indirect argument words, read back by tests and benchmarks.
    pub fn args_buf(&self) -> &wgpu::Buffer {
        &self.args_buf
    }

    pub(crate) fn chunk_count(&self) -> u32 {
        self.chunks
    }

    /// Rebuild chunks after a geometry change; `bufs` = frame, instances, translations, indices.
    pub(crate) fn upload(
        &mut self,
        rd: &crate::device::RenderDevice,
        pkt: &ScenePacket,
        opaque: u32,
        bufs: [&wgpu::Buffer; 4],
    ) {
        (self.bgs, self.chunks) = (None, 0);
        let index_bytes = 4 * pkt.indices.len() as u64;
        if !self.supported || index_bytes > self.max_binding {
            return;
        }
        // `>= 32` indices a chunk keeps the `48 B` chunks within the index buffer's binding limit.
        let Some((chunks, opaque_chunks)) = build_chunks(pkt, opaque) else {
            return;
        };
        let (dev, q, n, st) = (&rd.device, &rd.queue, chunks.len() as u32, U::STORAGE);
        let grow = |buf: &mut wgpu::Buffer, label, usage, bytes: u64| {
            if buf.size() < bytes {
                *buf = empty_buf(dev, label, usage, bytes.next_power_of_two());
            }
        };
        grow(&mut self.chunk_buf, "cull-chunks", st, 48 * u64::from(n));
        grow(&mut self.offset_buf, "cull-offsets", st, offset_bytes(n));
        grow(&mut self.out_buf, "cull-ibo", IBO_USAGE, index_bytes);
        q.write_buffer(&self.chunk_buf, 0, bytemuck::cast_slice(&chunks));
        let params = [n, opaque_chunks, pkt.indices.len() as u32, opaque];
        q.write_buffer(&self.params, 0, bytemuck::cast_slice(&params));
        (self.chunks, self.index_bytes) = (n, index_bytes);
        self.rebind(dev, bufs);
    }

    /// Point the cached bind groups at `SceneGpu`'s current buffers.
    pub(crate) fn rebind(&mut self, dev: &wgpu::Device, bufs: [&wgpu::Buffer; 4]) {
        let [frame, instances, translations, indices] = bufs;
        if self.chunks == 0 || !self.supported {
            return;
        }
        let whole = |b: &wgpu::Buffer| b.size().min(self.max_binding);
        let frame_bg = dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cull-frame-bg"),
            layout: &self.frame_bgl,
            entries: &[
                bind(0, frame, frame.size()),
                bind(1, instances, whole(instances)),
                bind(2, translations, whole(translations)),
            ],
        });
        let n = u64::from(self.chunks);
        let bg = dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cull-bg"),
            layout: &self.bgl,
            entries: &[
                bind(0, &self.params, 32),
                bind(1, &self.chunk_buf, 48 * n),
                bind(2, indices, self.index_bytes),
                bind(3, &self.offset_buf, offset_bytes(self.chunks)),
                bind(4, &self.out_buf, self.index_bytes),
                bind(5, &self.args_buf, ARGS_BYTES),
            ],
        });
        self.bgs = Some((frame_bg, bg));
    }

    /// Record the cull, scan and compaction dispatches; the frame uniform must already be written.
    pub fn encode(&self, enc: &mut wgpu::CommandEncoder) {
        let Some(bgs) = self.bgs.as_ref().filter(|_| self.enabled) else {
            return;
        };
        enc.clear_buffer(&self.args_buf, 92, Some(4));
        let mut pass = begin(enc, bgs);
        let (gx, gy) = groups(self.chunks.div_ceil(256));
        pass.set_pipeline(&self.pipes[0]);
        pass.dispatch_workgroups(gx, gy, 1);
        pass.set_pipeline(&self.pipes[1]);
        pass.dispatch_workgroups(1, 1, 1);
        drop(pass);
        self.compact(enc, bgs);
    }

    /// Copy the kept chunks' indices in draw order, sized by the scan's dispatch words.
    pub(crate) fn compact(&self, enc: &mut wgpu::CommandEncoder, bgs: &BindGroups) {
        // A buffer cannot be both the indirect source and a writable binding of one dispatch.
        enc.copy_buffer_to_buffer(&self.args_buf, 80, &self.dispatch_buf, 0, 12);
        let mut pass = begin(enc, bgs);
        pass.set_pipeline(&self.pipes[2]);
        pass.dispatch_workgroups_indirect(&self.dispatch_buf, 0);
    }
}

/// Per-chunk offsets, block sums (`256` chunks a block), the visible chunk list and last frame's
/// occlusion visibility.
fn offset_bytes(n: u32) -> u64 {
    4 * (3 * u64::from(n) + u64::from(n.div_ceil(256)))
}

/// `128` argument words: frustum draws and dispatches, then the occlusion ones.
pub(crate) const ARGS_BYTES: u64 = 512;
pub(crate) type BindGroups = (wgpu::BindGroup, wgpu::BindGroup);

pub(crate) fn begin<'a>(
    enc: &'a mut wgpu::CommandEncoder,
    bgs: &BindGroups,
) -> wgpu::ComputePass<'a> {
    let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
        label: Some("gpu-cull"),
        timestamp_writes: None,
    });
    pass.set_bind_group(0, &bgs.0, &[]);
    pass.set_bind_group(1, &bgs.1, &[]);
    pass
}

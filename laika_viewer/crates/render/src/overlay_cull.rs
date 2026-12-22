//! `OverlayCull`: GPU culling of strokes, markers and NURBS curve segments in `<= 256`-item
//! chunks (`overlay_chunks.rs`) against the padded frustum and, where depth hides overlays, an ink
//! pyramid of this frame's final depth (`overlay_cull.wgsl`). Overlays are drawn after depth is
//! final, so a culled chunk is one whose every fragment would be discarded: the picture is the same
//! with culling on or off. Draws pull kept ids (`overlay_draw.rs`); a slot that keeps nearly
//! everything draws its whole page instead.

use crate::cull::{BindGroups, CullPass, begin, groups};
use crate::device::{DisplayStyle, RenderDevice};
use crate::hzb::HzbPass;
use crate::overlay_chunks::OverlaySlot;
use crate::overlay_draw::OverlayDraw;
use crate::overlay_sync::{OverlayFrame, RowBox, WorldRow, frustum_work};
use crate::pass_util::cs_entry as entry;
use crate::pipelines::empty_buf;
use crate::scene_gpu::SceneGpu;
use crate::shaders::OVERLAY_CULL_WGSL;
use wgpu::{BufferBindingType as B, BufferUsages as U};

/// Below this many items the dispatches cost more than drawing everything.
pub const OVERLAY_MIN_ITEMS: u32 = 8_192;
/// Below this many items the ink pyramid costs more than the overlays it can hide.
pub const OVERLAY_HZB_MIN_ITEMS: u32 = 32_768;
pub(crate) const ARGS_BYTES: u64 = 512;
/// Kept chunks one compaction workgroup copies (`cull.wgsl`).
const PER_GROUP: u32 = 8;
/// Byte offset of slot `s`'s culled draw; its full draw follows `16 B` later.
pub const fn slot_args(s: usize) -> u64 {
    4 * (24 + 8 * s as u64)
}

pub struct OverlayCull {
    /// Off draws every overlay exactly as before; the picture is identical either way.
    pub enabled: bool,
    /// Off keeps frustum culling only; the picture is identical either way.
    pub occlusion: bool,
    pub min_items: u32,
    pub hzb_min_items: u32,
    pub(crate) supported: bool,
    pub(crate) max_binding: u64,
    pub(crate) frame_bgl: wgpu::BindGroupLayout,
    pub(crate) bgl: wgpu::BindGroupLayout,
    pub(crate) pipes: [wgpu::ComputePipeline; 3],
    pub(crate) hzb: HzbPass,
    pub(crate) no_hzb: wgpu::BindGroup,
    pub(crate) params: wgpu::Buffer,
    pub(crate) chunk_buf: wgpu::Buffer,
    pub(crate) offset_buf: wgpu::Buffer,
    pub(crate) slot_buf: wgpu::Buffer,
    pub(crate) visible_buf: wgpu::Buffer,
    pub(crate) args_buf: wgpu::Buffer,
    pub(crate) slots: Vec<OverlaySlot>,
    pub(crate) chunks: u32,
    /// Items per kind: strokes, markers, curve segments.
    pub(crate) items: [u32; 3],
    pub(crate) key: Option<[u64; 4]>,
    pub(crate) bound: Vec<wgpu::Buffer>,
    /// Cull bind groups of the frame's first and second call (their own parameter blocks).
    pub(crate) bgs: Option<[BindGroups; 2]>,
    /// Cull calls this frame so far.
    pub(crate) calls: usize,
    pub(crate) draw: OverlayDraw,
    /// Kinds this frame culled: their draws pull kept ids.
    pub(crate) live: [bool; 3],
    /// Per row, its overlays' local box; `None` when some overlay is never culled.
    pub(crate) row_boxes: Option<Vec<RowBox>>,
    /// This frame's world box per row, valid when `rows_ok`.
    pub(crate) world_rows: Vec<WorldRow>,
    pub(crate) rows_ok: bool,
}

impl OverlayCull {
    /// `layouts`: the scene, ribbon depth and NURBS bind group layouts (`OverlayDraw`).
    pub fn new(
        dev: &wgpu::Device,
        cull: &CullPass,
        layouts: [&wgpu::BindGroupLayout; 3],
        format: wgpu::TextureFormat,
    ) -> Self {
        let draw = OverlayDraw::new(dev, layouts, format);
        let (ro, rw) = (
            B::Storage { read_only: true },
            B::Storage { read_only: false },
        );
        let bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("overlay-cull-bgl"),
            entries: &[(0, B::Uniform), (1, ro), (3, rw), (5, rw), (6, ro), (7, rw)]
                .map(|(b, t)| entry(b, t)),
        });
        let hzb = HzbPass::from_source(dev, "cs_from_ink");
        let layout = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("overlay-cull-layout"),
            bind_group_layouts: &[Some(&cull.frame_bgl), Some(&bgl), Some(&hzb.test_bgl)],
            immediate_size: 0,
        });
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("overlay_cull.wgsl"),
            source: wgpu::ShaderSource::Wgsl(OVERLAY_CULL_WGSL.into()),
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
        let none = dev.create_texture(&wgpu::TextureDescriptor {
            label: Some("overlay-no-hzb"),
            size: wgpu::Extent3d::default(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let no_hzb = dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("overlay-no-hzb"),
            layout: &hzb.test_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(
                    &none.create_view(&Default::default()),
                ),
            }],
        });
        let lim = dev.limits();
        let st = U::STORAGE;
        Self {
            enabled: true,
            occlusion: true,
            min_items: OVERLAY_MIN_ITEMS,
            hzb_min_items: OVERLAY_HZB_MIN_ITEMS,
            supported: lim.max_compute_workgroups_per_dimension >= 65_535
                && lim.max_storage_buffers_per_shader_stage >= 7,
            max_binding: lim.max_storage_buffer_binding_size,
            frame_bgl: cull.frame_bgl.clone(),
            bgl,
            pipes: ["cs_overlay_cull", "cs_overlay_scan", "cs_overlay_compact"].map(pipe),
            hzb,
            no_hzb,
            params: empty_buf(dev, "overlay-params", U::UNIFORM, 512),
            chunk_buf: empty_buf(dev, "overlay-chunks", st, 48),
            offset_buf: empty_buf(dev, "overlay-offsets", st, 16),
            slot_buf: empty_buf(dev, "overlay-slots", st, 32),
            visible_buf: empty_buf(dev, "overlay-visible", st, 256),
            args_buf: empty_buf(
                dev,
                "overlay-args",
                st | U::INDIRECT | U::COPY_SRC,
                ARGS_BYTES,
            ),
            slots: Vec::new(),
            chunks: 0,
            items: [0; 3],
            key: None,
            bound: Vec::new(),
            bgs: None,
            calls: 0,
            draw,
            live: [false; 3],
            row_boxes: None,
            world_rows: Vec::new(),
            rows_ok: false,
        }
    }

    /// The `128` argument words (tests and benchmarks): slot `s` draws from `slot_args(s)`.
    pub fn args_buf(&self) -> &wgpu::Buffer {
        &self.args_buf
    }

    pub fn slots(&self) -> &[OverlaySlot] {
        &self.slots
    }

    /// Kinds (strokes, markers, curves) the last frame culled.
    pub fn live(&self) -> [bool; 3] {
        self.live
    }

    /// Record the ink pyramid (when `hzb`), then cull, scan and compaction in one pass: the
    /// compaction covers every chunk and its workgroups past the kept count return at once.
    fn encode(&self, enc: &mut wgpu::CommandEncoder, bgs: &BindGroups, hzb: bool) {
        let hzb_bg = match (&self.hzb.test_bg, hzb) {
            (Some(bg), true) => {
                self.hzb.encode(enc);
                bg
            }
            _ => &self.no_hzb,
        };
        let mut pass = begin(enc, bgs);
        pass.set_bind_group(2, hzb_bg, &[]);
        let (gx, gy) = groups(self.chunks.div_ceil(256));
        pass.set_pipeline(&self.pipes[0]);
        pass.dispatch_workgroups(gx, gy, 1);
        pass.set_pipeline(&self.pipes[1]);
        pass.dispatch_workgroups(1, 1, 1);
        let (gx, gy) = groups(self.chunks.div_ceil(PER_GROUP));
        pass.set_pipeline(&self.pipes[2]);
        pass.dispatch_workgroups(gx, gy, 1);
    }
}

impl SceneGpu {
    /// Cull `f.kinds` against the frustum and, where solids write depth, the ink pyramid of
    /// `depth` as it is now: markers before they are drawn, strokes and curves after the points.
    /// Skipped when nothing can be culled (every overlay on screen, no pyramid).
    pub fn encode_overlay_cull(
        &mut self,
        rd: &RenderDevice,
        enc: &mut wgpu::CommandEncoder,
        depth: &wgpu::TextureView,
        f: &OverlayFrame<'_>,
    ) {
        let o = &mut self.overlay;
        if o.bgs.is_none() || !o.enabled {
            return;
        }
        let has = [
            self.stroke_count,
            self.marker_count,
            self.nurbs.curve_segs(),
        ];
        let on: [bool; 3] = core::array::from_fn(|k| f.kinds[k] && has[k] > 0 && o.items[k] > 0);
        let opts = f.opts;
        let solid = opts.style.draws_solids() && opts.style != DisplayStyle::XRay;
        let mut work = 0_u32;
        for (is_on, items) in on.into_iter().zip(o.items) {
            if is_on {
                work += items;
            }
        }
        let [vw, vh] = f.size;
        let anchor = self.rebase.anchor_mm;
        let vp = f
            .cam
            .view_proj_anchored(f64::from(vw) / f64::from(vh.max(1)), anchor);
        // Frustum survivors estimated per row on the CPU: the pyramid pays only for many.
        let (seen, all_in) = match o.rows_ok {
            true => frustum_work(&o.world_rows, &vp, anchor, on),
            false => (work, false),
        };
        let hzb = o.occlusion && solid && opts.opacity >= 0.999 && seen >= o.hzb_min_items;
        let hzb = hzb && (f.tested || !on[1] || on[0] || on[2]);
        if work == 0 || (all_in && !hzb) {
            return;
        }
        let hzb = hzb && o.hzb.ensure(rd, depth);
        let bit = |b: bool, v: u32| u32::from(b) * v;
        let flags =
            bit(on[0], 1) | bit(on[1], 2) | bit(on[2], 4) | bit(hzb, 8) | bit(hzb && f.tested, 16);
        let [w, h] = o.hzb.size;
        let words = [
            o.chunks,
            o.slots.len() as u32,
            work,
            0,
            w,
            h,
            o.hzb.mips,
            flags,
        ];
        let call = o.calls.min(1);
        o.calls += 1;
        let at = 256 * call as u64;
        rd.queue
            .write_buffer(&o.params, at, bytemuck::cast_slice(&words));
        if let Some(bgs) = o.bgs.as_ref().and_then(|b| b.get(call)) {
            o.encode(enc, bgs, hzb);
            for (live, on) in o.live.iter_mut().zip(on) {
                *live |= on;
            }
        }
    }
}

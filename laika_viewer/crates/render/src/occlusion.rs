//! `OcclusionPass`: two-phase Hi-Z occlusion culling on top of `CullPass` (`occlusion.wgsl`).
//! Phase 1 draws last frame's visible opaque chunks depth-only, `HzbPass` reduces that depth to a
//! farthest-depth pyramid, and phase 2 keeps the frustum survivors the pyramid cannot hide. The
//! color pass then clears depth and draws the survivors in their original order, so a culled chunk
//! is one whose every fragment would fail the depth test: the picture is identical either way.

use crate::cull::{BindGroups, CullPass, begin, groups};
use crate::device::{DisplayStyle, RenderDevice, RenderOptions};
use crate::hzb::HzbPass;
use crate::occlusion_mode::OcclusionMode;
use crate::pipelines::{DEPTH_FORMAT, mesh_vbo_layout};
use crate::scene_gpu::SceneGpu;
use crate::shaders::{CULL_WGSL, MESH_WGSL};
use laika_viewer_geometry::OrbitCamera;

/// Below about `10⁶` indices the pyramid costs more than drawing every frustum survivor.
pub const OCCLUSION_MIN_INDICES: u32 = 1 << 20;
/// Frames that run without phase 1 relearn visibility every eighth frame; resets learn at once.
const LEARN_EVERY: u32 = 8;
/// Byte offsets into the `128`-word argument buffer (`occlusion.wgsl`): the phase-1 draw, the
/// switch, the phase-1 dispatches mirrored into the dispatch buffer at byte `12`, and the learned
/// index totals.
const P1_DRAW: u64 = 4 * 24;
const ON: u64 = 4 * 29;
const GATED: u64 = 4 * 31;
const SEEN: u64 = 4 * 37;

pub struct OcclusionPass {
    pipes: [wgpu::ComputePipeline; 6],
    depth_pipe: wgpu::RenderPipeline,
    pub(crate) hzb: HzbPass,
    pub(crate) mode: OcclusionMode,
    /// Forget which chunks were visible: the next frame draws every frustum survivor and learns.
    pub(crate) reset: bool,
    pub(crate) live: bool,
    pub(crate) learn: bool,
    /// This frame rebuilt the pyramid.
    pub(crate) fresh: bool,
    pub(crate) frame: u32,
}

impl OcclusionPass {
    pub fn new(dev: &wgpu::Device, cull: &CullPass, scene_bgl: &wgpu::BindGroupLayout) -> Self {
        let hzb = HzbPass::new(dev);
        let layout = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("occlusion-layout"),
            bind_group_layouts: &[Some(&cull.frame_bgl), Some(&cull.bgl), Some(&hzb.test_bgl)],
            immediate_size: 0,
        });
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("occlusion.wgsl"),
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
        Self {
            pipes: [
                "cs_gate",
                "cs_cull_p1",
                "cs_scan_p1",
                "cs_cull_p2",
                "cs_learn",
                "cs_decide",
            ]
            .map(pipe),
            depth_pipe: depth_pipeline(
                dev,
                &crate::scene2_pipes::layout(dev, &[scene_bgl]),
                "vs_main",
                &[mesh_vbo_layout()],
            ),
            hzb,
            mode: OcclusionMode::new(dev),
            reset: true,
            live: false,
            learn: false,
            fresh: false,
            frame: 0,
        }
    }
}

/// `mesh.wgsl` with depth writes and no color target; `fs_main` keeps its clip-plane discards.
pub(crate) fn depth_pipeline(
    dev: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    vs: &str,
    buffers: &[wgpu::VertexBufferLayout<'_>],
) -> wgpu::RenderPipeline {
    let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("occlusion-depth"),
        source: wgpu::ShaderSource::Wgsl(MESH_WGSL.into()),
    });
    dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("occlusion-depth"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some(vs),
            buffers,
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            targets: &[],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

impl SceneGpu {
    /// Whether the last `encode_cull` used occlusion culling; frames where it does not pay still
    /// draw every frustum survivor.
    pub fn occlusion_active(&self) -> bool {
        self.occl.live
    }

    /// This frame's farthest-depth pyramid and target size, for passes recorded after
    /// `encode_learn`; `None` when this frame did not rebuild it. Mip `l` covers `2^(l+1)`-pixel
    /// squares and holds phase-1 depth (all zero when phase 1 drew nothing) or, on learning frames,
    /// the base pass's opaque mesh and NURBS depth: both lie behind the final depth, so tests stay
    /// conservative.
    pub fn hzb(&self) -> Option<(&wgpu::TextureView, [u32; 2])> {
        if !self.occl.live || !self.occl.fresh {
            return None;
        }
        let hzb = &self.occl.hzb;
        let all_mips = hzb.all.as_ref()?;
        Some((all_mips, hzb.size))
    }

    /// Record frustum culling, plus phase 1, the pyramid and phase 2 when opaque solids write depth
    /// and the scene is large enough; the frame uniform must already be written.
    pub fn encode_cull(
        &mut self,
        rd: &RenderDevice,
        enc: &mut wgpu::CommandEncoder,
        depth: &wgpu::TextureView,
        cam: &OrbitCamera,
        opts: &RenderOptions,
    ) {
        if self.scene2_live() {
            self.encode_cull2(rd, enc, depth, cam, opts);
            return self.cull.encode(enc);
        }
        let cut = self.occl.mode.camera_cut(cam);
        let opaque = opts.style != DisplayStyle::XRay && opts.opacity >= 0.999;
        let big = self.opaque_index_count > 0 && self.index_count >= OCCLUSION_MIN_INDICES;
        let want = self.cull.occlusion && self.cull.active() && opaque && big;
        self.occl.live = want && self.occl.hzb.ensure(rd, depth);
        let occl = &mut self.occl;
        let reset = std::mem::take(&mut occl.reset) || cut;
        if reset || !occl.live {
            (occl.reset, occl.frame) = (!occl.live, 0);
            occl.mode.forget();
        }
        occl.mode.poll(&rd.device);
        let skip = !occl.live || (occl.mode.on == Some(false) && !reset);
        occl.learn = occl.live && (reset || (skip && occl.frame.is_multiple_of(LEARN_EVERY)));
        occl.fresh = occl.live && (occl.learn || !skip);
        occl.frame = occl.frame.wrapping_add(1);
        let [w, h] = occl.hzb.size;
        let words = [w, h, occl.hzb.mips, u32::from(reset)];
        rd.queue
            .write_buffer(&self.cull.params, 16, bytemuck::cast_slice(&words));
        let (Some(bgs), Some(hzb_bg), false) = (&self.cull.bgs, &self.occl.hzb.test_bg, skip)
        else {
            self.cull.encode(enc);
            return;
        };
        let (args, pipes, disp) = (
            &self.cull.args_buf,
            &self.occl.pipes,
            &self.cull.dispatch_buf,
        );
        let mut pass = begin_hzb(enc, bgs, hzb_bg);
        pass.set_pipeline(&pipes[0]);
        pass.dispatch_workgroups(1, 1, 1);
        drop(pass);
        enc.copy_buffer_to_buffer(args, GATED, disp, 12, 24);
        let mut pass = begin_hzb(enc, bgs, hzb_bg);
        pass.set_pipeline(&pipes[1]);
        pass.dispatch_workgroups_indirect(disp, 12);
        pass.set_pipeline(&pipes[2]);
        pass.dispatch_workgroups_indirect(disp, 24);
        drop(pass);
        self.cull.compact(enc, bgs);

        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("occlusion-depth"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.occl.depth_pipe);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.vertex_buf.slice(..));
        pass.set_index_buffer(self.cull.out_buf.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed_indirect(args, P1_DRAW);
        drop(pass);
        self.occl.hzb.encode(enc);

        enc.clear_buffer(args, 92, Some(4));
        let (gx, gy) = groups(self.cull.chunk_count().div_ceil(256));
        let mut pass = begin_hzb(enc, bgs, hzb_bg);
        pass.set_pipeline(&pipes[3]);
        pass.dispatch_workgroups(gx, gy, 1);
        pass.set_pipeline(&self.cull.pipes[1]);
        pass.dispatch_workgroups(1, 1, 1);
        drop(pass);
        self.cull.compact(enc, bgs);
    }

    /// After the color pass of a learning frame, rebuild the pyramid from its depth, record which
    /// opaque chunks it shows and decide whether phase 1 pays; then read the decision back.
    pub fn encode_learn(&self, enc: &mut wgpu::CommandEncoder) {
        if self.scene2_live() {
            return self.encode_learn2(enc);
        }
        let (Some(bgs), Some(hzb_bg), true) =
            (&self.cull.bgs, &self.occl.hzb.test_bg, self.occl.live)
        else {
            return;
        };
        let args = &self.cull.args_buf;
        if self.occl.learn {
            enc.clear_buffer(args, SEEN, Some(8));
            self.occl.hzb.encode(enc);
            let (gx, gy) = groups(self.cull.chunk_count().div_ceil(256));
            let mut pass = begin_hzb(enc, bgs, hzb_bg);
            pass.set_pipeline(&self.occl.pipes[4]);
            pass.dispatch_workgroups(gx, gy, 1);
            pass.set_pipeline(&self.occl.pipes[5]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        self.occl.mode.copy(enc, args, ON);
    }
}

fn begin_hzb<'a>(
    enc: &'a mut wgpu::CommandEncoder,
    bgs: &BindGroups,
    hzb: &wgpu::BindGroup,
) -> wgpu::ComputePass<'a> {
    let mut pass = begin(enc, bgs);
    pass.set_bind_group(2, hzb, &[]);
    pass
}

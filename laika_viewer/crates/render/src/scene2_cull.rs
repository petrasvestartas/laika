//! GPU scene v2 culling chain on `SceneGpu`: rows, then `(row, cluster)` items, then one draw-list
//! word per triangle, in a mode chosen on the GPU timeline. `encode_cull2` ports the two-phase
//! Hi-Z occlusion of `OcclusionPass` to rows and clusters; the shadow map, section caps and picking
//! rebuild the list in `ALL` or `FRUSTUM` mode just before they draw it.

use crate::cull::groups;
use crate::device::{DisplayStyle, RenderDevice, RenderOptions};
use crate::packet::ScenePacket;
use crate::scene_gpu::SceneGpu;
use crate::scene2_pipes::{
    DECIDE, EXPAND, ITEM_SCAN, ITEMS, ITEMS_OCCL, PipeInputs, ROW_SCAN, ROWS, ROWS_OCCL,
    Scene2Pipes,
};
use laika_viewer_geometry::OrbitCamera;

/// Chain modes (`scene2.wgsl`): every drawable row, the frustum, occlusion phase 1 and 2, and a
/// learning pass that only records visibility.
pub const MODE_ALL: u32 = 0;
pub const MODE_FRUSTUM: u32 = 1;
const MODE_P1: u32 = 2;
const MODE_P2: u32 = 3;
const MODE_LEARN: u32 = 4;
/// `ALL` with one entry per triangle for the non-indexed pick draw.
pub const MODE_PICK: u32 = 5;
/// Byte offsets into `args`: the draw, the item and expansion dispatches, the mode, the switch,
/// the phase-1 frustum total and the learned totals.
const ITEM_DISPATCH: u64 = 4 * 5;
const EXPAND_DISPATCH: u64 = 4 * 8;
const MODE: u64 = 4 * 13;
const ON: u64 = 4 * 14;
const FRUSTUM: u64 = 4 * 15;
const SEEN: u64 = 4 * 16;
const PICK_DRAW: u64 = 4 * 20;
const LEARN_EVERY: u32 = 8;

impl SceneGpu {
    /// Upload or drop the pool after a geometry change, rewrite every `InstanceCull` after a
    /// whole-row upload, and rebind after the row buffers moved.
    pub(crate) fn sync_scene2(
        &mut self,
        rd: &RenderDevice,
        pkt: &ScenePacket,
        [geom, rows, rebind]: [bool; 3],
    ) {
        let frame = [&self.frame_buf, &self.instance_buf, &self.translation_buf];
        let s2 = &mut self.scene2;
        if geom {
            s2.upload(rd, pkt, frame, &self.cull.frame_bgl);
        } else {
            if rows {
                self.row_upload_bytes += s2.write_rows(rd, &pkt.instances, &[[0, s2.rows]]);
            }
            if rebind {
                s2.rebind(&rd.device, frame, &self.cull.frame_bgl);
            }
        }
        if s2.live && s2.pipes.is_none() {
            let inputs = PipeInputs {
                frame_bgl: &self.cull.frame_bgl,
                scene2_bgl: &s2.bgl,
                hzb_bgl: &self.occl.hzb.test_bgl,
                scene_bgl: &self.bind_layout,
                pull_bgl: &s2.pull_bgl,
                format: self.target_format,
            };
            s2.pipes = Some(Scene2Pipes::new(&rd.device, &inputs));
        }
    }

    /// Allocated GPU bytes of `[mesh geometry, culling scratch]`: vertex, index and pool buffers
    /// plus `InstanceCull`s, then the compacted index buffer, work and draw-list buffers.
    pub fn mesh_gpu_bytes(&self) -> [u64; 2] {
        let b = &self.scene2.bufs;
        let live = |x: &wgpu::Buffer| if self.scene2.live { x.size() } else { 0 };
        let pool = [&b.vertices, &b.words, &b.clusters, &b.meshes, &b.cull].map(live);
        let geometry = self.vertex_buf.size() + self.index_buf.size() + pool.iter().sum::<u64>();
        [geometry, self.cull.out_buf.size() + live(&b.work)]
    }

    /// Whether opaque pool triangles are drawn from the pulled draw list.
    pub fn scene2_live(&self) -> bool {
        self.scene2.live && self.scene2.pipes.is_some() && self.scene2.bgs.is_some()
    }

    /// Record the chain in `mode` (`hzb` for the occlusion modes); the draw list and its draw
    /// arguments then hold the surviving triangles in row and cluster order.
    pub(crate) fn encode_chain(
        &self,
        enc: &mut wgpu::CommandEncoder,
        mode: u32,
        hzb: Option<&wgpu::BindGroup>,
    ) {
        let s2 = &self.scene2;
        let (Some(pipes), Some((fbg, bg)), true) = (&s2.pipes, &s2.bgs, s2.live) else {
            return;
        };
        let b = &s2.bufs;
        s2.stale.set(mode != MODE_ALL);
        enc.copy_buffer_to_buffer(&b.modes, 4 * u64::from(mode), &b.args, MODE, 4);
        let occl = usize::from(hzb.is_some());
        let mut pass = begin(enc, [fbg, bg], hzb);
        let (gx, gy) = groups(s2.rows.div_ceil(256));
        pass.set_pipeline(&pipes.compute[[ROWS, ROWS_OCCL][occl]]);
        pass.dispatch_workgroups(gx, gy, 1);
        pass.set_pipeline(&pipes.compute[ROW_SCAN]);
        pass.dispatch_workgroups(1, 1, 1);
        drop(pass);
        enc.copy_buffer_to_buffer(&b.args, ITEM_DISPATCH, &b.dispatch, 0, 12);
        let mut pass = begin(enc, [fbg, bg], hzb);
        pass.set_pipeline(&pipes.compute[[ITEMS, ITEMS_OCCL][occl]]);
        pass.dispatch_workgroups_indirect(&b.dispatch, 0);
        if mode == MODE_LEARN {
            pass.set_pipeline(&pipes.compute[DECIDE]);
            pass.dispatch_workgroups(1, 1, 1);
            return;
        }
        pass.set_pipeline(&pipes.compute[ITEM_SCAN]);
        pass.dispatch_workgroups(1, 1, 1);
        drop(pass);
        enc.copy_buffer_to_buffer(&b.args, EXPAND_DISPATCH, &b.dispatch, 12, 12);
        let mut pass = begin(enc, [fbg, bg], hzb);
        pass.set_pipeline(&pipes.compute[EXPAND]);
        pass.dispatch_workgroups_indirect(&b.dispatch, 12);
    }

    /// Draw the list's triangles with a pulled pipeline whose `@group(1)` is already set; binds
    /// the scene at `@group(0)` and the pool at `@group(2)`.
    pub(crate) fn draw_pulled<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        pipe: &'a wgpu::RenderPipeline,
    ) {
        let s2 = &self.scene2;
        if let (Some(pull), true) = (&s2.pull_bg, self.scene2_live()) {
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_bind_group(2, pull, &[]);
            let at = 4 * (u64::from(s2.list_at) + 2 * u64::from(s2.pairs));
            pass.set_index_buffer(s2.bufs.work.slice(at..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed_indirect(&s2.bufs.args, 0);
        }
    }

    /// `draw_pulled` for a `MODE_PICK` list: one non-indexed triangle per entry.
    pub(crate) fn draw_pulled_tris<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        pipe: &'a wgpu::RenderPipeline,
    ) {
        if let (Some(pull), true) = (&self.scene2.pull_bg, self.scene2_live()) {
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_bind_group(2, pull, &[]);
            pass.draw_indirect(&self.scene2.bufs.args, PICK_DRAW);
        }
    }

    /// `encode_cull` for the pool: frustum culling, plus phase 1, the pyramid and phase 2.
    pub(crate) fn encode_cull2(
        &mut self,
        rd: &RenderDevice,
        enc: &mut wgpu::CommandEncoder,
        depth: &wgpu::TextureView,
        cam: &OrbitCamera,
        opts: &RenderOptions,
    ) {
        let cut = self.occl.mode.camera_cut(cam);
        let opaque = opts.style != DisplayStyle::XRay && opts.opacity >= 0.999;
        let per_frame = self.cull.enabled && self.scene2.chain_pays();
        let want = self.cull.occlusion && per_frame && opaque;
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
        let words = [u32::from(reset), w, h, occl.hzb.mips];
        let b = &self.scene2.bufs;
        rd.queue
            .write_buffer(&b.params, 12, bytemuck::cast_slice(&words));
        let (Some(hzb), false) = (&self.occl.hzb.test_bg, skip) else {
            if per_frame {
                self.encode_chain(enc, MODE_FRUSTUM, None);
            } else if self.scene2.stale.get() {
                self.encode_chain(enc, MODE_ALL, None);
            }
            return;
        };
        enc.clear_buffer(&b.args, FRUSTUM, Some(4));
        self.encode_chain(enc, MODE_P1, Some(hzb));
        if let Some(pipes) = &self.scene2.pipes {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene2-occlusion-depth"),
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
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_bind_group(1, &pipes.empty_bg, &[]);
            self.draw_pulled(&mut pass, &pipes.depth);
        }
        self.occl.hzb.encode(enc);
        self.encode_chain(enc, MODE_P2, Some(hzb));
    }

    /// `encode_learn` for the pool: on learning frames rebuild the pyramid from the final depth,
    /// record which pairs it shows and decide whether phase 1 pays; then read the decision back.
    pub(crate) fn encode_learn2(&self, enc: &mut wgpu::CommandEncoder) {
        let (Some(hzb), true) = (&self.occl.hzb.test_bg, self.occl.live) else {
            return;
        };
        let args = &self.scene2.bufs.args;
        if self.occl.learn {
            enc.clear_buffer(args, SEEN, Some(8));
            self.occl.hzb.encode(enc);
            self.encode_chain(enc, MODE_LEARN, Some(hzb));
        }
        self.occl.mode.copy(enc, args, ON);
    }
}

fn begin<'a>(
    enc: &'a mut wgpu::CommandEncoder,
    [frame, scene2]: [&wgpu::BindGroup; 2],
    hzb: Option<&wgpu::BindGroup>,
) -> wgpu::ComputePass<'a> {
    let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
        label: Some("scene2-cull"),
        timestamp_writes: None,
    });
    pass.set_bind_group(0, frame, &[]);
    pass.set_bind_group(1, scene2, &[]);
    if let Some(h) = hzb {
        pass.set_bind_group(2, h, &[]);
    }
    pass
}

//! `SectionPass`: multi-plane (`<= 6`) `R16Float` crossing-count solid section caps
//! (`vs_count`/`fs_count` + `vs_fs`/`fs_cap`) with cached `TextureView`s and `BindGroup`s
//! (`0` per-frame GPU allocations), delegating PointCloud EDL to `EdlPass`.

use crate::device::{DisplayStyle, MAX_CLIP_PLANES, RenderDevice, RenderOptions};
use crate::edl::{CapUniform, EdlPass, alloc_rt, make_sec_bg};
use crate::pass_util::{begin_color_pass, build_entry_pipeline, tex_bgl_entry};
use crate::pipelines::{DEPTH_FORMAT, begin_cad_pass, bgl_entry, mesh_vbo_layout};
use crate::scene_gpu::SceneGpu;
use crate::shaders::CLIP_WGSL;
use laika_viewer_geometry::OrbitCamera;
use wgpu::util::DeviceExt;

const COUNT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

/// GPU pipelines and cached views/bind groups for solid section caps (`+ EdlPass`).
pub struct SectionPass {
    bgl: wgpu::BindGroupLayout,
    ubo_bufs: [wgpu::Buffer; MAX_CLIP_PLANES],
    /// `vs_count` over the index buffer and `vs_count_pull` over the GPU scene v2 draw list.
    count_pipes: [wgpu::RenderPipeline; 2],
    cap_pipe: wgpu::RenderPipeline,
    counts_tex: wgpu::Texture,
    counts_view: wgpu::TextureView,
    dummy_depth_view: wgpu::TextureView,
    count_bgs: [wgpu::BindGroup; MAX_CLIP_PLANES],
    cap_bgs: [wgpu::BindGroup; MAX_CLIP_PLANES],
    cap_size: [u32; 2],
    pub edl: EdlPass,
}

impl SectionPass {
    pub fn new(
        rd: &RenderDevice,
        fmt: wgpu::TextureFormat,
        scene_bgl: &wgpu::BindGroupLayout,
    ) -> Self {
        let dev = &rd.device;
        let entries = [
            bgl_entry(0, wgpu::BufferBindingType::Uniform),
            tex_bgl_entry(1, wgpu::TextureSampleType::Float { filterable: false }),
            tex_bgl_entry(2, wgpu::TextureSampleType::Depth),
        ];
        let bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sec-bgl"),
            entries: &entries,
        });
        let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sec-pl"),
            bind_group_layouts: &[Some(scene_bgl), Some(&bgl)],
            immediate_size: 0,
        });
        let sh = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("clip"),
            source: wgpu::ShaderSource::Wgsl(CLIP_WGSL.into()),
        });
        let zero: CapUniform = bytemuck::Zeroable::zeroed();
        let usage = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
        let ubo_bufs = core::array::from_fn(|_| {
            dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("cap-ubo"),
                contents: bytemuck::bytes_of(&zero),
                usage,
            })
        });
        let add_blend = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        let mv = [mesh_vbo_layout()];
        let (counts_tex, counts_view) = alloc_rt(dev, "sec-cnt", 4, 4, COUNT_FORMAT);
        let (_, dummy_color_view) = alloc_rt(dev, "sec-dum-c", 4, 4, fmt);
        let (_, dummy_depth_view) = alloc_rt(dev, "sec-dum-d", 4, 4, DEPTH_FORMAT);
        let count_bgs = core::array::from_fn(|p| {
            make_sec_bg(
                dev,
                &bgl,
                &ubo_bufs[p],
                &dummy_color_view,
                &dummy_depth_view,
            )
        });
        let cap_bgs = core::array::from_fn(|p| {
            make_sec_bg(dev, &bgl, &ubo_bufs[p], &counts_view, &dummy_depth_view)
        });
        let edl = EdlPass::from_shared(dev, fmt, scene_bgl, bgl.clone(), &pl, &sh);
        let pull = crate::scene2_pipes::pull_bgl(dev);
        let pull_pl = crate::scene2_pipes::layout(dev, &[scene_bgl, &bgl, &pull]);
        let count = |pl, vs, bufs| {
            let blend = Some(add_blend);
            build_entry_pipeline(
                dev,
                pl,
                &sh,
                vs,
                "fs_count",
                bufs,
                COUNT_FORMAT,
                blend,
                false,
            )
        };
        Self {
            count_pipes: [
                count(&pl, "vs_count", &mv),
                count(&pull_pl, "vs_count_pull", &[]),
            ],
            cap_pipe: build_entry_pipeline(dev, &pl, &sh, "vs_fs", "fs_cap", &[], fmt, None, true),
            bgl,
            ubo_bufs,
            counts_tex,
            counts_view,
            dummy_depth_view,
            count_bgs,
            cap_bgs,
            cap_size: [4, 4],
            edl,
        }
    }

    fn resize_caps(&mut self, dev: &wgpu::Device, size: [u32; 2]) {
        if self.cap_size != size {
            let (tex, view) = alloc_rt(dev, "sec-cnt", size[0], size[1], COUNT_FORMAT);
            self.cap_bgs = core::array::from_fn(|p| {
                make_sec_bg(
                    dev,
                    &self.bgl,
                    &self.ubo_bufs[p],
                    &view,
                    &self.dummy_depth_view,
                )
            });
            self.counts_tex = tex;
            self.counts_view = view;
            self.cap_size = size;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn encode_caps(
        &mut self,
        rd: &RenderDevice,
        enc: &mut wgpu::CommandEncoder,
        gpu: &SceneGpu,
        color_v: &wgpu::TextureView,
        depth_v: &wgpu::TextureView,
        cam: &OrbitCamera,
        [w, h]: [u32; 2],
        opts: &RenderOptions,
    ) {
        let n = opts.clip_count.min(MAX_CLIP_PLANES);
        let skip = n == 0
            || !opts.clip_fill
            || !opts.style.draws_solids()
            || opts.style == DisplayStyle::XRay
            || opts.opacity < 0.05
            || (gpu.opaque_index_count() == 0 && !gpu.scene2_live());
        if skip {
            self.resize_caps(&rd.device, [4, 4]);
            return;
        }
        let sz = [w.max(1), h.max(1)];
        self.resize_caps(&rd.device, sz);
        gpu.encode_chain(enc, crate::scene2_cull::MODE_FRUSTUM, None);
        for p in 0..n {
            let ubo = CapUniform::build(cam, gpu.rebase.anchor_mm, sz, p, 0.0);
            rd.queue
                .write_buffer(&self.ubo_bufs[p], 0, bytemuck::bytes_of(&ubo));
            {
                let mut pass = begin_color_pass(enc, "sec-cnt", &self.counts_view, true);
                pass.set_pipeline(&self.count_pipes[0]);
                pass.set_bind_group(1, &self.count_bgs[p], &[]);
                gpu.draw_opaque_triangles(&mut pass);
                gpu.draw_pulled(&mut pass, &self.count_pipes[1]);
            }
            let mut pass = begin_cad_pass(enc, color_v, depth_v, None);
            pass.set_pipeline(&self.cap_pipe);
            pass.set_bind_group(0, &gpu.bind_group, &[]);
            pass.set_bind_group(1, &self.cap_bgs[p], &[]);
            pass.draw(0..3, 0..1);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn encode_points_edl(
        &mut self,
        rd: &RenderDevice,
        enc: &mut wgpu::CommandEncoder,
        gpu: &SceneGpu,
        color_v: &wgpu::TextureView,
        depth_v: &wgpu::TextureView,
        cam: &OrbitCamera,
        size_px: [u32; 2],
        edl: f32,
    ) {
        self.edl
            .encode(rd, enc, gpu, color_v, depth_v, cam, size_px, edl);
    }
}

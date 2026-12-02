//! `SectionPass`: multi-plane (`<= 6`) `R16Float` crossing-count solid section caps
//! (`vs_count`/`fs_count` + `vs_fs`/`fs_cap`) and PointCloud Eye-Dome Lighting (`fs_edl`).

use crate::device::{DisplayStyle, MAX_CLIP_PLANES, RenderDevice, RenderOptions};
use crate::pass_util::{begin_color_pass, build_entry_pipeline, create_tex_2d, tex_bgl_entry};
use crate::pipelines::{DEPTH_FORMAT, begin_cad_pass, bgl_entry, mesh_vbo_layout};
use crate::scene_gpu::SceneGpu;
use crate::shaders::CLIP_WGSL;
use bytemuck::{Pod, Zeroable};
use laika_viewer_geometry::OrbitCamera;
use wgpu::util::DeviceExt;

const COUNT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct CapUniform {
    eye_rel: [f32; 4],
    cam_right: [f32; 4],
    cam_up: [f32; 4],
    cam_fwd: [f32; 4],
    params: [f32; 4],
}

const _: () = assert!(core::mem::size_of::<CapUniform>() == 80);

impl CapUniform {
    fn build(cam: &OrbitCamera, anc: [f64; 3], [w, h]: [u32; 2], plane: usize, edl: f32) -> Self {
        let (vw, vh) = (f64::from(w.max(1)), f64::from(h.max(1)));
        let (r, u, f) = cam.basis();
        let eye = cam.eye_mm();
        let sy = if cam.orthographic {
            cam.ortho_half_height_mm().max(1.0e-3)
        } else {
            (0.5 * cam.fov_y_rad).tan()
        };
        let v4 = |v: [f64; 3], wf: f64| [v[0] as f32, v[1] as f32, v[2] as f32, wf as f32];
        let rel = [eye[0] - anc[0], eye[1] - anc[1], eye[2] - anc[2]];
        Self {
            eye_rel: v4(rel, f64::from(u8::from(cam.orthographic))),
            cam_right: v4(r, sy * (vw / vh).max(1.0e-3)),
            cam_up: v4(u, sy),
            cam_fwd: v4(f, 0.0),
            params: [vw as f32, vh as f32, plane as f32, edl],
        }
    }
}

/// GPU pipelines and lazy attachments for solid section caps and PointCloud EDL.
pub struct SectionPass {
    color_format: wgpu::TextureFormat,
    bgl: wgpu::BindGroupLayout,
    ubo_bufs: [wgpu::Buffer; MAX_CLIP_PLANES + 1],
    count_pipe: wgpu::RenderPipeline,
    cap_pipe: wgpu::RenderPipeline,
    edl_pipe: wgpu::RenderPipeline,
    counts_tex: wgpu::Texture,
    cloud_color_tex: wgpu::Texture,
    cloud_depth_tex: wgpu::Texture,
    cap_size: [u32; 2],
    cloud_size: [u32; 2],
}

fn alloc_rt(
    dev: &wgpu::Device,
    label: &str,
    w: u32,
    h: u32,
    fmt: wgpu::TextureFormat,
) -> wgpu::Texture {
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    create_tex_2d(dev, label, w, h, fmt, usage)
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
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let add_blend = wgpu::BlendState {
            color: add,
            alpha: wgpu::BlendComponent::OVER,
        };
        let mv = [mesh_vbo_layout()];
        Self {
            color_format: fmt,
            bgl,
            ubo_bufs,
            count_pipe: build_entry_pipeline(
                dev,
                &pl,
                &sh,
                "vs_count",
                "fs_count",
                &mv,
                COUNT_FORMAT,
                Some(add_blend),
                false,
            ),
            cap_pipe: build_entry_pipeline(dev, &pl, &sh, "vs_fs", "fs_cap", &[], fmt, None, true),
            edl_pipe: build_entry_pipeline(dev, &pl, &sh, "vs_fs", "fs_edl", &[], fmt, None, true),
            counts_tex: alloc_rt(dev, "sec-cnt", 4, 4, COUNT_FORMAT),
            cloud_color_tex: alloc_rt(dev, "cld-col", 4, 4, fmt),
            cloud_depth_tex: alloc_rt(dev, "cld-dep", 4, 4, DEPTH_FORMAT),
            cap_size: [4, 4],
            cloud_size: [4, 4],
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
            || gpu.opaque_index_count() == 0;
        if skip {
            if self.cap_size != [4, 4] {
                self.counts_tex = alloc_rt(&rd.device, "sec-cnt", 4, 4, COUNT_FORMAT);
                self.cap_size = [4, 4];
            }
            return;
        }
        let (pw, ph) = (w.max(1), h.max(1));
        if self.cap_size != [pw, ph] {
            self.counts_tex = alloc_rt(&rd.device, "sec-cnt", pw, ph, COUNT_FORMAT);
            self.cap_size = [pw, ph];
        }
        let counts_v = self.counts_tex.create_view(&Default::default());
        let dummy_c = self.cloud_color_tex.create_view(&Default::default());
        let dummy_d = self.cloud_depth_tex.create_view(&Default::default());
        for p in 0..n {
            let ubo = CapUniform::build(cam, gpu.rebase.anchor_mm, [pw, ph], p, 0.0);
            rd.queue
                .write_buffer(&self.ubo_bufs[p], 0, bytemuck::bytes_of(&ubo));
            let bg_cnt = self.make_bg(&rd.device, p, &dummy_c, &dummy_d);
            {
                let mut pass = begin_color_pass(enc, "sec-cnt", &counts_v, true);
                pass.set_pipeline(&self.count_pipe);
                pass.set_bind_group(1, &bg_cnt, &[]);
                gpu.draw_opaque_triangles(&mut pass);
            }
            let bg_cap = self.make_bg(&rd.device, p, &counts_v, &dummy_d);
            let mut pass = begin_cad_pass(enc, color_v, depth_v, None);
            pass.set_pipeline(&self.cap_pipe);
            pass.set_bind_group(0, &gpu.bind_group, &[]);
            pass.set_bind_group(1, &bg_cap, &[]);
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
        [w, h]: [u32; 2],
        edl: f32,
    ) {
        if gpu.marker_count() == 0 {
            self.release_cloud_targets(&rd.device);
            return;
        }
        if edl <= 1.0e-4 || !gpu.has_point_cloud() {
            self.release_cloud_targets(&rd.device);
            let mut pass = begin_cad_pass(enc, color_v, depth_v, None);
            gpu.draw_points_pass(&mut pass);
            return;
        }
        let (pw, ph) = (w.max(1), h.max(1));
        if self.cloud_size != [pw, ph] {
            self.cloud_color_tex = alloc_rt(&rd.device, "cld-col", pw, ph, self.color_format);
            self.cloud_depth_tex = alloc_rt(&rd.device, "cld-dep", pw, ph, DEPTH_FORMAT);
            self.cloud_size = [pw, ph];
        }
        let cc_v = self.cloud_color_tex.create_view(&Default::default());
        let cd_v = self.cloud_depth_tex.create_view(&Default::default());
        {
            let mut pass = begin_cad_pass(enc, &cc_v, &cd_v, Some(wgpu::Color::TRANSPARENT));
            gpu.draw_points_pass(&mut pass);
        }
        let slot = MAX_CLIP_PLANES;
        let ubo = CapUniform::build(cam, gpu.rebase.anchor_mm, [pw, ph], 0, edl);
        rd.queue
            .write_buffer(&self.ubo_bufs[slot], 0, bytemuck::bytes_of(&ubo));
        let bg_edl = self.make_bg(&rd.device, slot, &cc_v, &cd_v);
        let mut pass = begin_cad_pass(enc, color_v, depth_v, None);
        pass.set_pipeline(&self.edl_pipe);
        pass.set_bind_group(0, gpu.frame_bind_group(), &[]);
        pass.set_bind_group(1, &bg_edl, &[]);
        pass.draw(0..3, 0..1);
    }

    fn make_bg(
        &self,
        dev: &wgpu::Device,
        slot: usize,
        src: &wgpu::TextureView,
        dep: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        let entries = [
            wgpu::BindGroupEntry {
                binding: 0,
                resource: self.ubo_bufs[slot].as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(src),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(dep),
            },
        ];
        dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sec-bg"),
            layout: &self.bgl,
            entries: &entries,
        })
    }

    fn release_cloud_targets(&mut self, dev: &wgpu::Device) {
        if self.cloud_size != [4, 4] {
            self.cloud_color_tex = alloc_rt(dev, "cld-col", 4, 4, self.color_format);
            self.cloud_depth_tex = alloc_rt(dev, "cld-dep", 4, 4, DEPTH_FORMAT);
            self.cloud_size = [4, 4];
        }
    }
}

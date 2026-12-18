//! `EdlPass`: PointCloud Eye-Dome Lighting (`fs_edl`) pass with cached `TextureView`s and
//! `BindGroup` (`0` per-frame GPU allocations when `cloud_size` is unchanged). Cloud points come
//! from the compute rasterizer (`PointRaster`) when it runs, otherwise from splats.

use crate::device::RenderDevice;
use crate::pass_util::{build_entry_pipeline, create_tex_2d, tex_bgl_entry};
use crate::pipelines::{DEPTH_FORMAT, begin_cad_pass, bgl_entry};
use crate::points_cs::PointRaster;
use crate::scene_gpu::SceneGpu;
use crate::shaders::CLIP_WGSL;
use bytemuck::{Pod, Zeroable};
use laika_viewer_geometry::OrbitCamera;
use wgpu::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct CapUniform {
    eye_rel: [f32; 4],
    cam_right: [f32; 4],
    cam_up: [f32; 4],
    cam_fwd: [f32; 4],
    params: [f32; 4],
}

const _: () = assert!(core::mem::size_of::<CapUniform>() == 80);

impl CapUniform {
    pub(crate) fn build(
        cam: &OrbitCamera,
        anc: [f64; 3],
        [w, h]: [u32; 2],
        plane: usize,
        edl: f32,
    ) -> Self {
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

pub(crate) fn alloc_rt(
    dev: &wgpu::Device,
    label: &str,
    w: u32,
    h: u32,
    fmt: wgpu::TextureFormat,
) -> (wgpu::Texture, wgpu::TextureView) {
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    let tex = create_tex_2d(dev, label, w, h, fmt, usage);
    let view = tex.create_view(&Default::default());
    (tex, view)
}

pub(crate) fn make_sec_bg(
    dev: &wgpu::Device,
    bgl: &wgpu::BindGroupLayout,
    ubo: &wgpu::Buffer,
    src: &wgpu::TextureView,
    dep: &wgpu::TextureView,
) -> wgpu::BindGroup {
    let entries = [
        wgpu::BindGroupEntry {
            binding: 0,
            resource: ubo.as_entire_binding(),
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
        layout: bgl,
        entries: &entries,
    })
}

/// Cached offscreen `PointCloud` color/depth attachments and `fs_edl` resolve pipeline.
pub struct EdlPass {
    color_format: wgpu::TextureFormat,
    bgl: wgpu::BindGroupLayout,
    ubo_buf: wgpu::Buffer,
    edl_pipe: wgpu::RenderPipeline,
    cloud_color_tex: wgpu::Texture,
    cloud_depth_tex: wgpu::Texture,
    cloud_color_view: wgpu::TextureView,
    cloud_depth_view: wgpu::TextureView,
    bg_edl: wgpu::BindGroup,
    cloud_size: [u32; 2],
    pub points: PointRaster,
}

impl EdlPass {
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
            label: Some("edl-bgl"),
            entries: &entries,
        });
        let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("edl-pl"),
            bind_group_layouts: &[Some(scene_bgl), Some(&bgl)],
            immediate_size: 0,
        });
        let sh = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("edl-clip"),
            source: wgpu::ShaderSource::Wgsl(CLIP_WGSL.into()),
        });
        Self::from_shared(dev, fmt, scene_bgl, bgl, &pl, &sh)
    }

    pub(crate) fn from_shared(
        dev: &wgpu::Device,
        fmt: wgpu::TextureFormat,
        scene_bgl: &wgpu::BindGroupLayout,
        bgl: wgpu::BindGroupLayout,
        pl: &wgpu::PipelineLayout,
        sh: &wgpu::ShaderModule,
    ) -> Self {
        let zero: CapUniform = bytemuck::Zeroable::zeroed();
        let ubo_buf = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("edl-ubo"),
            contents: bytemuck::bytes_of(&zero),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let edl_pipe = build_entry_pipeline(dev, pl, sh, "vs_fs", "fs_edl", &[], fmt, None, true);
        let (cloud_color_tex, cloud_color_view) = alloc_rt(dev, "cld-col", 4, 4, fmt);
        let (cloud_depth_tex, cloud_depth_view) = alloc_rt(dev, "cld-dep", 4, 4, DEPTH_FORMAT);
        let bg_edl = make_sec_bg(dev, &bgl, &ubo_buf, &cloud_color_view, &cloud_depth_view);
        Self {
            color_format: fmt,
            bgl,
            ubo_buf,
            edl_pipe,
            cloud_color_tex,
            cloud_depth_tex,
            cloud_color_view,
            cloud_depth_view,
            bg_edl,
            cloud_size: [4, 4],
            points: PointRaster::new(dev, fmt, scene_bgl),
        }
    }

    fn resize_targets(&mut self, dev: &wgpu::Device, size: [u32; 2]) {
        if self.cloud_size != size {
            let (ct, cv) = alloc_rt(dev, "cld-col", size[0], size[1], self.color_format);
            let (dt, dv) = alloc_rt(dev, "cld-dep", size[0], size[1], DEPTH_FORMAT);
            self.bg_edl = make_sec_bg(dev, &self.bgl, &self.ubo_buf, &cv, &dv);
            (self.cloud_color_tex, self.cloud_depth_tex) = (ct, dt);
            (self.cloud_color_view, self.cloud_depth_view) = (cv, dv);
            self.cloud_size = size;
        }
    }

    pub fn release_if_idle(&mut self, dev: &wgpu::Device) {
        self.resize_targets(dev, [4, 4]);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn encode(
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
            self.release_if_idle(&rd.device);
            return;
        }
        let sz = [w.max(1), h.max(1)];
        if edl <= 1.0e-4 || !gpu.has_point_cloud() {
            self.release_if_idle(&rd.device);
            let cs = self.points.encode(rd, enc, gpu, depth_v, sz, true);
            let mut pass = begin_cad_pass(enc, color_v, depth_v, None);
            self.draw_points(&mut pass, gpu, cs);
            return;
        }
        self.resize_targets(&rd.device, sz);
        let cs = self.points.encode(rd, enc, gpu, depth_v, sz, false);
        {
            let clear = Some(wgpu::Color::TRANSPARENT);
            let mut pass =
                begin_cad_pass(enc, &self.cloud_color_view, &self.cloud_depth_view, clear);
            self.draw_points(&mut pass, gpu, cs);
        }
        let ubo = CapUniform::build(cam, gpu.rebase.anchor_mm, sz, 0, edl);
        rd.queue
            .write_buffer(&self.ubo_buf, 0, bytemuck::bytes_of(&ubo));
        let mut pass = begin_cad_pass(enc, color_v, depth_v, None);
        pass.set_pipeline(&self.edl_pipe);
        pass.set_bind_group(0, gpu.frame_bind_group(), &[]);
        pass.set_bind_group(1, &self.bg_edl, &[]);
        pass.draw(0..3, 0..1);
    }

    fn draw_points<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, gpu: &'a SceneGpu, cs: bool) {
        if cs {
            self.points.draw(pass, gpu);
        } else {
            gpu.draw_points_pass(pass);
        }
    }
}

//! `SsaoPass`: half/DPR-scaled Jimenez GTAO horizon occlusion + scene-bounded floor contact
//! shadows + depth-aware bilateral upsample + full-resolution crisp Arctic silhouettes.

use crate::device::RenderDevice;
use crate::pass_util::{begin_color_pass, build_entry_pipeline, create_tex_2d, tex_bgl_entry};
use crate::pipelines::bgl_entry;
use crate::shaders::SSAO_WGSL;
use bytemuck::{Pod, Zeroable};
use laika_viewer_geometry::{CPlane, OrbitCamera};
use laika_viewer_model::MM_PER_METRE;
use wgpu::util::DeviceExt;

/// `144`-byte (`9 x 16 B`) uniform block driving `ssao.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct SsaoUniform {
    pub eye_rel: [f32; 4],
    pub cam_right: [f32; 4],
    pub cam_up: [f32; 4],
    pub cam_fwd: [f32; 4],
    pub cplane_o: [f32; 4], // [ao_width_px, ao_height_px, 0, dist_mm | ortho_span_mm]
    pub cplane_n: [f32; 4], // [cplane_nx, cplane_ny, cplane_nz, ao_radius_mm]
    pub params: [f32; 4],   // [full_width_px, full_height_px, ground_radius_mm, strength]
    pub ground_bounds: [f32; 4], // [footprint_cx_rel, footprint_cy_rel, footprint_reach_mm, ground_on]
    pub ambient: [f32; 4],       // [outline_px, sample_reach_cap_px, ground_height_rel_mm, 0]
}

const _: () = assert!(core::mem::size_of::<SsaoUniform>() == 144);

impl SsaoUniform {
    pub fn from_camera(
        cam: &OrbitCamera,
        cp: &CPlane,
        anc: [f64; 3],
        [w, h]: [u32; 2],
        [r_ao, r_gnd, floor]: [f64; 3],
    ) -> Self {
        let (vw, vh) = (f64::from(w.max(1)), f64::from(h.max(1)));
        let aspect = (vw / vh).max(1.0e-3);
        let dist_mm = (cam.distance_m * MM_PER_METRE).max(1.0);
        let (r, u, f) = cam.basis();
        let eye = cam.eye_mm();
        let (sx, sy, z0, z1) = if cam.orthographic {
            let hh = cam.ortho_half_height_mm().max(1.0e-3);
            (hh * aspect, hh, dist_mm * 8.0, dist_mm * 16.0)
        } else {
            let th = (0.5 * cam.fov_y_rad).tan();
            (th * aspect, th, (dist_mm * 2.0e-2).max(0.05), dist_mm)
        };
        let v4 = |v: [f64; 3], w_f: f64| [v[0] as f32, v[1] as f32, v[2] as f32, w_f as f32];
        let rel = |p: [f64; 3]| [p[0] - anc[0], p[1] - anc[1], p[2] - anc[2]];
        Self {
            eye_rel: v4(rel(eye), if cam.orthographic { 1.0 } else { 0.0 }),
            cam_right: v4(r, sx),
            cam_up: v4(u, sy),
            cam_fwd: v4(f, z0),
            cplane_o: [vw as f32, vh as f32, 0.0, z1 as f32],
            cplane_n: v4(cp.z_axis, r_ao),
            params: [vw as f32, vh as f32, r_gnd as f32, 1.0],
            ground_bounds: [0.0, 0.0, 0.0, 1.0],
            ambient: [0.0, 128.0, (floor - anc[2]) as f32, 0.0],
        }
    }
}

/// Reusable GPU pipelines, cached bind groups, and half/DPR-scaled `R8Unorm` ping-pong targets.
pub struct SsaoPass {
    bgl: wgpu::BindGroupLayout,
    ubo_buf: wgpu::Buffer,
    ao_pipe: wgpu::RenderPipeline,
    blur_x_pipe: wgpu::RenderPipeline,
    composite_pipe: wgpu::RenderPipeline,
    ping_tex: wgpu::Texture,
    pong_tex: wgpu::Texture,
    ping_v: wgpu::TextureView,
    pong_v: wgpu::TextureView,
    bgs: Option<(wgpu::TextureView, wgpu::BindGroup, wgpu::BindGroup)>,
    ao_size_px: [u32; 2],
    pub outline_px: f32,
    pub ground: bool,
    pub ambient: [f64; 3],
    pub footprint: [f64; 3],
    pub ppp: f32,
}

impl SsaoPass {
    pub fn new(rd: &RenderDevice, color_format: wgpu::TextureFormat) -> Self {
        let dev = &rd.device;
        let entries = [
            tex_bgl_entry(0, wgpu::TextureSampleType::Depth),
            bgl_entry(1, wgpu::BufferBindingType::Uniform),
            tex_bgl_entry(2, wgpu::TextureSampleType::Float { filterable: false }),
        ];
        let bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ssao-bgl"),
            entries: &entries,
        });
        let layout = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ssao-layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let shader = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ssao-wgsl"),
            source: wgpu::ShaderSource::Wgsl(SSAO_WGSL.into()),
        });
        let zero: SsaoUniform = bytemuck::Zeroable::zeroed();
        let ubo_buf = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ssao-ubo"),
            contents: bytemuck::bytes_of(&zero),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let r8 = wgpu::TextureFormat::R8Unorm;
        let blend = Some(wgpu::BlendState::ALPHA_BLENDING);
        let (ping_tex, pong_tex) = (alloc_r8(dev, 16, 16), alloc_r8(dev, 16, 16));
        let ping_v = ping_tex.create_view(&Default::default());
        let pong_v = pong_tex.create_view(&Default::default());
        Self {
            ao_pipe: build_entry_pipeline(
                dev,
                &layout,
                &shader,
                "vs_main",
                "fs_ao",
                &[],
                r8,
                None,
                false,
            ),
            blur_x_pipe: build_entry_pipeline(
                dev,
                &layout,
                &shader,
                "vs_main",
                "fs_blur_x",
                &[],
                r8,
                None,
                false,
            ),
            composite_pipe: build_entry_pipeline(
                dev,
                &layout,
                &shader,
                "vs_main",
                "fs_composite_y",
                &[],
                color_format,
                blend,
                false,
            ),
            bgl,
            ubo_buf,
            ping_tex,
            pong_tex,
            ping_v,
            pong_v,
            bgs: None,
            ao_size_px: [16, 16],
            outline_px: 0.0,
            ground: true,
            ambient: [0.0; 3],
            footprint: [0.0; 3],
            ppp: 1.0,
        }
    }

    fn resize_r8(&mut self, dev: &wgpu::Device, size: [u32; 2]) {
        if self.ao_size_px != size {
            self.ping_tex = alloc_r8(dev, size[0], size[1]);
            self.pong_tex = alloc_r8(dev, size[0], size[1]);
            self.ping_v = self.ping_tex.create_view(&Default::default());
            self.pong_v = self.pong_tex.create_view(&Default::default());
            self.bgs = None;
            self.ao_size_px = size;
        }
    }

    /// Shrink half-resolution ping-pong buffers back to `16x16` (`512 B`) when leaving Arctic.
    pub fn release_if_idle(&mut self, dev: &wgpu::Device) {
        self.resize_r8(dev, [16, 16]);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn encode(
        &mut self,
        rd: &RenderDevice,
        enc: &mut wgpu::CommandEncoder,
        depth_v: &wgpu::TextureView,
        color_v: &wgpu::TextureView,
        cam: &OrbitCamera,
        cp: &CPlane,
        anc: [f64; 3],
        [w, h]: [u32; 2],
    ) {
        let (pw, ph) = (w.max(1), h.max(1));
        let ao_active = self.ambient[0] > 0.0 || (self.ground && self.ambient[1] > 0.0);
        let scale = (1.0 / self.ppp.max(1.0)).clamp(0.25, 0.5);
        let [aw, ah] = if ao_active {
            let sz = [
                ((pw as f32 * scale).ceil() as u32).max(16),
                ((ph as f32 * scale).ceil() as u32).max(16),
            ];
            self.resize_r8(&rd.device, sz);
            sz
        } else {
            self.release_if_idle(&rd.device);
            [16, 16]
        };
        let mut ubo = SsaoUniform::from_camera(cam, cp, anc, [pw, ph], self.ambient);
        (ubo.cplane_o[0], ubo.cplane_o[1]) = (aw as f32, ah as f32);
        (ubo.ambient[0], ubo.ambient[1]) = (self.outline_px.max(0.0), 128.0 / scale);
        ubo.ground_bounds = [
            (self.footprint[0] - anc[0]) as f32,
            (self.footprint[1] - anc[1]) as f32,
            self.footprint[2].max(0.0) as f32,
            if self.ground { 1.0 } else { 0.0 },
        ];
        rd.queue
            .write_buffer(&self.ubo_buf, 0, bytemuck::bytes_of(&ubo));

        if self.bgs.as_ref().is_none_or(|(dv, _, _)| dv != depth_v) {
            let bg_pong = self.make_bg(&rd.device, depth_v, &self.pong_v);
            let bg_ping = self.make_bg(&rd.device, depth_v, &self.ping_v);
            self.bgs = Some((depth_v.clone(), bg_pong, bg_ping));
        }
        let Some((_, bg_pong, bg_ping)) = &self.bgs else {
            return;
        };
        if ao_active {
            for (lbl, view, pipe, bg) in [
                ("ssao-raw", &self.ping_v, &self.ao_pipe, bg_pong),
                ("ssao-bx", &self.pong_v, &self.blur_x_pipe, bg_ping),
            ] {
                let mut pass = begin_color_pass(enc, lbl, view, true);
                pass.set_pipeline(pipe);
                pass.set_bind_group(0, bg, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        let mut pass = begin_color_pass(enc, "ssao-cy", color_v, false);
        pass.set_pipeline(&self.composite_pipe);
        pass.set_bind_group(0, bg_pong, &[]);
        pass.draw(0..3, 0..1);
    }

    fn make_bg(
        &self,
        dev: &wgpu::Device,
        dv: &wgpu::TextureView,
        sv: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        let tex = |b, v| wgpu::BindGroupEntry {
            binding: b,
            resource: wgpu::BindingResource::TextureView(v),
        };
        let ubo = wgpu::BindGroupEntry {
            binding: 1,
            resource: self.ubo_buf.as_entire_binding(),
        };
        dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ssao-bg"),
            layout: &self.bgl,
            entries: &[tex(0, dv), ubo, tex(2, sv)],
        })
    }
}

fn alloc_r8(dev: &wgpu::Device, w: u32, h: u32) -> wgpu::Texture {
    let u = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    create_tex_2d(dev, "ssao-r8", w, h, wgpu::TextureFormat::R8Unorm, u)
}

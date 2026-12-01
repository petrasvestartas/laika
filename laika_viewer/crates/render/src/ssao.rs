//! `SsaoPass`: screen-space Jimenez GTAO horizon occlusion + 3D `CPlane` ground-plane
//! contact shadows + one-sided Arctic silhouettes + 2-pass cross-bilateral filter.

use crate::device::{DisplayStyle, RenderDevice};
use crate::packet::{begin_color_pass, build_entry_pipeline, create_tex_2d, tex_bgl_entry};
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
    pub cplane_o: [f32; 4],
    pub cplane_n: [f32; 4],
    pub params: [f32; 4],
    pub light_dir: [f32; 4],
    pub outline: [f32; 4],
}

const _: () = assert!(core::mem::size_of::<SsaoUniform>() == 144);

impl SsaoUniform {
    pub fn from_camera(
        cam: &OrbitCamera,
        cp: &CPlane,
        anc: [f64; 3],
        [w, h]: [u32; 2],
        style: DisplayStyle,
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
        let arctic = style == DisplayStyle::Arctic;
        let ao_r = (if arctic {
            (dist_mm * 0.04).clamp(10.0, 200.0)
        } else {
            (dist_mm * 0.16).clamp(35.0, 900.0)
        }) as f32;
        let gnd_r = (dist_mm * 0.42).clamp(90.0, 2_400.0) as f32;
        let strength = if arctic { 0.45 } else { 0.78 };
        let v4 = |v: [f64; 3], w_f: f64| [v[0] as f32, v[1] as f32, v[2] as f32, w_f as f32];
        let rel = |p: [f64; 3]| [p[0] - anc[0], p[1] - anc[1], p[2] - anc[2]];
        Self {
            eye_rel: v4(rel(eye), f64::from(u8::from(cam.orthographic))),
            cam_right: v4(r, sx),
            cam_up: v4(u, sy),
            cam_fwd: v4(f, z0),
            cplane_o: v4(rel(cp.origin_mm), z1),
            cplane_n: v4(cp.z_axis, f64::from(ao_r)),
            params: [vw as f32, vh as f32, gnd_r, strength],
            light_dir: [0.485_1, -0.379_0, 0.788_0, 1.0],
            outline: [0.0; 4],
        }
    }
}

/// Reusable GPU pipelines and cached `R8Unorm` ping-pong targets for GTAO, floor shadows & outlines.
pub struct SsaoPass {
    bgl: wgpu::BindGroupLayout,
    ubo_buf: wgpu::Buffer,
    ao_pipe: wgpu::RenderPipeline,
    blur_x_pipe: wgpu::RenderPipeline,
    composite_pipe: wgpu::RenderPipeline,
    ping_tex: wgpu::Texture,
    pong_tex: wgpu::Texture,
    size_px: [u32; 2],
    pub outline_px: f32,
    pub ground: bool,
    pub ao_enabled: bool,
    pub floor_z_mm: Option<f64>,
}

fn alloc_r8(dev: &wgpu::Device, w: u32, h: u32) -> wgpu::Texture {
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    create_tex_2d(dev, "ssao-r8", w, h, wgpu::TextureFormat::R8Unorm, usage)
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
        let sh = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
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
        let alpha = Some(wgpu::BlendState::ALPHA_BLENDING);
        Self {
            ao_pipe: build_entry_pipeline(
                dev,
                &layout,
                &sh,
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
                &sh,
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
                &sh,
                "vs_main",
                "fs_composite_y",
                &[],
                color_format,
                alpha,
                false,
            ),
            bgl,
            ubo_buf,
            ping_tex: alloc_r8(dev, 16, 16),
            pong_tex: alloc_r8(dev, 16, 16),
            size_px: [16, 16],
            outline_px: 0.0,
            ground: true,
            ao_enabled: true,
            floor_z_mm: None,
        }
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
        style: DisplayStyle,
    ) {
        let (pw, ph) = (w.max(1), h.max(1));
        if self.size_px != [pw, ph] {
            self.ping_tex = alloc_r8(&rd.device, pw, ph);
            self.pong_tex = alloc_r8(&rd.device, pw, ph);
            self.size_px = [pw, ph];
        }
        let mut eff_cp = cp.clone();
        if let Some(z_min) = self.floor_z_mm
            && (eff_cp.z_axis[2] - 1.0).abs() < 1.0e-3
        {
            eff_cp.origin_mm[2] = z_min;
        }
        let eff_outline = if self.outline_px > 0.0 {
            self.outline_px.max(1.05)
        } else {
            0.0
        };
        let mut ubo = SsaoUniform {
            outline: [eff_outline, 0.0, 0.0, 0.0],
            ..SsaoUniform::from_camera(cam, &eff_cp, anc, [pw, ph], style)
        };
        if !self.ao_enabled {
            ubo.params[3] = 0.0;
        }
        ubo.light_dir[3] = f32::from(u8::from(self.ground && self.ao_enabled));
        rd.queue
            .write_buffer(&self.ubo_buf, 0, bytemuck::bytes_of(&ubo));

        let ping_v = self.ping_tex.create_view(&Default::default());
        let pong_v = self.pong_tex.create_view(&Default::default());
        for (lbl, view, clr, pipe, bg) in [
            (
                "ssao-raw",
                &ping_v,
                true,
                &self.ao_pipe,
                self.make_bg(&rd.device, depth_v, &pong_v),
            ),
            (
                "ssao-bx",
                &pong_v,
                true,
                &self.blur_x_pipe,
                self.make_bg(&rd.device, depth_v, &ping_v),
            ),
            (
                "ssao-cy",
                color_v,
                false,
                &self.composite_pipe,
                self.make_bg(&rd.device, depth_v, &pong_v),
            ),
        ] {
            let mut pass = begin_color_pass(enc, lbl, view, clr);
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, &bg, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn make_bg(
        &self,
        dev: &wgpu::Device,
        depth_v: &wgpu::TextureView,
        src_v: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        let entries = [
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(depth_v),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: self.ubo_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(src_v),
            },
        ];
        dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ssao-bg"),
            layout: &self.bgl,
            entries: &entries,
        })
    }
}

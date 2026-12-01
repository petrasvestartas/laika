//! `SsaoPass`: screen-space Jimenez GTAO horizon occlusion + 3D `CPlane` ground-plane
//! contact shadows + 2-pass separable cross-bilateral filter for Arctic & Studio modes.

use crate::device::{DisplayStyle, RenderDevice};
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
    pub outline: [f32; 4], // x = outline half width px (0 = none), the Arctic silhouettes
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
        // Arctic: the Session Viewer's faint occlusion in creases only, a small radius at under half strength
        let arctic = style == DisplayStyle::Arctic;
        let ao_r = if arctic { (dist_mm * 0.04).clamp(10.0, 200.0) } else { (dist_mm * 0.16).clamp(35.0, 900.0) } as f32;
        let gnd_r = (dist_mm * 0.42).clamp(90.0, 2_400.0) as f32;
        let strength = if arctic { 0.45 } else { 0.78 };
        let v4 = |v: [f64; 3], w_f: f64| [v[0] as f32, v[1] as f32, v[2] as f32, w_f as f32];
        let rel = |p: [f64; 3]| [p[0] - anc[0], p[1] - anc[1], p[2] - anc[2]];
        Self {
            eye_rel: v4(rel(eye), if cam.orthographic { 1.0 } else { 0.0 }),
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

/// Reusable GPU pipelines and cached `R8Unorm` ping-pong targets for GTAO + floor shadows.
pub struct SsaoPass {
    bgl: wgpu::BindGroupLayout,
    ubo_buf: wgpu::Buffer,
    ao_pipe: wgpu::RenderPipeline,
    blur_x_pipe: wgpu::RenderPipeline,
    composite_pipe: wgpu::RenderPipeline,
    ping_tex: wgpu::Texture,
    pong_tex: wgpu::Texture,
    size_px: [u32; 2],
    pub outline_px: f32, // width of the black silhouette outline around every solid, px; 0 draws none
    pub ground: bool,    // contact shadows on the construction plane under the solids
}

fn tex_bgl_entry(binding: u32, sample_type: wgpu::TextureSampleType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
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
        Self {
            ao_pipe: fs_pipe(dev, &layout, &shader, "fs_ao", r8, false),
            blur_x_pipe: fs_pipe(dev, &layout, &shader, "fs_blur_x", r8, false),
            composite_pipe: fs_pipe(dev, &layout, &shader, "fs_composite_y", color_format, true),
            bgl,
            ubo_buf,
            ping_tex: alloc_r8(dev, 16, 16),
            pong_tex: alloc_r8(dev, 16, 16),
            size_px: [16, 16],
            outline_px: 0.0,
            ground: true,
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
        let outline = [0.5 * self.outline_px.max(0.0), 0.0, 0.0, 0.0];
        let mut ubo = SsaoUniform { outline, ..SsaoUniform::from_camera(cam, cp, anc, [pw, ph], style) };
        ubo.light_dir[3] = if self.ground { 1.0 } else { 0.0 };
        rd.queue.write_buffer(&self.ubo_buf, 0, bytemuck::bytes_of(&ubo));

        let ping_v = self.ping_tex.create_view(&Default::default());
        let pong_v = self.pong_tex.create_view(&Default::default());
        let bg_ao = self.make_bg(&rd.device, depth_v, &pong_v);
        let bg_bx = self.make_bg(&rd.device, depth_v, &ping_v);
        let bg_cy = self.make_bg(&rd.device, depth_v, &pong_v);

        run_fs(enc, "ssao-raw", &ping_v, true, &self.ao_pipe, &bg_ao);
        run_fs(enc, "ssao-bx", &pong_v, true, &self.blur_x_pipe, &bg_bx);
        run_fs(enc, "ssao-cy", color_v, false, &self.composite_pipe, &bg_cy);
    }

    fn make_bg(&self, dev: &wgpu::Device, depth_v: &wgpu::TextureView, src_v: &wgpu::TextureView) -> wgpu::BindGroup {
        let tex = |b, v| wgpu::BindGroupEntry {
            binding: b,
            resource: wgpu::BindingResource::TextureView(v),
        };
        dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ssao-bg"),
            layout: &self.bgl,
            entries: &[
                tex(0, depth_v),
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.ubo_buf.as_entire_binding(),
                },
                tex(2, src_v),
            ],
        })
    }
}

fn alloc_r8(dev: &wgpu::Device, w: u32, h: u32) -> wgpu::Texture {
    dev.create_texture(&wgpu::TextureDescriptor {
        label: Some("ssao-r8"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

fn fs_pipe(
    dev: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    fs_entry: &str,
    format: wgpu::TextureFormat,
    blend: bool,
) -> wgpu::RenderPipeline {
    dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fs_entry),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fs_entry),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: blend.then_some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn run_fs(
    enc: &mut wgpu::CommandEncoder,
    label: &str,
    target: &wgpu::TextureView,
    clear_zero: bool,
    pipe: &wgpu::RenderPipeline,
    bg: &wgpu::BindGroup,
) {
    let load = if clear_zero {
        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
    } else {
        wgpu::LoadOp::Load
    };
    let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipe);
    pass.set_bind_group(0, bg, &[]);
    pass.draw(0..3, 0..1);
}

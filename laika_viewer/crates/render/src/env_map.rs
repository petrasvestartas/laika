//! `EnvMap`: one-time GPU bake of the procedural studio environment (`ibl.wgsl`) into an
//! `Rgba16Float` GGX-prefiltered specular cube (`SPEC_MIPS` roughness levels), a `16²` irradiance
//! cube and an `Rg16Float` split-sum BRDF lookup table. No asset files are read.

use crate::pass_util::color_att;
use crate::shaders::IBL_WGSL;

pub const SPEC_SIZE: u32 = 128;
pub const SPEC_MIPS: u32 = 6;
pub const IRR_SIZE: u32 = 16;
pub const LUT_SIZE: u32 = 64;
const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const LUT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;

/// Baked IBL textures; the bake pipelines live only until the first `encode_bake_once`.
pub struct EnvMap {
    pub spec_view: wgpu::TextureView,
    pub irr_view: wgpu::TextureView,
    pub lut_view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    textures: [wgpu::Texture; 3],
    bake: Option<[wgpu::RenderPipeline; 3]>,
}

impl EnvMap {
    pub fn new(dev: &wgpu::Device) -> Self {
        let spec = env_texture(dev, "ibl-specular", SPEC_SIZE, SPEC_MIPS, 6, HDR);
        let irr = env_texture(dev, "ibl-irradiance", IRR_SIZE, 1, 6, HDR);
        let lut = env_texture(dev, "ibl-brdf-lut", LUT_SIZE, 1, 1, LUT);
        let cube = wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::Cube),
            ..Default::default()
        };
        let linear = wgpu::FilterMode::Linear;
        let sampler = dev.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ibl-sampler"),
            mag_filter: linear,
            min_filter: linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ibl-bake"),
            source: wgpu::ShaderSource::Wgsl(IBL_WGSL.into()),
        });
        let layout = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ibl-bake-layout"),
            bind_group_layouts: &[],
            immediate_size: 0,
        });
        let pipe = |fs: &str, format| bake_pipeline(dev, &layout, &module, fs, format);
        Self {
            spec_view: spec.create_view(&cube),
            irr_view: irr.create_view(&cube),
            lut_view: lut.create_view(&Default::default()),
            sampler,
            bake: Some([
                pipe("fs_specular", HDR),
                pipe("fs_irradiance", HDR),
                pipe("fs_brdf_lut", LUT),
            ]),
            textures: [spec, irr, lut],
        }
    }

    pub fn is_baked(&self) -> bool {
        self.bake.is_none()
    }

    /// Record the `6 × SPEC_MIPS + 6 + 1` bake passes the first time only; each pass draws one
    /// fullscreen triangle whose `instance_index` names its face, mip or table.
    pub fn encode_bake_once(&mut self, enc: &mut wgpu::CommandEncoder) {
        let Some([spec_pipe, irr_pipe, lut_pipe]) = self.bake.take() else {
            return;
        };
        let [spec, irr, lut] = &self.textures;
        for mip in 0..SPEC_MIPS {
            for face in 0..6 {
                draw_slot(enc, &face_view(spec, face, mip), &spec_pipe, mip * 6 + face);
            }
        }
        for face in 0..6 {
            draw_slot(enc, &face_view(irr, face, 0), &irr_pipe, face);
        }
        draw_slot(enc, &face_view(lut, 0, 0), &lut_pipe, 0);
    }
}

fn env_texture(
    dev: &wgpu::Device,
    label: &str,
    size: u32,
    mips: u32,
    layers: u32,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    dev.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: layers,
        },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

fn face_view(tex: &wgpu::Texture, face: u32, mip: u32) -> wgpu::TextureView {
    tex.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2),
        base_mip_level: mip,
        mip_level_count: Some(1),
        base_array_layer: face,
        array_layer_count: Some(1),
        ..Default::default()
    })
}

fn draw_slot(
    enc: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    pipe: &wgpu::RenderPipeline,
    slot: u32,
) {
    let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("ibl-bake"),
        color_attachments: &[color_att(
            view,
            None,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
        )],
        ..Default::default()
    });
    pass.set_pipeline(pipe);
    pass.draw(0..3, slot..slot + 1);
}

fn bake_pipeline(
    dev: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    fs: &str,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fs),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_bake"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fs),
            targets: &[Some(format.into())],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

//! `RealisticPass`: the `Realistic` display style. Dielectric PBR solids (`pbr.wgsl`) lit by the
//! baked studio IBL (`EnvMap`) and a cached shadow-casting key light (`ShadowMap`), drawn over an
//! alpha-blended ground shadow catcher placed under the scene's lowest point.

use crate::device::{MAX_CLIP_PLANES, RenderDevice, RenderOptions};
use crate::env_map::{EnvMap, SPEC_MIPS};
use crate::packet::ScenePacket;
use crate::pipelines::{DEPTH_FORMAT, bgl_entry, mesh_vbo_layout};
use crate::scene_gpu::SceneGpu;
use crate::shaders::REALISTIC_WGSL;
use crate::shadow_map::{KEY_LIGHT_DIR, SHADOW_SIZE, ShadowKey, ShadowMap, fit_light_frustum};
use bytemuck::{Pod, Zeroable};

/// Key-light irradiance and IBL scale in linear units, chosen so a white surface facing the key
/// light reaches the tone curve's shoulder; `ROUGHNESS` is the CAD-colour dielectric default.
const KEY_IRRADIANCE: f32 = 2.2;
const EXPOSURE: f32 = 0.85;
const IBL_INTENSITY: f32 = 0.8;
const ROUGHNESS: f32 = 0.5;
const CATCHER_STRENGTH: f32 = 0.4;

/// `128`-byte `@group(1) @binding(0)` block (`shadow.wgsl` `Realistic`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct RealisticUniform {
    pub light_view_proj: [f32; 16],
    pub key: [f32; 4],
    pub shadow: [f32; 4],
    pub ground: [f32; 4],
    pub env: [f32; 4],
}

const _: () = assert!(core::mem::size_of::<RealisticUniform>() == 128);

type Bounds = Option<([f64; 3], [f64; 3])>;

pub struct RealisticPass {
    env: EnvMap,
    pub shadow: ShadowMap,
    ubo: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    opaque_pipe: wgpu::RenderPipeline,
    trans_pipe: wgpu::RenderPipeline,
    catcher_pipe: wgpu::RenderPipeline,
    bounds: Option<([u64; 3], Bounds)>,
    catcher_on: bool,
}

impl RealisticPass {
    pub fn new(
        rd: &RenderDevice,
        fmt: wgpu::TextureFormat,
        frame_bgl: &wgpu::BindGroupLayout,
    ) -> Self {
        let dev = &rd.device;
        let ubo = dev.create_buffer(&wgpu::BufferDescriptor {
            label: Some("realistic-ubo"),
            size: 128,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("realistic"),
            source: wgpu::ShaderSource::Wgsl(REALISTIC_WGSL.into()),
        });
        let (env, shadow) = (
            EnvMap::new(dev),
            ShadowMap::new(dev, &module, frame_bgl, &ubo),
        );
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let tex = |binding, view_dimension, sample_type| {
            let ty = wgpu::BindingType::Texture {
                sample_type,
                view_dimension,
                multisampled: false,
            };
            entry(binding, ty)
        };
        let (cube, d2) = (
            wgpu::TextureViewDimension::Cube,
            wgpu::TextureViewDimension::D2,
        );
        let hdr = wgpu::TextureSampleType::Float { filterable: true };
        let sampler = |kind| wgpu::BindingType::Sampler(kind);
        let bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("realistic-bgl"),
            entries: &[
                bgl_entry(0, wgpu::BufferBindingType::Uniform),
                tex(1, cube, hdr),
                tex(2, cube, hdr),
                tex(3, d2, hdr),
                entry(4, sampler(wgpu::SamplerBindingType::Filtering)),
                tex(5, d2, wgpu::TextureSampleType::Depth),
                entry(6, sampler(wgpu::SamplerBindingType::Comparison)),
            ],
        });
        let view = |binding, v| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(v),
        };
        let samp = |binding, s| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::Sampler(s),
        };
        let bind_group = dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("realistic-bg"),
            layout: &bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: ubo.as_entire_binding(),
                },
                view(1, &env.spec_view),
                view(2, &env.irr_view),
                view(3, &env.lut_view),
                samp(4, &env.sampler),
                view(5, &shadow.view),
                samp(6, &shadow.sampler),
            ],
        });
        let layout = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("realistic-layout"),
            bind_group_layouts: &[Some(frame_bgl), Some(&bgl)],
            immediate_size: 0,
        });
        let mv = [mesh_vbo_layout()];
        let pipe =
            |entries, bufs, blend| pipeline(dev, &layout, &module, entries, bufs, fmt, blend);
        Self {
            opaque_pipe: pipe(("vs_main", "fs_pbr"), &mv, false),
            trans_pipe: pipe(("vs_main", "fs_pbr"), &mv, true),
            catcher_pipe: pipe(("vs_catcher", "fs_catcher"), &[], true),
            env,
            shadow,
            ubo,
            bind_group,
            bounds: None,
            catcher_on: false,
        }
    }

    /// Bake the IBL once, refresh the scene bounds when a row moves or changes visibility, write
    /// the uniform and redraw the shadow map only when its `ShadowKey` changed. Selection, hover
    /// and colour edits keep both. Call after `SceneGpu::upload`.
    pub fn prepare(
        &mut self,
        rd: &RenderDevice,
        enc: &mut wgpu::CommandEncoder,
        gpu: &SceneGpu,
        pkt: &ScenePacket,
        opts: &RenderOptions,
    ) {
        self.env.encode_bake_once(enc);
        let rev = [pkt.doc_id, pkt.placement_key(), pkt.geom_revision];
        let bounds = match self.bounds {
            Some((r, b)) if r == rev && pkt.revision != 0 => b,
            _ => {
                let b = pkt.solid_bounds();
                self.bounds = Some((rev, b));
                b
            }
        };
        let (anc, [lx, ly, lz]) = (gpu.rebase.anchor_mm, KEY_LIGHT_DIR);
        let mut u = RealisticUniform {
            light_view_proj: [0.0; 16],
            key: [lx as f32, ly as f32, lz as f32, KEY_IRRADIANCE],
            shadow: [1.0 / SHADOW_SIZE as f32, 0.0, 0.0, CATCHER_STRENGTH],
            ground: [0.0; 4],
            env: [EXPOSURE, (SPEC_MIPS - 1) as f32, IBL_INTENSITY, ROUGHNESS],
        };
        if let Some((lo, hi)) = bounds {
            let (vp, texel_mm) = fit_light_frustum([lo, hi], anc, KEY_LIGHT_DIR);
            let reach = 0.5 * (hi[0] - lo[0]).hypot(hi[1] - lo[1])
                + (hi[2] - lo[2]) * lx.hypot(ly) / lz.max(0.1);
            u.light_view_proj = vp;
            u.shadow[1] = (2.0 * texel_mm) as f32;
            u.ground = [
                (0.5 * (lo[0] + hi[0]) - anc[0]) as f32,
                (0.5 * (lo[1] + hi[1]) - anc[1]) as f32,
                (lo[2] - anc[2]) as f32,
                (1.4 * reach).max(1.0) as f32,
            ];
        }
        self.catcher_on = bounds.is_some();
        rd.queue.write_buffer(&self.ubo, 0, bytemuck::bytes_of(&u));
        let key = ShadowKey {
            doc_id: pkt.doc_id,
            revision: pkt.placement_key(),
            geom_revision: pkt.geom_revision,
            anchor_mm: anc,
            bounds,
            light_dir: KEY_LIGHT_DIR,
            clip_planes: opts.clip_planes,
            clip_count: opts.clip_count.min(MAX_CLIP_PLANES),
        };
        if pkt.revision == 0 {
            self.shadow.invalidate();
        }
        self.shadow.update(enc, gpu, key);
    }

    /// Bind `@group(1)` for the Realistic pipelines and draw the shadow catcher; call after the
    /// grid and before `SceneGpu::draw_solids` so translucent solids blend over the shadow.
    pub fn draw_ground<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        frame_bg: &'a wgpu::BindGroup,
    ) {
        pass.set_bind_group(0, frame_bg, &[]);
        pass.set_bind_group(1, &self.bind_group, &[]);
        if self.catcher_on {
            pass.set_pipeline(&self.catcher_pipe);
            pass.draw(0..6, 0..1);
        }
    }

    /// `[opaque, translucent]` pipelines for `SceneGpu::draw_solids`.
    pub fn solid_pipes(&self, opacity: f32) -> [&wgpu::RenderPipeline; 2] {
        let opaque = if opacity < 0.999 {
            &self.trans_pipe
        } else {
            &self.opaque_pipe
        };
        [opaque, &self.trans_pipe]
    }
}

fn pipeline(
    dev: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    (vs, fs): (&str, &str),
    buffers: &[wgpu::VertexBufferLayout<'_>],
    format: wgpu::TextureFormat,
    blend: bool,
) -> wgpu::RenderPipeline {
    dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fs),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vs),
            buffers,
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fs),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: blend.then_some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(!blend),
            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

//! `RealisticPipes`: the `Realistic` style's PBR solid pipelines (index-buffer and GPU scene v2
//! pulled variants) and its alpha-blended ground shadow catcher.

use crate::pipelines::{DEPTH_FORMAT, mesh_vbo_layout};

pub(crate) struct RealisticPipes {
    pub opaque: wgpu::RenderPipeline,
    pub trans: wgpu::RenderPipeline,
    pub catcher: wgpu::RenderPipeline,
    /// `[opaque, translucent]` `vs_pull` twins, the pool bound at `@group(2)`.
    pub pulled: [wgpu::RenderPipeline; 2],
}

impl RealisticPipes {
    pub fn new(
        dev: &wgpu::Device,
        module: &wgpu::ShaderModule,
        [frame_bgl, bgl]: [&wgpu::BindGroupLayout; 2],
        fmt: wgpu::TextureFormat,
    ) -> Self {
        let pull = crate::scene2_pipes::pull_bgl(dev);
        let layout = crate::scene2_pipes::layout(dev, &[frame_bgl, bgl]);
        let pull_layout = crate::scene2_pipes::layout(dev, &[frame_bgl, bgl, &pull]);
        let mv = [mesh_vbo_layout()];
        let pipe =
            |lay, entries, bufs, blend| pipeline(dev, lay, module, entries, bufs, fmt, blend);
        let pulled = |blend| pipe(&pull_layout, ("vs_pull", "fs_pbr"), &[], blend);
        Self {
            opaque: pipe(&layout, ("vs_main", "fs_pbr"), &mv, false),
            trans: pipe(&layout, ("vs_main", "fs_pbr"), &mv, true),
            catcher: pipe(&layout, ("vs_catcher", "fs_catcher"), &[], true),
            pulled: [pulled(false), pulled(true)],
        }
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

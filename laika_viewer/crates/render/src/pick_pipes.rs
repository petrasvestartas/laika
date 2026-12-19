//! `Rg32Uint` GPU ID picking pipeline cache (`PickPipelines`) and `pick_crop` uniform
//! (`[x0, y0, w, h]`) mapping full-viewport clip space into the cropped `19x19` pick target.

use crate::pick::{NURBS_PICK_WGSL, PICK_WGSL, PickWindow};
use crate::pipelines::{
    DEPTH_FORMAT, bgl_entry, marker_vbo_layout, mesh_vbo_layout, stroke_vbo_layout, upload_or_dummy,
};

pub(crate) struct PickPipelines {
    pub crop_buf: wgpu::Buffer,
    pub crop_bg: wgpu::BindGroup,
    pub mesh: wgpu::RenderPipeline,
    /// `vs_mesh_pull` over the GPU scene v2 draw list; `sub_id` is the mesh-local triangle.
    pub mesh_pull: wgpu::RenderPipeline,
    pub stroke: wgpu::RenderPipeline,
    pub point: wgpu::RenderPipeline,
    pub nurbs_surf: wgpu::RenderPipeline,
    pub nurbs_curve: wgpu::RenderPipeline,
}

impl PickPipelines {
    pub fn new(
        dev: &wgpu::Device,
        bgl: &wgpu::BindGroupLayout,
        nurbs_bgl: &wgpu::BindGroupLayout,
    ) -> Self {
        let crop_bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pick-crop-bgl"),
            entries: &[bgl_entry(0, wgpu::BufferBindingType::Uniform)],
        });
        let u_use = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
        let crop_buf = upload_or_dummy(dev, "pick-crop", &[[0.0_f32, 0.0, 19.0, 19.0]], u_use, 16);
        let crop_bg = dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("pick-crop-bg"),
            layout: &crop_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: crop_buf.as_entire_binding(),
            }],
        });
        let sh = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("pick-wgsl"),
            source: wgpu::ShaderSource::Wgsl(PICK_WGSL.into()),
        });
        let nsh = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("nurbs-pick-wgsl"),
            source: wgpu::ShaderSource::Wgsl(NURBS_PICK_WGSL.into()),
        });
        let layout = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pick-layout"),
            bind_group_layouts: &[Some(bgl), Some(&crop_bgl)],
            immediate_size: 0,
        });
        let pull_layout = crate::scene2_pipes::layout(
            dev,
            &[bgl, &crop_bgl, &crate::scene2_pipes::pull_bgl(dev)],
        );
        let n_layout = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("nurbs-pick-layout"),
            bind_group_layouts: &[Some(bgl), Some(nurbs_bgl), Some(&crop_bgl)],
            immediate_size: 0,
        });
        let (tri, strip) = (
            wgpu::PrimitiveTopology::TriangleList,
            wgpu::PrimitiveTopology::TriangleStrip,
        );
        Self {
            crop_buf,
            crop_bg,
            mesh: pick_pipeline(dev, &layout, &sh, "vs_mesh", &[mesh_vbo_layout()], tri),
            mesh_pull: pick_pipeline(dev, &pull_layout, &sh, "vs_mesh_pull", &[], tri),
            stroke: pick_pipeline(dev, &layout, &sh, "vs_stroke", &[stroke_vbo_layout()], tri),
            point: pick_pipeline(dev, &layout, &sh, "vs_point", &[marker_vbo_layout()], strip),
            nurbs_surf: pick_pipeline(dev, &n_layout, &nsh, "vs_pick_surf", &[], tri),
            nurbs_curve: pick_pipeline(dev, &n_layout, &nsh, "vs_pick_curve", &[], tri),
        }
    }

    pub fn write_crop(&self, queue: &wgpu::Queue, win: PickWindow) {
        let c = [win.x0 as f32, win.y0 as f32, win.w as f32, win.h as f32];
        queue.write_buffer(&self.crop_buf, 0, bytemuck::bytes_of(&c));
    }
}

fn pick_pipeline(
    dev: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    vs_entry: &str,
    buffers: &[wgpu::VertexBufferLayout<'_>],
    topology: wgpu::PrimitiveTopology,
) -> wgpu::RenderPipeline {
    let tgt = wgpu::ColorTargetState {
        format: wgpu::TextureFormat::Rg32Uint,
        blend: None,
        write_mask: wgpu::ColorWrites::ALL,
    };
    dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(vs_entry),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vs_entry),
            buffers,
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_pick"),
            targets: &[Some(tgt)],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

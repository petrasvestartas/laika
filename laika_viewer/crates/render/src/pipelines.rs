//! `wgpu` vertex-buffer descriptors, bind-group builders, and Reverse-Z render pipeline
//! constructors (`GreaterEqual` depth test on `Depth32Float`, `4x MSAA` 3D Gumball pass).

use crate::shaders::GIZMO_WGSL;
use wgpu::util::DeviceExt;

pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const GIZMO_MSAA_SAMPLES: u32 = 4;

pub(crate) fn bgl_entry(binding: u32, ty: wgpu::BufferBindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

pub(crate) fn empty_buf(
    dev: &wgpu::Device,
    lbl: &str,
    u: wgpu::BufferUsages,
    sz: u64,
) -> wgpu::Buffer {
    dev.create_buffer(&wgpu::BufferDescriptor {
        label: Some(lbl),
        size: sz,
        usage: u | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

pub(crate) fn upload_or_dummy<T: bytemuck::Pod>(
    dev: &wgpu::Device,
    label: &str,
    slice: &[T],
    usage: wgpu::BufferUsages,
    min_bytes: u64,
) -> wgpu::Buffer {
    if slice.is_empty() {
        empty_buf(dev, label, usage, min_bytes)
    } else {
        dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::cast_slice(slice),
            usage,
        })
    }
}

pub(crate) fn make_bind_group(
    dev: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    frame: &wgpu::Buffer,
    instances: &wgpu::Buffer,
    translations: &wgpu::Buffer,
) -> wgpu::BindGroup {
    dev.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("laika-frame-bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: frame.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: instances.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: translations.as_entire_binding(),
            },
        ],
    })
}

const fn vbo_desc(
    array_stride: u64,
    step_mode: wgpu::VertexStepMode,
    attributes: &'static [wgpu::VertexAttribute],
) -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride,
        step_mode,
        attributes,
    }
}

pub(crate) fn mesh_vbo_layout() -> wgpu::VertexBufferLayout<'static> {
    const A: [wgpu::VertexAttribute; 4] =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Uint32, 2 => Uint32, 3 => Uint32];
    vbo_desc(24, wgpu::VertexStepMode::Vertex, &A)
}

pub(crate) fn stroke_vbo_layout() -> wgpu::VertexBufferLayout<'static> {
    const A: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32, 2 => Float32x3, 3 => Uint32,
        4 => Uint32, 5 => Uint32, 6 => Uint32, 7 => Uint32
    ];
    vbo_desc(48, wgpu::VertexStepMode::Instance, &A)
}

pub(crate) fn marker_vbo_layout() -> wgpu::VertexBufferLayout<'static> {
    const A: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32, 2 => Uint32, 3 => Uint32, 4 => Uint32, 5 => Uint32
    ];
    vbo_desc(32, wgpu::VertexStepMode::Instance, &A)
}

pub(crate) fn gizmo_vbo_layout() -> wgpu::VertexBufferLayout<'static> {
    const A: [wgpu::VertexAttribute; 4] =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Uint32, 3 => Uint32];
    vbo_desc(32, wgpu::VertexStepMode::Vertex, &A)
}

fn create_rp(
    dev: &wgpu::Device,
    (lbl, pl, sh): (&str, &wgpu::PipelineLayout, &wgpu::ShaderModule),
    (vs, fs): (&str, &str),
    vbo: &[wgpu::VertexBufferLayout<'_>],
    (tgt, depth, msaa): (wgpu::ColorTargetState, Option<bool>, u32),
) -> wgpu::RenderPipeline {
    let targets = [Some(tgt)];
    let depth_stencil = depth.map(|w| wgpu::DepthStencilState {
        format: DEPTH_FORMAT,
        depth_write_enabled: Some(w),
        depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
        stencil: Default::default(),
        bias: Default::default(),
    });
    let copts = wgpu::PipelineCompilationOptions::default();
    dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(lbl),
        layout: Some(pl),
        vertex: wgpu::VertexState {
            module: sh,
            entry_point: Some(vs),
            buffers: vbo,
            compilation_options: copts.clone(),
        },
        fragment: Some(wgpu::FragmentState {
            module: sh,
            entry_point: Some(fs),
            targets: &targets,
            compilation_options: copts,
        }),
        primitive: Default::default(),
        depth_stencil,
        multisample: wgpu::MultisampleState {
            count: msaa,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_pipeline(
    dev: &wgpu::Device,
    pl: &wgpu::PipelineLayout,
    lbl: &str,
    wgsl: &str,
    vbo: &[wgpu::VertexBufferLayout<'_>],
    format: wgpu::TextureFormat,
    depth_write: bool,
    alpha_blend: bool,
) -> wgpu::RenderPipeline {
    let sh = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(lbl),
        source: wgpu::ShaderSource::Wgsl(wgsl.into()),
    });
    let tgt = wgpu::ColorTargetState {
        format,
        blend: alpha_blend.then_some(wgpu::BlendState::ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    };
    create_rp(
        dev,
        (lbl, pl, &sh),
        ("vs_main", "fs_main"),
        vbo,
        (tgt, Some(depth_write), 1),
    )
}

pub(crate) fn build_gizmo_pipelines(
    dev: &wgpu::Device,
    frame_bgl: &wgpu::BindGroupLayout,
    ubo_bgl: &wgpu::BindGroupLayout,
    tex_bgl: &wgpu::BindGroupLayout,
    canvas_fmt: wgpu::TextureFormat,
) -> (wgpu::RenderPipeline, wgpu::RenderPipeline) {
    let sh = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("gizmo"),
        source: wgpu::ShaderSource::Wgsl(GIZMO_WGSL.into()),
    });
    let m_pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("gizmo-mesh-pl"),
        bind_group_layouts: &[Some(frame_bgl), Some(ubo_bgl)],
        immediate_size: 0,
    });
    let c_pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("gizmo-comp-pl"),
        bind_group_layouts: &[Some(frame_bgl), Some(ubo_bgl), Some(tex_bgl)],
        immediate_size: 0,
    });
    let c_tgt = wgpu::ColorTargetState {
        format: canvas_fmt,
        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    };
    let (m_tgt, vbo) = (wgpu::TextureFormat::Rgba8Unorm.into(), [gizmo_vbo_layout()]);
    let mp = create_rp(
        dev,
        ("gizmo-mesh", &m_pl, &sh),
        ("vs_main", "fs_main"),
        &vbo,
        (m_tgt, Some(true), GIZMO_MSAA_SAMPLES),
    );
    let cp = create_rp(
        dev,
        ("gizmo-comp", &c_pl, &sh),
        ("vs_composite", "fs_composite"),
        &[],
        (c_tgt, None, 1),
    );
    (mp, cp)
}

pub(crate) fn color_att<'a>(
    view: &'a wgpu::TextureView,
    resolve_target: Option<&'a wgpu::TextureView>,
    load: wgpu::LoadOp<wgpu::Color>,
) -> Option<wgpu::RenderPassColorAttachment<'a>> {
    Some(wgpu::RenderPassColorAttachment {
        view,
        resolve_target,
        depth_slice: None,
        ops: wgpu::Operations {
            load,
            store: wgpu::StoreOp::Store,
        },
    })
}

/// Open a Reverse-Z `wgpu::RenderPass` clearing on the base pass (`Some(clear)`) or loading on overlay.
pub fn begin_cad_pass<'a>(
    enc: &'a mut wgpu::CommandEncoder,
    color_view: &'a wgpu::TextureView,
    depth_view: &'a wgpu::TextureView,
    clear: Option<wgpu::Color>,
) -> wgpu::RenderPass<'a> {
    let (c_load, d_load) = match clear {
        Some(c) => (wgpu::LoadOp::Clear(c), wgpu::LoadOp::Clear(0.0)),
        None => (wgpu::LoadOp::Load, wgpu::LoadOp::Load),
    };
    let d_ops = wgpu::Operations {
        load: d_load,
        store: wgpu::StoreOp::Store,
    };
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("laika-cad-pass"),
        color_attachments: &[color_att(color_view, None, c_load)],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth_view,
            depth_ops: Some(d_ops),
            stencil_ops: None,
        }),
        ..Default::default()
    })
}

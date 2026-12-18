//! Shared `wgpu` 2D texture, capacity-reusing GPU buffer (`write_or_grow_buf`,
//! `sync_vbo_chunks`), color render-pass, and pipeline helpers.

use crate::device::{MAX_GPU_BUFFER_BYTES, RenderDevice};
use crate::nurbs_pass::MAX_VBO_CHUNK_BYTES;
use crate::pipelines::{DEPTH_FORMAT, empty_buf, upload_or_dummy};

pub(crate) fn cs_entry(binding: u32, ty: wgpu::BufferBindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

/// Bind the first `bytes` of `buffer`, clamped to its size.
pub(crate) fn bind(binding: u32, buffer: &wgpu::Buffer, bytes: u64) -> wgpu::BindGroupEntry<'_> {
    let size = std::num::NonZeroU64::new(bytes.min(buffer.size()));
    let resource = wgpu::BindingResource::Buffer(wgpu::BufferBinding {
        buffer,
        offset: 0,
        size,
    });
    wgpu::BindGroupEntry { binding, resource }
}

pub(crate) fn tex_bgl_entry(
    binding: u32,
    sample_type: wgpu::TextureSampleType,
) -> wgpu::BindGroupLayoutEntry {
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

pub(crate) fn create_tex_2d(
    device: &wgpu::Device,
    label: &str,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

/// Reuse `buf` via `queue.write_buffer` when its byte capacity suffices; otherwise grow (`true`).
pub(crate) fn write_or_grow_buf<T: bytemuck::Pod>(
    rd: &RenderDevice,
    buf: &mut wgpu::Buffer,
    label: &str,
    slice: &[T],
    usage: wgpu::BufferUsages,
    min_bytes: u64,
) -> bool {
    let bytes: &[u8] = bytemuck::cast_slice(slice);
    if bytes.is_empty() {
        return false;
    }
    let needed = (bytes.len() as u64).max(min_bytes);
    if buf.size() >= needed {
        rd.queue.write_buffer(buf, 0, bytes);
        return false;
    }
    let grown = needed
        .next_power_of_two()
        .max(min_bytes)
        .min(MAX_GPU_BUFFER_BYTES.max(needed));
    let next = empty_buf(&rd.device, label, usage, grown);
    rd.queue.write_buffer(&next, 0, bytes);
    *buf = next;
    true
}

/// Sync `<= 128 MiB` paged `VERTEX` buffer chunks in-place without reallocating fitting pages;
/// `STORAGE` lets the compute point resolve read marker chunks too.
pub(crate) fn sync_vbo_chunks<T: bytemuck::Pod>(
    rd: &RenderDevice,
    chunks: &mut Vec<(wgpu::Buffer, u32)>,
    label: &str,
    slice: &[T],
    min_bytes: u64,
) {
    let usage = wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::STORAGE;
    if slice.is_empty() {
        if chunks.is_empty() {
            chunks.push((empty_buf(&rd.device, label, usage, min_bytes), 0));
        } else {
            chunks.truncate(1);
            chunks[0].1 = 0;
        }
        return;
    }
    let elem = core::mem::size_of::<T>().max(1);
    let max_elems = (MAX_VBO_CHUNK_BYTES / elem).max(1);
    chunks.truncate(slice.len().div_ceil(max_elems));
    for (idx, part) in slice.chunks(max_elems).enumerate() {
        let count = part.len() as u32;
        if let Some((buf, cnt)) = chunks.get_mut(idx) {
            write_or_grow_buf(rd, buf, label, part, usage, min_bytes);
            *cnt = count;
        } else {
            chunks.push((
                upload_or_dummy(&rd.device, label, part, usage, min_bytes),
                count,
            ));
        }
    }
}

pub(crate) fn begin_color_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    label: &'a str,
    view: &'a wgpu::TextureView,
    clear_zero: bool,
) -> wgpu::RenderPass<'a> {
    let load = if clear_zero {
        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
    } else {
        wgpu::LoadOp::Load
    };
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[color_att(view, None, load)],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_entry_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    vs_entry: &str,
    fs_entry: &str,
    buffers: &[wgpu::VertexBufferLayout<'_>],
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
    use_depth: bool,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fs_entry),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vs_entry),
            buffers,
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fs_entry),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: use_depth.then_some(wgpu::DepthStencilState {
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
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("laika-cad-pass"),
        color_attachments: &[color_att(color_view, None, c_load)],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth_view,
            depth_ops: Some(wgpu::Operations {
                load: d_load,
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        ..Default::default()
    })
}

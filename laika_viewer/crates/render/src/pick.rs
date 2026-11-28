//! Cropped `19x19 px` `Rg32Uint` GPU ID picking (`(entity_slot, sub_id)`) with Reverse-Z
//! depth testing and `256`-byte row-aligned staging readback.

#[cfg(not(target_arch = "wasm32"))]
use crate::device::RenderDevice;
#[cfg(not(target_arch = "wasm32"))]
use crate::pipelines::{DEPTH_FORMAT, mesh_vbo_layout, stroke_vbo_layout};
#[cfg(not(target_arch = "wasm32"))]
use crate::scene_gpu::SceneGpu;
#[cfg(not(target_arch = "wasm32"))]
use crate::snapshot::{create_depth_texture, create_tex_2d};
use laika_viewer_model::EntityId;
#[cfg(not(target_arch = "wasm32"))]
use laika_viewer_model::{Error, Result};

/// Embedded `Rg32Uint` GPU ID pick shader (`vs_mesh`, `vs_stroke`, `fs_pick`).
pub const PICK_WGSL: &str = include_str!("shaders/pick.wgsl");

/// Closest GPU object hit within the cursor pick window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PickHit {
    pub entity: EntityId,
    pub sub_id: u32,
    pub distance_px_sq: u32,
}

/// GPU ID pick inside a `19x19 px` window centered on `(cursor_x, cursor_y)`.
#[cfg(not(target_arch = "wasm32"))]
pub fn pick_id_at(
    rd: &RenderDevice,
    gpu: &SceneGpu,
    viewport_w: u32,
    viewport_h: u32,
    cursor_x: u32,
    cursor_y: u32,
) -> Result<Option<PickHit>> {
    let (w, h) = (viewport_w.clamp(1, 4_096), viewport_h.clamp(1, 4_096));
    let shader = rd
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("pick-wgsl"),
            source: wgpu::ShaderSource::Wgsl(PICK_WGSL.into()),
        });
    let layout = rd
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pick-layout"),
            bind_group_layouts: &[Some(gpu.bind_group_layout())],
            immediate_size: 0,
        });
    let mesh_pick = pick_pipeline(&rd.device, &layout, &shader, "vs_mesh", mesh_vbo_layout());
    let stroke_pick = pick_pipeline(
        &rd.device,
        &layout,
        &shader,
        "vs_stroke",
        stroke_vbo_layout(),
    );

    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
    let id_tex = create_tex_2d(
        &rd.device,
        "pick-rg32uint",
        w,
        h,
        wgpu::TextureFormat::Rg32Uint,
        usage,
    );
    let depth_tex = create_depth_texture(&rd.device, w, h);
    let (id_view, depth_view) = (
        id_tex.create_view(&Default::default()),
        depth_tex.create_view(&Default::default()),
    );

    let radius = 9_u32;
    let (x0, y0) = (
        cursor_x.saturating_sub(radius).min(w - 1),
        cursor_y.saturating_sub(radius).min(h - 1),
    );
    let win_w = (cursor_x + radius + 1).min(w).saturating_sub(x0).max(1);
    let win_h = (cursor_y + radius + 1).min(h).saturating_sub(y0).max(1);
    let padded_bpr = (win_w * 8).div_ceil(256) * 256;
    let readback = rd.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("pick-readback"),
        size: u64::from(padded_bpr) * u64::from(win_h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let (bg, [vbo, ibo, sbo], [idx_cnt, str_cnt]) = gpu.buffers_for_pick();
    let mut enc = rd.device.create_command_encoder(&Default::default());
    {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("pick-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &id_view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_scissor_rect(x0, y0, win_w, win_h);
        pass.set_bind_group(0, bg, &[]);
        if idx_cnt > 0 {
            pass.set_pipeline(&mesh_pick);
            pass.set_vertex_buffer(0, vbo.slice(..));
            pass.set_index_buffer(ibo.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..idx_cnt, 0, 0..1);
        }
        if str_cnt > 0 {
            pass.set_pipeline(&stroke_pick);
            pass.set_vertex_buffer(0, sbo.slice(..));
            pass.draw(0..6, 0..str_cnt);
        }
    }
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &id_tex,
            mip_level: 0,
            origin: wgpu::Origin3d { x: x0, y: y0, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_bpr),
                rows_per_image: Some(win_h),
            },
        },
        wgpu::Extent3d {
            width: win_w,
            height: win_h,
            depth_or_array_layers: 1,
        },
    );
    rd.queue.submit(Some(enc.finish()));

    let raw = map_buffer_sync(&rd.device, &readback)?;
    let mut best: Option<PickHit> = None;
    for ry in 0..win_h {
        for rx in 0..win_w {
            let off = (ry * padded_bpr + rx * 8) as usize;
            let Some(cell) = raw.get(off..off + 8) else {
                continue;
            };
            let slot = u32::from_le_bytes([cell[0], cell[1], cell[2], cell[3]]);
            let sub_id = u32::from_le_bytes([cell[4], cell[5], cell[6], cell[7]]);
            let Some(entity) = EntityId::from_pick_slot(slot) else {
                continue;
            };
            let dist_sq = (x0 + rx).abs_diff(cursor_x).pow(2) + (y0 + ry).abs_diff(cursor_y).pow(2);
            if best.is_none_or(|b| dist_sq < b.distance_px_sq) {
                best = Some(PickHit {
                    entity,
                    sub_id,
                    distance_px_sq: dist_sq,
                });
            }
        }
    }
    Ok(best)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn map_buffer_sync(dev: &wgpu::Device, buf: &wgpu::Buffer) -> Result<Vec<u8>> {
    let slice = buf.slice(..);
    let flag = std::sync::Arc::new(std::sync::atomic::AtomicU8::new(0));
    let flag_cb = std::sync::Arc::clone(&flag);
    slice.map_async(wgpu::MapMode::Read, move |res| {
        flag_cb.store(
            if res.is_ok() { 1 } else { 2 },
            std::sync::atomic::Ordering::Release,
        );
    });
    let _ = dev.poll(wgpu::PollType::wait_indefinitely());
    if flag.load(std::sync::atomic::Ordering::Acquire) != 1 {
        return Err(Error::gpu("failed to map GPU readback buffer"));
    }
    let data = slice.get_mapped_range().to_vec();
    buf.unmap();
    Ok(data)
}

#[cfg(not(target_arch = "wasm32"))]
fn pick_pipeline(
    dev: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    vs_entry: &str,
    vbo: wgpu::VertexBufferLayout<'_>,
) -> wgpu::RenderPipeline {
    dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(vs_entry),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vs_entry),
            buffers: &[vbo],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_pick"),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rg32Uint,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pick_wgsl_parses_cleanly_under_naga() {
        let module = naga::front::wgsl::parse_str(PICK_WGSL).unwrap();
        assert_eq!(module.entry_points.len(), 3);
    }
}

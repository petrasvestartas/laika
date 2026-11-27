//! Cropped `Rg32Uint` GPU ID picking (`(entity_slot, sub_id)`) and offscreen RGBA8 PNG
//! snapshot rendering (`AGENTS.md`: verify visual changes with offscreen snapshots).

#[cfg(not(target_arch = "wasm32"))]
use crate::device::{DisplayStyle, RenderDevice};
#[cfg(not(target_arch = "wasm32"))]
use crate::scene_gpu::{
    DEPTH_FORMAT, GizmoDrawState, SceneGpu, ScenePacket, mesh_vbo_layout, stroke_vbo_layout,
};
#[cfg(not(target_arch = "wasm32"))]
use crate::shaders::PICK_WGSL;
#[cfg(not(target_arch = "wasm32"))]
use laika_viewer_geometry::{CPlane, OrbitCamera};
#[cfg(not(target_arch = "wasm32"))]
use laika_viewer_model::Rgba8;
use laika_viewer_model::{EntityId, Error, Result};

/// Closest GPU object hit within the cursor pick window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PickHit {
    pub entity: EntityId,
    pub sub_id: u32,
    pub distance_px_sq: u32,
}

/// Render a `ScenePacket` offscreen to tightly packed `RGBA8` pixels (`width * height * 4`).
#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
pub fn render_scene_rgba8(
    rd: &RenderDevice,
    packet: &ScenePacket,
    camera: &OrbitCamera,
    cplane: &CPlane,
    width: u32,
    height: u32,
    bg: Rgba8,
    style: DisplayStyle,
    opacity: f32,
    section_world: Option<[f64; 4]>,
    gizmo: Option<&GizmoDrawState>,
    show_grid: bool,
) -> Result<Vec<u8>> {
    let w = width.clamp(1, 4_096);
    let h = height.clamp(1, 4_096);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut gpu = SceneGpu::new(rd, format);
    gpu.upload(rd, packet, camera.target_mm());
    gpu.prepare_frame(
        rd,
        camera,
        cplane,
        w,
        h,
        style,
        opacity,
        section_world,
        gizmo,
    );

    let color_tex = rd.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("offscreen-rgba8"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let depth_tex = create_depth_texture(&rd.device, w, h);
    let color_view = color_tex.create_view(&Default::default());
    let depth_view = depth_tex.create_view(&Default::default());

    let padded_bpr = (w * 4).div_ceil(256) * 256;
    let readback = rd.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("rgba8-readback"),
        size: u64::from(padded_bpr) * u64::from(h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let bg_f = bg.to_f32_array();
    let mut enc = rd.device.create_command_encoder(&Default::default());
    {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("offscreen-cad-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &color_view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: f64::from(bg_f[0]),
                        g: f64::from(bg_f[1]),
                        b: f64::from(bg_f[2]),
                        a: 1.0,
                    }),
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
        gpu.draw_into_pass(&mut pass, style, show_grid);
    }
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &color_tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_bpr),
                rows_per_image: Some(h),
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    rd.queue.submit(Some(enc.finish()));

    let raw = map_buffer_sync(&rd.device, &readback)?;
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for row in 0..h as usize {
        let start = row * padded_bpr as usize;
        let end = start + (w * 4) as usize;
        if let Some(slice) = raw.get(start..end) {
            pixels.extend_from_slice(slice);
        }
    }
    Ok(pixels)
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
    let w = viewport_w.clamp(1, 4_096);
    let h = viewport_h.clamp(1, 4_096);
    let shader = rd
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("pick-wgsl"),
            source: wgpu::ShaderSource::Wgsl(PICK_WGSL.into()),
        });
    let pipe_layout = rd
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pick-layout"),
            bind_group_layouts: &[Some(gpu.bind_group_layout())],
            immediate_size: 0,
        });
    let mesh_pick = pick_pipeline(
        &rd.device,
        &pipe_layout,
        &shader,
        "vs_mesh",
        mesh_vbo_layout(),
    );
    let stroke_pick = pick_pipeline(
        &rd.device,
        &pipe_layout,
        &shader,
        "vs_stroke",
        stroke_vbo_layout(),
    );

    let id_tex = rd.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("pick-rg32uint"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rg32Uint,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let depth_tex = create_depth_texture(&rd.device, w, h);
    let id_view = id_tex.create_view(&Default::default());
    let depth_view = depth_tex.create_view(&Default::default());

    let radius = 9_u32;
    let x0 = cursor_x.saturating_sub(radius).min(w - 1);
    let y0 = cursor_y.saturating_sub(radius).min(h - 1);
    let win_w = (cursor_x + radius + 1).min(w).saturating_sub(x0).max(1);
    let win_h = (cursor_y + radius + 1).min(h).saturating_sub(y0).max(1);
    let padded_bpr = (win_w * 8).div_ceil(256) * 256;
    let readback = rd.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("pick-readback"),
        size: u64::from(padded_bpr) * u64::from(win_h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let (bg, vbo, ibo, idx_cnt, sbo, str_cnt) = gpu.buffers_for_pick();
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
            let dx = (x0 + rx).abs_diff(cursor_x);
            let dy = (y0 + ry).abs_diff(cursor_y);
            let dist_sq = dx * dx + dy * dy;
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

/// Encode `RGBA8` pixels into PNG bytes in memory.
pub fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>> {
    let expected = (width as usize)
        .saturating_mul(height as usize)
        .saturating_mul(4);
    if rgba.len() != expected {
        return Err(Error::invalid(
            "RGBA8 buffer length does not match width*height*4",
        ));
    }
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|e| Error::io(format!("PNG header error: {e}")))?;
        writer
            .write_image_data(rgba)
            .map_err(|e| Error::io(format!("PNG write error: {e}")))?;
    }
    Ok(out)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn create_depth_texture(dev: &wgpu::Device, w: u32, h: u32) -> wgpu::Texture {
    dev.create_texture(&wgpu::TextureDescriptor {
        label: Some("depth32f"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    })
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

#[cfg(not(target_arch = "wasm32"))]
fn map_buffer_sync(dev: &wgpu::Device, buf: &wgpu::Buffer) -> Result<Vec<u8>> {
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

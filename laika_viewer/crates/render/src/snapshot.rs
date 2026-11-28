//! Offscreen `RGBA8` CAD viewport snapshot renderer (`render_scene_rgba8`), `256`-byte
//! row-aligned GPU staging buffer readback, and pure-Rust `PNG` encoder (`encode_rgba_png`).

#[cfg(not(target_arch = "wasm32"))]
use crate::device::{DisplayStyle, RenderDevice};
#[cfg(not(target_arch = "wasm32"))]
use crate::pipelines::DEPTH_FORMAT;
#[cfg(not(target_arch = "wasm32"))]
use crate::scene_gpu::{GizmoDrawState, SceneGpu, ScenePacket};
#[cfg(not(target_arch = "wasm32"))]
use laika_viewer_geometry::{CPlane, OrbitCamera};
#[cfg(not(target_arch = "wasm32"))]
use laika_viewer_model::Rgba8;
use laika_viewer_model::{Error, Result};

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
    let (w, h) = (width.clamp(1, 4_096), height.clamp(1, 4_096));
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

    let color_tex = create_tex_2d(
        &rd.device,
        "offscreen-rgba8",
        w,
        h,
        format,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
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
        if let Some(slice) = raw.get(start..start + (w * 4) as usize) {
            pixels.extend_from_slice(slice);
        }
    }
    Ok(pixels)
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
    create_tex_2d(
        dev,
        "depth32f",
        w,
        h,
        DEPTH_FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    )
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn create_tex_2d(
    dev: &wgpu::Device,
    label: &str,
    w: u32,
    h: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    dev.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: w,
            height: h,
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

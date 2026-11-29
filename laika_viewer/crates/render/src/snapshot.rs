//! Offscreen `RGBA8` CAD viewport snapshot renderer (`render_scene_rgba8`), `256`-byte
//! row-aligned GPU staging buffer readback, and pure-Rust `PNG` encoder (`encode_rgba_png`).

#[cfg(not(target_arch = "wasm32"))]
use crate::device::{DisplayStyle, RenderDevice};
#[cfg(not(target_arch = "wasm32"))]
use crate::outline::{OutlinePass, PostFx};
#[cfg(not(target_arch = "wasm32"))]
use crate::packet::{GizmoDrawState, ScenePacket};
#[cfg(not(target_arch = "wasm32"))]
use crate::pick::map_buffer_sync;
#[cfg(not(target_arch = "wasm32"))]
use crate::pipelines::{DEPTH_FORMAT, begin_cad_pass};
#[cfg(not(target_arch = "wasm32"))]
use crate::scene_gpu::SceneGpu;
#[cfg(not(target_arch = "wasm32"))]
use crate::ssao::SsaoPass;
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
    pkt: &ScenePacket,
    cam: &OrbitCamera,
    cp: &CPlane,
    w: u32,
    h: u32,
    bg: Rgba8,
    style: DisplayStyle,
    opacity: f32,
    sec: Option<[f64; 4]>,
    gizmo: Option<&GizmoDrawState>,
    grid: bool,
) -> Result<Vec<u8>> {
    let (bg, fx) = (
        style.clear_rgba(bg.to_f32_array()),
        PostFx::for_style(style),
    );
    render_scene_rgba8_fx(
        rd, pkt, cam, cp, w, h, bg, style, opacity, sec, gizmo, grid, fx,
    )
}

/// Render a `ScenePacket` offscreen over clear colour `bg` with explicit `PostFx` passes.
#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
pub fn render_scene_rgba8_fx(
    rd: &RenderDevice,
    pkt: &ScenePacket,
    cam: &OrbitCamera,
    cp: &CPlane,
    width: u32,
    height: u32,
    bg: [f32; 4],
    style: DisplayStyle,
    opacity: f32,
    sec: Option<[f64; 4]>,
    gizmo: Option<&GizmoDrawState>,
    show_grid: bool,
    fx: PostFx,
) -> Result<Vec<u8>> {
    let (w, h) = (width.clamp(1, 4_096), height.clamp(1, 4_096));
    let fmt = wgpu::TextureFormat::Rgba8Unorm;
    let mut gpu = SceneGpu::new(rd, fmt);
    gpu.upload(rd, pkt, cam.target_mm());
    gpu.prepare_frame(rd, cam, cp, w, h, style, opacity, sec, gizmo);

    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
    let color_tex = create_tex_2d(&rd.device, "offscreen-rgba8", w, h, fmt, usage);
    let depth_tex = create_depth_texture(&rd.device, w, h);
    let (color_v, depth_v) = (
        color_tex.create_view(&Default::default()),
        depth_tex.create_view(&Default::default()),
    );

    let padded_bpr = (w * 4).div_ceil(256) * 256;
    let readback = rd.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("rgba8-readback"),
        size: u64::from(padded_bpr) * u64::from(h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let clear = wgpu::Color {
        r: f64::from(bg[0]),
        g: f64::from(bg[1]),
        b: f64::from(bg[2]),
        a: 1.0,
    };
    let mut enc = rd.device.create_command_encoder(&Default::default());
    {
        let mut pass = begin_cad_pass(&mut enc, &color_v, &depth_v, Some(clear));
        gpu.draw_base_pass(&mut pass, style, opacity, show_grid);
    }
    if fx.ao {
        let mut ao = SsaoPass::new(rd, fmt);
        ao.ground_shadow = fx.ground;
        let anc = gpu.rebase.anchor_mm;
        let size = [w, h];
        ao.encode(rd, &mut enc, &depth_v, &color_v, cam, cp, anc, size, style);
    }
    if fx.outline_px > 0.0 {
        let mut outline = OutlinePass::new(rd, fmt);
        outline.encode(rd, &mut enc, &depth_v, &color_v, [w, h], fx.outline_px);
    }
    {
        let mut pass = begin_cad_pass(&mut enc, &color_v, &depth_v, None);
        gpu.draw_overlay_pass(&mut pass, style);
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
        return Err(Error::invalid("RGBA8 buffer length mismatch"));
    }
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|e| Error::io(format!("PNG header: {e}")))?;
        writer
            .write_image_data(rgba)
            .map_err(|e| Error::io(format!("PNG write: {e}")))?;
    }
    Ok(out)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn create_depth_texture(dev: &wgpu::Device, w: u32, h: u32) -> wgpu::Texture {
    let u = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    create_tex_2d(dev, "depth32f", w, h, DEPTH_FORMAT, u)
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

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::pick::pick_id_at;
    use laika_viewer_geometry::laika_rs::{BRep, Geometry};
    use laika_viewer_mesh::{ExtractLimits, InstanceRow, extract_geometry};
    use laika_viewer_model::{EntityId, ThemeTokens};
    use std::path::{Path, PathBuf};
    use std::rc::Rc;

    #[test]
    fn offscreen_render_arctic_shadows_and_cropped_rg32uint_pick_verify_png() {
        let Ok(rd) = RenderDevice::open_headless() else {
            return;
        };
        let brep = Geometry::BRep(Rc::new(BRep::create_box(220.0, 220.0, 220.0)));
        let lim = ExtractLimits::default();
        let b = extract_geometry(&brep, 0, [0.84, 0.72, 0.56, 1.0], [0.12; 4], lim).unwrap();
        let row = InstanceRow {
            entity_slot: EntityId(7).to_pick_slot(),
            ..InstanceRow::default()
        };
        let pkt = ScenePacket {
            revision: 1,
            vertices: b.vertices,
            indices: b.indices,
            strokes: b.strokes,
            markers: b.markers,
            instances: vec![row],
            world_translations_mm: vec![[0.0, 0.0, 110.0]],
        };
        let (mut cam, cp) = (OrbitCamera::default(), CPlane::world_xy());
        cam.target_m = [0.0, 0.0, 0.11];
        cam.distance_m = 0.75;
        let bg = ThemeTokens::wood_light().viewport_bg;
        let st = DisplayStyle::Arctic;
        let rgba = render_scene_rgba8(
            &rd, &pkt, &cam, &cp, 640, 360, bg, st, 1.0, None, None, false,
        )
        .unwrap();
        // Floor pixel just below the box's front corner must be darkened by the contact shadow.
        assert!(rgba[(284 * 640 + 320) * 4] + 10 < rgba[(12 * 640 + 12) * 4]);
        // Arctic's silhouette outline inks the box's left side on the middle row (`x ~ 235`).
        let left = &rgba[(180 * 640 + 215) * 4..(180 * 640 + 255) * 4];
        assert!(left.as_chunks::<4>().0.iter().any(|p| p[0] < 60));
        let out = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"));
        std::fs::create_dir_all(&out).unwrap();
        let png = encode_rgba_png(640, 360, &rgba).unwrap();
        std::fs::write(out.join("tutorial-05-pick.png"), png).unwrap();

        let mut gpu = SceneGpu::new(&rd, wgpu::TextureFormat::Rgba8Unorm);
        gpu.upload(&rd, &pkt, cam.target_mm());
        gpu.prepare_frame(&rd, &cam, &cp, 640, 360, st, 1.0, None, None);
        let hit = pick_id_at(&rd, &gpu, 640, 360, 320, 180).unwrap();
        assert_eq!(hit.map(|h| h.entity), Some(EntityId(7)));
        assert_eq!(pick_id_at(&rd, &gpu, 640, 360, 8, 8).unwrap(), None);
    }
}

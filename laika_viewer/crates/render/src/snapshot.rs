//! Offscreen `RGBA8` CAD viewport snapshot renderer (`render_scene_with_options`,
//! `render_scene_rgba8`), `256`-byte row-aligned GPU staging readback, and `PNG` encoder.

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use crate::packet::create_tex_2d;
#[cfg(not(target_arch = "wasm32"))]
use crate::{
    clip::SectionPass,
    device::{DisplayStyle, RenderDevice, RenderOptions},
    packet::{GizmoDrawState, ScenePacket},
    pick::map_buffer_sync,
    pipelines::{DEPTH_FORMAT, begin_cad_pass},
    scene_gpu::SceneGpu,
    ssao::SsaoPass,
};
#[cfg(not(target_arch = "wasm32"))]
use laika_viewer_geometry::{CPlane, OrbitCamera};
#[cfg(not(target_arch = "wasm32"))]
use laika_viewer_model::Rgba8;
use laika_viewer_model::{Error, Result};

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
    let ao = style == DisplayStyle::Arctic;
    render_scene_rgba8_ao(
        rd, pkt, cam, cp, w, h, bg, style, opacity, sec, gizmo, grid, ao,
    )
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
pub fn render_scene_rgba8_ao(
    rd: &RenderDevice,
    pkt: &ScenePacket,
    cam: &OrbitCamera,
    cp: &CPlane,
    width: u32,
    height: u32,
    bg: Rgba8,
    style: DisplayStyle,
    opacity: f32,
    sec: Option<[f64; 4]>,
    gizmo: Option<&GizmoDrawState>,
    show_grid: bool,
    enable_ao: bool,
) -> Result<Vec<u8>> {
    let opts = RenderOptions::from_legacy(style, opacity, sec, show_grid, enable_ao);
    render_scene_with_options(rd, pkt, cam, cp, width, height, bg, &opts, gizmo)
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
pub fn render_scene_with_options(
    rd: &RenderDevice,
    pkt: &ScenePacket,
    cam: &OrbitCamera,
    cp: &CPlane,
    width: u32,
    height: u32,
    bg: Rgba8,
    opts: &RenderOptions,
    gizmo: Option<&GizmoDrawState>,
) -> Result<Vec<u8>> {
    let (w, h, fmt) = (
        width.clamp(1, 4_096),
        height.clamp(1, 4_096),
        wgpu::TextureFormat::Rgba8Unorm,
    );
    let mut gpu = SceneGpu::new(rd, fmt);
    gpu.upload(rd, pkt, cam.target_mm());
    gpu.prepare_frame_opts(rd, cam, cp, [w, h], opts, gizmo);
    let mut section = SectionPass::new(rd, fmt, gpu.bind_group_layout());

    let c_use = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
    let color_tex = create_tex_2d(&rd.device, "offscreen-rgba8", w, h, fmt, c_use);
    let depth_tex = create_depth_texture(&rd.device, w, h);
    let color_v = color_tex.create_view(&Default::default());
    let depth_v = depth_tex.create_view(&Default::default());
    let padded_bpr = (w * 4).div_ceil(256) * 256;
    let readback = rd.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("rgba8-readback"),
        size: u64::from(padded_bpr) * u64::from(h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let bg_f = if opts.style == DisplayStyle::Arctic {
        [0.949, 0.949, 0.941, 1.0]
    } else {
        bg.to_f32_array()
    };
    let clear = wgpu::Color {
        r: f64::from(bg_f[0]),
        g: f64::from(bg_f[1]),
        b: f64::from(bg_f[2]),
        a: 1.0,
    };
    let mut ssao = opts.uses_post_pass().then(|| SsaoPass::new(rd, fmt));
    let mut enc = rd.device.create_command_encoder(&Default::default());
    {
        let mut pass = begin_cad_pass(&mut enc, &color_v, &depth_v, Some(clear));
        gpu.draw_base_pass(&mut pass, opts.style, opts.opacity, opts.show_grid);
    }
    section.encode_caps(rd, &mut enc, &gpu, &color_v, &depth_v, cam, [w, h], opts);
    if let Some(ao) = &mut ssao {
        ao.ao_enabled = opts.uses_ao();
        ao.ground = opts.ground_shadow;
        ao.floor_z_mm = gpu.solid_min_z_mm;
        ao.outline_px = if opts.outlines { opts.outline_px } else { 0.0 };
        ao.encode(
            rd,
            &mut enc,
            &depth_v,
            &color_v,
            cam,
            cp,
            gpu.rebase.anchor_mm,
            [w, h],
            opts.style,
        );
    }
    section.encode_points_edl(
        rd,
        &mut enc,
        &gpu,
        &color_v,
        &depth_v,
        cam,
        [w, h],
        opts.edl_strength,
    );
    {
        let mut pass = begin_cad_pass(&mut enc, &color_v, &depth_v, None);
        gpu.draw_overlay_pass(&mut pass, opts.style);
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

pub fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>> {
    if rgba.len()
        != (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4)
    {
        return Err(Error::invalid("RGBA8 buffer length mismatch"));
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| Error::io(format!("PNG header: {e}")))?;
    writer
        .write_image_data(rgba)
        .map_err(|e| Error::io(format!("PNG write: {e}")))?;
    drop(writer);
    Ok(out)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn create_depth_texture(dev: &wgpu::Device, w: u32, h: u32) -> wgpu::Texture {
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    create_tex_2d(dev, "depth32f", w, h, DEPTH_FORMAT, usage)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::pick::pick_id_at;
    use laika_viewer_geometry::laika_rs::{BRep, Geometry};
    use laika_viewer_mesh::{ExtractLimits, InstanceRow, extract_geometry};
    use laika_viewer_model::{EntityId, ThemeTokens};
    use std::{path::Path, path::PathBuf, rc::Rc};

    #[test]
    fn offscreen_render_arctic_shadows_and_cropped_rg32uint_pick_verify_png() {
        let Ok(rd) = RenderDevice::open_headless() else {
            return;
        };
        let brep = Geometry::BRep(Rc::new(BRep::create_box(220.0, 220.0, 220.0)));
        let b = extract_geometry(
            &brep,
            0,
            [0.84, 0.72, 0.56, 1.0],
            [0.12; 4],
            ExtractLimits::default(),
        )
        .unwrap();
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
            ..ScenePacket::default()
        };
        let (mut cam, cp) = (OrbitCamera::default(), CPlane::world_xy());
        cam.target_m = [0.0, 0.0, 0.11];
        cam.distance_m = 0.75;
        let (bg, st) = (ThemeTokens::wood_light().viewport_bg, DisplayStyle::Arctic);
        let rgba = render_scene_rgba8(
            &rd, &pkt, &cam, &cp, 640, 360, bg, st, 1.0, None, None, false,
        )
        .unwrap();
        assert!(rgba[(295 * 640 + 320) * 4] + 10 < rgba[(12 * 640 + 12) * 4]);
        let out = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"));
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(
            out.join("tutorial-05-pick.png"),
            encode_rgba_png(640, 360, &rgba).unwrap(),
        )
        .unwrap();

        let mut gpu = SceneGpu::new(&rd, wgpu::TextureFormat::Rgba8Unorm);
        gpu.upload(&rd, &pkt, cam.target_mm());
        gpu.prepare_frame(&rd, &cam, &cp, 640, 360, st, 1.0, None, None);
        assert_eq!(
            pick_id_at(&rd, &gpu, 640, 360, 320, 180)
                .unwrap()
                .map(|h| h.entity),
            Some(EntityId(7))
        );
        assert_eq!(pick_id_at(&rd, &gpu, 640, 360, 8, 8).unwrap(), None);
    }
}

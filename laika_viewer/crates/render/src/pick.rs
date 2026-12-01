//! Cropped `19x19 px` `Rg32Uint` GPU ID picking (`(entity_slot, sub_id)`) with Reverse-Z
//! depth testing, sub-object edge/face filtering, and `256`-byte row-aligned readback.

#[cfg(not(target_arch = "wasm32"))]
use crate::device::RenderDevice;
use crate::pipelines::{
    DEPTH_FORMAT, begin_cad_pass, marker_vbo_layout, mesh_vbo_layout, stroke_vbo_layout,
};
use crate::scene_gpu::SceneGpu;
#[cfg(not(target_arch = "wasm32"))]
use crate::snapshot::{create_depth_texture, create_tex_2d};
use laika_viewer_model::EntityId;
#[cfg(not(target_arch = "wasm32"))]
use laika_viewer_model::{Error, Result};

/// Embedded `Rg32Uint` GPU ID pick shader (`vs_mesh`, `vs_stroke`, `vs_point`, `fs_pick`).
pub const PICK_WGSL: &str = include_str!("shaders/pick.wgsl");
/// Half-width of the `19x19 px` scissored GPU pick window (`±9 px`).
pub const PICK_RADIUS: u32 = 9;
/// `256`-byte `wgpu` row pitch for a `19 px * 8 B = 152 B` `Rg32Uint` window.
pub const PICK_ROW_BYTES: u32 = 256;
/// High bit tagging `vs_stroke` pixels in `Rg32Uint.y` so edges and faces share one pass.
pub const EDGE_SUB_TAG: u32 = 0x8000_0000;

/// Sub-object filter applied during `Rg32Uint` pass encoding and window decoding.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PickFilter {
    #[default]
    Any,
    Edges,
    Faces,
}

/// Scissored `19x19 px` pixel rectangle clamped inside `[viewport_w, viewport_h]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PickWindow {
    pub x0: u32,
    pub y0: u32,
    pub w: u32,
    pub h: u32,
    pub cursor_x: u32,
    pub cursor_y: u32,
}

impl PickWindow {
    pub fn around(cursor: [u32; 2], viewport: [u32; 2]) -> Self {
        let (vw, vh) = (viewport[0].clamp(1, 8_192), viewport[1].clamp(1, 8_192));
        let (cursor_x, cursor_y) = (cursor[0].min(vw - 1), cursor[1].min(vh - 1));
        let (x0, y0) = (cursor_x.saturating_sub(9), cursor_y.saturating_sub(9));
        let w = (cursor_x + PICK_RADIUS + 1).min(vw).saturating_sub(x0).max(1);
        let h = (cursor_y + PICK_RADIUS + 1).min(vh).saturating_sub(y0).max(1);
        Self { x0, y0, w, h, cursor_x, cursor_y }
    }
}

/// Closest GPU object/sub-object hit within the cursor pick window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PickHit {
    pub entity: EntityId,
    pub sub_id: u32,
    pub distance_px_sq: u32,
    pub is_edge: bool,
}

pub(crate) struct PickPipelines {
    pub mesh: wgpu::RenderPipeline,
    pub stroke: wgpu::RenderPipeline,
    pub point: wgpu::RenderPipeline,
}

impl PickPipelines {
    pub fn new(dev: &wgpu::Device, bgl: &wgpu::BindGroupLayout) -> Self {
        let shader = dev.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("pick-wgsl"),
            source: wgpu::ShaderSource::Wgsl(PICK_WGSL.into()),
        });
        let layout = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pick-layout"),
            bind_group_layouts: &[Some(bgl)],
            immediate_size: 0,
        });
        Self {
            mesh: pick_pipeline(dev, &layout, &shader, "vs_mesh", mesh_vbo_layout()),
            stroke: pick_pipeline(dev, &layout, &shader, "vs_stroke", stroke_vbo_layout()),
            point: pick_pipeline(dev, &layout, &shader, "vs_point", marker_vbo_layout()),
        }
    }
}

pub(crate) fn encode_pick_pass(
    enc: &mut wgpu::CommandEncoder,
    pipes: &PickPipelines,
    gpu: &SceneGpu,
    targets: (&wgpu::Texture, &wgpu::TextureView, &wgpu::TextureView),
    readback: &wgpu::Buffer,
    win: PickWindow,
    filter: PickFilter,
) {
    let (id_tex, id_view, depth_view) = targets;
    let (bg, [vbo, ibo, sbo, mbo], [idx_cnt, str_cnt, mrk_cnt]) = gpu.buffers_for_pick();
    {
        let mut pass = begin_cad_pass(enc, id_view, depth_view, Some(wgpu::Color::TRANSPARENT));
        pass.set_scissor_rect(win.x0, win.y0, win.w, win.h);
        pass.set_bind_group(0, bg, &[]);
        if idx_cnt > 0 {
            pass.set_pipeline(&pipes.mesh);
            pass.set_vertex_buffer(0, vbo.slice(..));
            pass.set_index_buffer(ibo.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..idx_cnt, 0, 0..1);
        }
        if filter != PickFilter::Faces && str_cnt > 0 {
            pass.set_pipeline(&pipes.stroke);
            pass.set_vertex_buffer(0, sbo.slice(..));
            pass.draw(0..6, 0..str_cnt);
        }
        if filter == PickFilter::Any && mrk_cnt > 0 {
            pass.set_pipeline(&pipes.point);
            pass.set_vertex_buffer(0, mbo.slice(..));
            pass.draw(0..6, 0..mrk_cnt);
        }
    }
    let (x, y, z) = (win.x0, win.y0, 0);
    let src = wgpu::TexelCopyTextureInfo {
        texture: id_tex,
        mip_level: 0,
        origin: wgpu::Origin3d { x, y, z },
        aspect: wgpu::TextureAspect::All,
    };
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(PICK_ROW_BYTES),
        rows_per_image: Some(win.h),
    };
    let dst = wgpu::TexelCopyBufferInfo { buffer: readback, layout };
    let ext = wgpu::Extent3d { width: win.w, height: win.h, depth_or_array_layers: 1 };
    enc.copy_texture_to_buffer(src, dst, ext);
}

/// Decode a `256`-byte row-aligned `Rg32Uint` readback window into the nearest `PickHit`.
pub fn decode_pick_window(raw: &[u8], win: PickWindow, filter: PickFilter) -> Option<PickHit> {
    let max_d2 = PICK_RADIUS * PICK_RADIUS;
    let mut best: Option<PickHit> = None;
    for ry in 0..win.h {
        for rx in 0..win.w {
            let off = (ry * PICK_ROW_BYTES + rx * 8) as usize;
            let Some(c) = raw.get(off..off + 8) else { continue };
            let slot = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
            let raw_sub = u32::from_le_bytes([c[4], c[5], c[6], c[7]]);
            let Some(entity) = EntityId::from_pick_slot(slot) else { continue };
            let is_edge = (raw_sub & EDGE_SUB_TAG) != 0;
            if (filter == PickFilter::Edges && !is_edge) || (filter == PickFilter::Faces && is_edge)
            {
                continue;
            }
            let d2 = (win.x0 + rx).abs_diff(win.cursor_x).pow(2)
                + (win.y0 + ry).abs_diff(win.cursor_y).pow(2);
            if d2 <= max_d2 && best.is_none_or(|b| (d2, !is_edge) < (b.distance_px_sq, !b.is_edge))
            {
                let sub_id = raw_sub & !EDGE_SUB_TAG;
                best = Some(PickHit { entity, sub_id, distance_px_sq: d2, is_edge });
            }
        }
    }
    best
}

/// Synchronous GPU ID pick inside a `19x19 px` window centered on `(cx, cy)` (`native`).
#[cfg(not(target_arch = "wasm32"))]
pub fn pick_id_at(
    rd: &RenderDevice,
    gpu: &SceneGpu,
    vw: u32,
    vh: u32,
    cx: u32,
    cy: u32,
) -> Result<Option<PickHit>> {
    let (w, h) = (vw.clamp(1, 4_096), vh.clamp(1, 4_096));
    let pipes = PickPipelines::new(&rd.device, gpu.bind_group_layout());
    let u = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
    let id_tex = create_tex_2d(&rd.device, "pick", w, h, wgpu::TextureFormat::Rg32Uint, u);
    let depth_tex = create_depth_texture(&rd.device, w, h);
    let (id_v, dv) = (
        id_tex.create_view(&Default::default()),
        depth_tex.create_view(&Default::default()),
    );
    let win = PickWindow::around([cx, cy], [w, h]);
    let rb = rd.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("pick-rb"),
        size: u64::from(PICK_ROW_BYTES) * u64::from(win.h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = rd.device.create_command_encoder(&Default::default());
    encode_pick_pass(&mut enc, &pipes, gpu, (&id_tex, &id_v, &dv), &rb, win, PickFilter::Any);
    rd.queue.submit(Some(enc.finish()));
    Ok(decode_pick_window(&map_buffer_sync(&rd.device, &rb)?, win, PickFilter::Any))
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn map_buffer_sync(dev: &wgpu::Device, buf: &wgpu::Buffer) -> Result<Vec<u8>> {
    use std::sync::{Arc, atomic::AtomicU8, atomic::Ordering};
    let (slice, flag) = (buf.slice(..), Arc::new(AtomicU8::new(0)));
    let cb = Arc::clone(&flag);
    slice.map_async(wgpu::MapMode::Read, move |r| {
        cb.store(if r.is_ok() { 1 } else { 2 }, Ordering::Release)
    });
    let _ = dev.poll(wgpu::PollType::wait_indefinitely());
    if flag.load(Ordering::Acquire) != 1 {
        return Err(Error::gpu("failed to map GPU readback buffer"));
    }
    let data = slice.get_mapped_range().to_vec();
    buf.unmap();
    Ok(data)
}

fn pick_pipeline(
    dev: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    vs_entry: &str,
    vbo: wgpu::VertexBufferLayout<'_>,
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
            module: shader,
            entry_point: Some(vs_entry),
            buffers: &[vbo],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_pick"),
            targets: &[Some(tgt)],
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

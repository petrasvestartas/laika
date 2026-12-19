//! Cropped `19x19 px` (`4.3 KB` total VRAM) `Rg32Uint` GPU ID picking (`(entity_slot, sub_id)`)
//! supporting meshes, paged strokes/points (`TriangleStrip`), and GPU-subdivided NURBS spans.

pub(crate) use crate::pick_pipes::PickPipelines;
use crate::pipelines::begin_cad_pass;
use crate::scene_gpu::SceneGpu;
use laika_viewer_model::{ArrayRows, EntityId};
#[cfg(not(target_arch = "wasm32"))]
use {
    crate::device::RenderDevice,
    crate::snapshot::{create_depth_texture, create_tex_2d},
    laika_viewer_model::{Error, Result},
};

pub const PICK_WGSL: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/pull.wgsl"),
    include_str!("shaders/pick.wgsl"),
);
pub const NURBS_PICK_WGSL: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/nurbs_pick.wgsl"),
);
pub const PICK_RADIUS: u32 = 9;
pub const MAX_PICK_DIM: u32 = 2 * PICK_RADIUS + 1;
pub const PICK_ROW_BYTES: u32 = 256;
pub const EDGE_SUB_TAG: u32 = 0x8000_0000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PickFilter {
    #[default]
    Any,
    Edges,
    Faces,
}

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
    pub fn around([cx, cy]: [u32; 2], [vw, vh]: [u32; 2]) -> Self {
        let (vw, vh) = (vw.clamp(1, 8_192), vh.clamp(1, 8_192));
        let (cursor_x, cursor_y) = (cx.min(vw - 1), cy.min(vh - 1));
        let (x0, y0) = (cursor_x.saturating_sub(9), cursor_y.saturating_sub(9));
        let span =
            |c: u32, o: u32, lim: u32| (c + PICK_RADIUS + 1).min(lim).saturating_sub(o).max(1);
        Self {
            x0,
            y0,
            w: span(cursor_x, x0, vw),
            h: span(cursor_y, y0, vh),
            cursor_x,
            cursor_y,
        }
    }
}

/// Closest GPU object/sub-object hit within the cursor pick window. A decoded copy row keeps its
/// tagged slot in `entity` until `resolve` names the array and the copy `index`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PickHit {
    pub entity: EntityId,
    pub sub_id: u32,
    pub distance_px_sq: u32,
    pub is_edge: bool,
    pub index: Option<u32>,
}

impl PickHit {
    /// Map a tagged copy row to `(array entity, copy index)`; `None` for a row `rows` lacks.
    pub fn resolve(self, rows: &ArrayRows) -> Option<Self> {
        let t = rows.target(self.entity.to_pick_slot())?;
        Some(Self {
            entity: t.entity,
            index: t.index,
            ..self
        })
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
    let (idx_cnt, str_cnt, mrk_cnt) = (gpu.index_count, gpu.stroke_count, gpu.marker_count);
    gpu.encode_chain(enc, crate::scene2_cull::MODE_PICK, None);
    {
        let mut pass = begin_cad_pass(enc, id_view, depth_view, Some(wgpu::Color::TRANSPARENT));
        pass.set_viewport(0.0, 0.0, win.w as f32, win.h as f32, 0.0, 1.0);
        pass.set_scissor_rect(0, 0, win.w, win.h);
        pass.set_bind_group(0, &gpu.bind_group, &[]);
        pass.set_bind_group(1, &pipes.crop_bg, &[]);
        gpu.draw_pulled_tris(&mut pass, &pipes.mesh_pull);
        if idx_cnt > 0 {
            pass.set_pipeline(&pipes.mesh);
            pass.set_vertex_buffer(0, gpu.vertex_buf.slice(..));
            pass.set_index_buffer(gpu.index_buf.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..idx_cnt, 0, 0..1);
        }
        if filter != PickFilter::Faces && str_cnt > 0 {
            pass.set_pipeline(&pipes.stroke);
            for (buf, cnt) in &gpu.stroke_chunks {
                if *cnt > 0 {
                    pass.set_vertex_buffer(0, buf.slice(..));
                    pass.draw(0..6, 0..*cnt);
                }
            }
        }
        if filter == PickFilter::Any && mrk_cnt > 0 {
            pass.set_pipeline(&pipes.point);
            for (buf, cnt) in &gpu.marker_chunks {
                if *cnt > 0 {
                    pass.set_vertex_buffer(0, buf.slice(..));
                    pass.draw(0..4, 0..*cnt);
                }
            }
        }
        let (ns_q, nc_s) = (gpu.nurbs.total_surf_quads(), gpu.nurbs.curve_segs());
        if ns_q > 0 || (filter != PickFilter::Faces && nc_s > 0) {
            pass.set_bind_group(1, gpu.nurbs.bg(), &[]);
            pass.set_bind_group(2, &pipes.crop_bg, &[]);
            if ns_q > 0 {
                pass.set_pipeline(&pipes.nurbs_surf);
                pass.draw(0..6, 0..ns_q);
            }
            if filter != PickFilter::Faces && nc_s > 0 {
                pass.set_pipeline(&pipes.nurbs_curve);
                pass.draw(0..6, 0..nc_s);
            }
        }
    }
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: id_tex,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(PICK_ROW_BYTES),
                rows_per_image: Some(win.h),
            },
        },
        wgpu::Extent3d {
            width: win.w,
            height: win.h,
            depth_or_array_layers: 1,
        },
    );
}

/// Decode a `256`-byte row-aligned `Rg32Uint` readback window into the nearest `PickHit`.
pub fn decode_pick_window(raw: &[u8], win: PickWindow, filter: PickFilter) -> Option<PickHit> {
    let max_d2 = PICK_RADIUS * PICK_RADIUS;
    let mut best: Option<PickHit> = None;
    for ry in 0..win.h {
        for rx in 0..win.w {
            let off = (ry * PICK_ROW_BYTES + rx * 8) as usize;
            let Some((entity, raw_sub)) = raw.get(off..off + 8).and_then(|c| {
                let s = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
                let g = u32::from_le_bytes([c[4], c[5], c[6], c[7]]);
                EntityId::from_pick_slot(s).map(|e| (e, g))
            }) else {
                continue;
            };
            let is_edge = (raw_sub & EDGE_SUB_TAG) != 0;
            if (filter == PickFilter::Edges && !is_edge) || (filter == PickFilter::Faces && is_edge)
            {
                continue;
            }
            let distance_px_sq = (win.x0 + rx).abs_diff(win.cursor_x).pow(2)
                + (win.y0 + ry).abs_diff(win.cursor_y).pow(2);
            let better =
                best.is_none_or(|b| (distance_px_sq, !is_edge) < (b.distance_px_sq, !b.is_edge));
            if distance_px_sq <= max_d2 && better {
                best = Some(PickHit {
                    entity,
                    sub_id: raw_sub & !EDGE_SUB_TAG,
                    distance_px_sq,
                    is_edge,
                    index: None,
                });
            }
        }
    }
    best
}

/// Synchronous GPU ID pick inside a cropped `19x19 px` window centered on `(cx, cy)` (`native`).
#[cfg(not(target_arch = "wasm32"))]
pub fn pick_id_at(
    rd: &RenderDevice,
    gpu: &SceneGpu,
    vw: u32,
    vh: u32,
    cx: u32,
    cy: u32,
) -> Result<Option<PickHit>> {
    let (w, h) = (vw.clamp(1, 8_192), vh.clamp(1, 8_192));
    let pipes = PickPipelines::new(
        &rd.device,
        gpu.bind_group_layout(),
        gpu.nurbs_bind_group_layout(),
    );
    let u = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
    let id_tex = create_tex_2d(
        &rd.device,
        "pick",
        MAX_PICK_DIM,
        MAX_PICK_DIM,
        wgpu::TextureFormat::Rg32Uint,
        u,
    );
    let depth_tex = create_depth_texture(&rd.device, MAX_PICK_DIM, MAX_PICK_DIM);
    let (id_v, dv, win) = (
        id_tex.create_view(&Default::default()),
        depth_tex.create_view(&Default::default()),
        PickWindow::around([cx, cy], [w, h]),
    );
    pipes.write_crop(&rd.queue, win);
    let rb = rd.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("pick-rb"),
        size: u64::from(PICK_ROW_BYTES) * u64::from(win.h),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = rd.device.create_command_encoder(&Default::default());
    encode_pick_pass(
        &mut enc,
        &pipes,
        gpu,
        (&id_tex, &id_v, &dv),
        &rb,
        win,
        PickFilter::Any,
    );
    rd.queue.submit(Some(enc.finish()));
    let raw = map_buffer_sync(&rd.device, &rb)?;
    Ok(decode_pick_window(&raw, win, PickFilter::Any))
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn map_buffer_sync(dev: &wgpu::Device, buf: &wgpu::Buffer) -> Result<Vec<u8>> {
    use std::sync::{Arc, atomic::AtomicU8, atomic::Ordering};
    let (slice, flag) = (buf.slice(..), Arc::new(AtomicU8::new(0)));
    let cb = Arc::clone(&flag);
    slice.map_async(wgpu::MapMode::Read, move |r| {
        cb.store(if r.is_ok() { 1 } else { 2 }, Ordering::Release)
    });
    // On a device other threads poll too, the callback can run on their poll after ours returns.
    let start = std::time::Instant::now();
    while flag.load(Ordering::Acquire) == 0 && start.elapsed().as_secs() < 10 {
        let _ = dev.poll(wgpu::PollType::wait_indefinitely());
        std::thread::yield_now();
    }
    if flag.load(Ordering::Acquire) != 1 {
        return Err(Error::gpu("failed to map GPU readback buffer"));
    }
    let data = slice.get_mapped_range().to_vec();
    buf.unmap();
    Ok(data)
}

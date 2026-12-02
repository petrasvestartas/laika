//! Cross-platform non-blocking `map_async` GPU picker (`AsyncPicker`) running identically
//! on native `wgpu` and browser `wasm32` WebGPU without stalling the main UI thread.

use crate::device::RenderDevice;
use crate::pick::{
    PICK_RADIUS, PICK_ROW_BYTES, PickFilter, PickHit, PickPipelines, PickWindow,
    decode_pick_window, encode_pick_pass,
};
use crate::scene_gpu::SceneGpu;
use crate::snapshot::{create_depth_texture, create_tex_2d};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

const MAX_PICK_DIM: u32 = 2 * PICK_RADIUS + 1;

/// Caller intent associated with a queued GPU `Rg32Uint` pick query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickKind {
    Click { shift: bool, ctrl: bool },
    Hover,
}

/// Completed GPU `Rg32Uint` pick harvested on a subsequent frame after `map_async` resolves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HarvestedPick {
    pub hit: Option<PickHit>,
    pub kind: PickKind,
    pub filter: PickFilter,
    pub cursor_px: [u32; 2],
}

#[derive(Clone, Copy)]
struct PendingPick {
    cursor_px: [u32; 2],
    filter: PickFilter,
    kind: PickKind,
}

#[derive(Clone, Copy)]
struct InflightPick {
    win: PickWindow,
    filter: PickFilter,
    kind: PickKind,
    generation: u64,
}

struct CachedPickTargets {
    size: [u32; 2],
    id_tex: wgpu::Texture,
    id_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
}

/// Persistent `4,864`-byte staging-buffer GPU ID picker (`native` + `wasm32`).
pub struct AsyncPicker {
    pipes: PickPipelines,
    readback: wgpu::Buffer,
    targets: Option<CachedPickTargets>,
    pending: Option<PendingPick>,
    inflight: Option<InflightPick>,
    copied: bool,
    ready: Arc<AtomicU8>,
    generation: u64,
}

impl AsyncPicker {
    pub fn new(rd: &RenderDevice, bgl: &wgpu::BindGroupLayout) -> Self {
        let pipes = PickPipelines::new(&rd.device, bgl);
        let readback = rd.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("async-pick-readback"),
            size: u64::from(PICK_ROW_BYTES) * u64::from(MAX_PICK_DIM),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            pipes,
            readback,
            targets: None,
            pending: None,
            inflight: None,
            copied: false,
            ready: Arc::new(AtomicU8::new(0)),
            generation: 0,
        }
    }

    /// Queue a user click pick (superseding any pending or stale hover pick).
    pub fn request_click(
        &mut self,
        cursor_px: [u32; 2],
        filter: PickFilter,
        shift: bool,
        ctrl: bool,
    ) {
        self.generation = self.generation.wrapping_add(1);
        self.pending = Some(PendingPick {
            cursor_px,
            filter,
            kind: PickKind::Click { shift, ctrl },
        });
    }

    /// Queue a hover pre-selection pick unless a click or inflight readback is active.
    pub fn request_hover(&mut self, cursor_px: [u32; 2]) -> bool {
        if self.inflight.is_some() {
            return false;
        }
        if matches!(self.pending, Some(p) if matches!(p.kind, PickKind::Click { .. })) {
            return false;
        }
        self.generation = self.generation.wrapping_add(1);
        self.pending = Some(PendingPick {
            cursor_px,
            filter: PickFilter::Any,
            kind: PickKind::Hover,
        });
        true
    }

    pub fn cancel(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.pending = None;
    }

    /// True while a request is waiting to be encoded into a command buffer.
    pub fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// True while a request is waiting to encode or an async `map_async` copy is in flight.
    pub fn is_busy(&self) -> bool {
        self.pending.is_some() || self.inflight.is_some()
    }

    /// Encode the scissored `19x19` `Rg32Uint` pass onto `enc` if a request is ready.
    pub fn encode_if_pending(
        &mut self,
        rd: &RenderDevice,
        enc: &mut wgpu::CommandEncoder,
        gpu: &SceneGpu,
        viewport_px: [u32; 2],
    ) {
        if self.inflight.is_some() {
            return;
        }
        let Some(req) = self.pending.take() else {
            return;
        };
        let (vw, vh) = (
            viewport_px[0].clamp(1, 8_192),
            viewport_px[1].clamp(1, 8_192),
        );
        if !matches!(&self.targets, Some(t) if t.size == [vw, vh]) {
            let (u, fmt) = (
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                wgpu::TextureFormat::Rg32Uint,
            );
            let id_tex = create_tex_2d(&rd.device, "pick-id", vw, vh, fmt, u);
            let depth_tex = create_depth_texture(&rd.device, vw, vh);
            self.targets = Some(CachedPickTargets {
                size: [vw, vh],
                id_view: id_tex.create_view(&Default::default()),
                depth_view: depth_tex.create_view(&Default::default()),
                id_tex,
            });
        }
        let Some(t) = &self.targets else { return };
        let win = PickWindow::around(req.cursor_px, [vw, vh]);
        let tgts = (&t.id_tex, &t.id_view, &t.depth_view);
        encode_pick_pass(enc, &self.pipes, gpu, tgts, &self.readback, win, req.filter);
        self.ready.store(0, Ordering::Release);
        self.inflight = Some(InflightPick {
            win,
            filter: req.filter,
            kind: req.kind,
            generation: self.generation,
        });
        self.copied = true;
    }

    /// Call immediately after `queue.submit(...)` to start non-blocking `map_async`.
    pub fn begin_map_after_submit(
        &mut self,
        rd: &RenderDevice,
        wake: impl FnOnce() + Send + 'static,
    ) {
        if !self.copied {
            return;
        }
        self.copied = false;
        let flag = Arc::clone(&self.ready);
        self.readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |res| {
                flag.store(if res.is_ok() { 1 } else { 2 }, Ordering::Release);
                wake();
            });
        let _ = rd.device.poll(wgpu::PollType::Poll);
    }

    /// Harvest a completed `map_async` result without blocking; returns `None` while pending.
    pub fn poll_harvest(&mut self, rd: &RenderDevice) -> Option<HarvestedPick> {
        if self.inflight.is_some() {
            let _ = rd.device.poll(wgpu::PollType::Poll);
        }
        let status = self.ready.load(Ordering::Acquire);
        if status == 0 {
            return None;
        }
        let inf = self.inflight.take()?;
        if status == 2 {
            self.readback.unmap();
            self.ready.store(0, Ordering::Release);
            return None;
        }
        let hit = {
            let mapped = self.readback.slice(..).get_mapped_range();
            decode_pick_window(&mapped, inf.win, inf.filter)
        };
        self.readback.unmap();
        self.ready.store(0, Ordering::Release);
        if inf.generation != self.generation && matches!(inf.kind, PickKind::Hover) {
            return None;
        }
        Some(HarvestedPick {
            hit,
            kind: inf.kind,
            filter: inf.filter,
            cursor_px: [inf.win.cursor_x, inf.win.cursor_y],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pick::EDGE_SUB_TAG;
    use laika_viewer_model::EntityId;

    fn write_texel(buf: &mut [u8], x: u32, y: u32, slot: u32, sub_id: u32) {
        let off = (y * PICK_ROW_BYTES + x * 8) as usize;
        buf[off..off + 4].copy_from_slice(&slot.to_le_bytes());
        buf[off + 4..off + 8].copy_from_slice(&sub_id.to_le_bytes());
    }

    #[test]
    fn pick_wgsl_parses_and_decode_pick_window_resolves_object_edge_and_face_hits() {
        let module = naga::front::wgsl::parse_str(crate::pick::PICK_WGSL).unwrap();
        assert_eq!(module.entry_points.len(), 4);

        let win = PickWindow::around([100, 100], [400, 300]);
        assert_eq!((win.x0, win.y0, win.w, win.h), (91, 91, 19, 19));
        let corner = PickWindow::around([0, 299], [400, 300]);
        assert_eq!((corner.x0, corner.w, corner.h), (0, 10, 10));

        let s4 = EntityId(4).to_pick_slot();
        let mut raw = vec![0_u8; (PICK_ROW_BYTES * win.h) as usize];
        write_texel(&mut raw, 9, 9, s4, 11);
        write_texel(&mut raw, 12, 9, s4, EDGE_SUB_TAG | 5);

        let any = decode_pick_window(&raw, win, PickFilter::Any).unwrap();
        assert_eq!(
            (any.entity, any.sub_id, any.is_edge, any.distance_px_sq),
            (EntityId(4), 11, false, 0)
        );
        let edge = decode_pick_window(&raw, win, PickFilter::Edges).unwrap();
        assert_eq!(
            (edge.entity, edge.sub_id, edge.is_edge, edge.distance_px_sq),
            (EntityId(4), 5, true, 9)
        );
        let face = decode_pick_window(&raw, win, PickFilter::Faces).unwrap();
        assert_eq!(
            (face.entity, face.sub_id, face.is_edge),
            (EntityId(4), 11, false)
        );
    }
}

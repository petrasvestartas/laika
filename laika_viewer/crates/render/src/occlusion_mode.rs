//! `OcclusionMode`: when the occlusion passes run. It detects camera cuts and reads the GPU's
//! occlusion decision back a few frames late, so frames the GPU would draw without phase 1 skip
//! those passes entirely instead of dispatching them empty.

use laika_viewer_geometry::OrbitCamera;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

const IDLE: u32 = 0;
const COPIED: u32 = 1;
const PENDING: u32 = 2;
const READY: u32 = 3;

pub struct OcclusionMode {
    buf: wgpu::Buffer,
    state: Arc<AtomicU32>,
    /// The copy in flight was recorded before a reset: its answer is about other geometry.
    stale: bool,
    /// The last decision read back; `None` until one arrives after a reset.
    pub(crate) on: Option<bool>,
    /// Eye, view direction and projection of the last frame.
    view: Option<[f64; 7]>,
}

impl OcclusionMode {
    pub fn new(dev: &wgpu::Device) -> Self {
        let buf = dev.create_buffer(&wgpu::BufferDescriptor {
            label: Some("occlusion-mode"),
            size: 4,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            buf,
            state: Arc::new(AtomicU32::new(IDLE)),
            stale: false,
            on: None,
            view: None,
        }
    }

    /// A jump of more than a quarter of the orbit distance or about `25°` makes last frame's
    /// visibility a poor guess for phase 1.
    pub fn camera_cut(&mut self, cam: &OrbitCamera) -> bool {
        let (eye, target) = (cam.eye_mm(), cam.target_mm());
        let d = [0, 1, 2].map(|k| target[k] - eye[k]);
        let len = d.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-9);
        let ortho = f64::from(u8::from(cam.orthographic));
        let now = [
            eye[0],
            eye[1],
            eye[2],
            d[0] / len,
            d[1] / len,
            d[2] / len,
            ortho,
        ];
        let cut = self.view.is_none_or(|v| {
            let moved = (0..3).map(|k| (now[k] - v[k]).powi(2)).sum::<f64>().sqrt();
            let turn = (3..6).map(|k| now[k] * v[k]).sum::<f64>();
            moved > 0.25 * len || turn < 0.9 || now[6] != v[6]
        });
        self.view = Some(now);
        cut
    }

    pub fn forget(&mut self) {
        (self.on, self.stale) = (None, self.state.load(Relaxed) != IDLE);
    }

    /// Map last frame's copy (it has been submitted by now) and take a finished read.
    pub fn poll(&mut self, dev: &wgpu::Device) {
        let state = self.state.load(Relaxed);
        if state == COPIED {
            self.state.store(PENDING, Relaxed);
            let done = Arc::clone(&self.state);
            self.buf.slice(..).map_async(wgpu::MapMode::Read, move |r| {
                done.store(if r.is_ok() { READY } else { IDLE }, Relaxed);
            });
        }
        if state == COPIED || state == PENDING {
            let _ = dev.poll(wgpu::PollType::Poll);
        }
        if self.state.load(Relaxed) == READY {
            let word = self.buf.slice(..).get_mapped_range().first().copied();
            self.buf.unmap();
            if !std::mem::take(&mut self.stale) {
                self.on = word.map(|w| w != 0);
            }
            self.state.store(IDLE, Relaxed);
        }
    }

    /// Copy the decision word at `args[at]` once this frame has made it, unless a read is busy.
    pub fn copy(&self, enc: &mut wgpu::CommandEncoder, args: &wgpu::Buffer, at: u64) {
        if self.state.load(Relaxed) == IDLE {
            enc.copy_buffer_to_buffer(args, at, &self.buf, 0, 4);
            self.state.store(COPIED, Relaxed);
        }
    }
}

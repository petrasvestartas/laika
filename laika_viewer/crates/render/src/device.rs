//! `RenderDevice` (`wgpu::Device` + `wgpu::Queue`), `RenderOptions`, and `304 B` `FrameUniform`.

use bytemuck::{Pod, Zeroable};
use laika_viewer_geometry::{CPlane, OrbitCamera};
#[cfg(not(target_arch = "wasm32"))]
use laika_viewer_model::{Error, Result};
use serde::{Deserialize, Serialize};

pub const MAX_CLIP_PLANES: usize = 6;
pub const GRID_HALF_CELLS: u32 = 30;
pub const GRID_INSTANCE_COUNT: u32 = GRID_HALF_CELLS * 4 + 3;
pub const MAX_GPU_BUFFER_BYTES: u64 = 256 * 1024 * 1024;

/// Viewport shading mode encoded into `FrameUniform::eye_rel[3]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisplayStyle {
    #[default]
    ShadedEdges = 0,
    Shaded = 1,
    Wireframe = 2,
    Arctic = 3,
    XRay = 4,
    Realistic = 5,
}

impl DisplayStyle {
    pub const fn code(self) -> f32 {
        self as u8 as f32
    }
    pub const fn draws_solids(self) -> bool {
        !matches!(self, Self::Wireframe)
    }
    pub const fn draws_edges(self) -> bool {
        !matches!(self, Self::Shaded | Self::Realistic)
    }
}

/// Complete per-frame rendering options consumed by `SceneGpu`, `SectionPass`, and `SsaoPass`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderOptions {
    pub style: DisplayStyle,
    pub opacity: f32,
    pub show_grid: bool,
    pub show_edges: bool,
    pub lighting: bool,
    pub backfaces: bool,
    pub outlines: bool,
    pub outline_px: f32,
    pub ground_shadow: bool,
    pub shadows: bool,
    pub point_size: f32,
    pub edl_strength: f32,
    pub clip_planes: [[f64; 4]; MAX_CLIP_PLANES],
    pub clip_count: usize,
    pub clip_fill: bool,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            style: DisplayStyle::ShadedEdges,
            opacity: 1.0,
            show_grid: true,
            show_edges: true,
            lighting: false,
            backfaces: false,
            outlines: false,
            outline_px: 0.5,
            ground_shadow: true,
            shadows: false,
            point_size: 1.0,
            edl_strength: 0.25,
            clip_planes: [[0.0; 4]; MAX_CLIP_PLANES],
            clip_count: 0,
            clip_fill: true,
        }
    }
}

impl RenderOptions {
    pub fn from_legacy(
        style: DisplayStyle,
        opacity: f32,
        sec: Option<[f64; 4]>,
        show_grid: bool,
        enable_ao: bool,
    ) -> Self {
        let mut clip_planes = [[0.0; 4]; MAX_CLIP_PLANES];
        if let Some(p) = sec {
            clip_planes[0] = p;
        }
        Self {
            style,
            opacity,
            show_grid,
            outlines: style == DisplayStyle::Arctic,
            shadows: enable_ao && style != DisplayStyle::Arctic,
            clip_planes,
            clip_count: usize::from(sec.is_some()),
            ..Self::default()
        }
    }

    pub const fn uses_ao(&self) -> bool {
        matches!(self.style, DisplayStyle::Arctic | DisplayStyle::Realistic) || self.shadows
    }

    pub const fn uses_post_pass(&self) -> bool {
        self.uses_ao() || (self.outlines && self.outline_px > 0.0)
    }
}

/// `304`-byte per-frame uniform buffer (`19 x 16 B`, 16-byte aligned for WebGPU WGSL).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct FrameUniform {
    pub view_proj: [f32; 16],
    pub eye_rel: [f32; 4],
    pub light_dir: [f32; 4],
    pub viewport_px: [f32; 4],
    pub section_plane: [f32; 4],
    pub cplane_origin: [f32; 4],
    pub cplane_x: [f32; 4],
    pub cplane_y: [f32; 4],
    pub clip_planes: [[f32; 4]; MAX_CLIP_PLANES],
    pub view_flags: [f32; 4],
    pub clip_opts: [f32; 4],
}

const _: () = assert!(core::mem::size_of::<FrameUniform>() == 304);

impl FrameUniform {
    pub fn from_camera(
        cam: &OrbitCamera,
        cp: &CPlane,
        anc: [f64; 3],
        vp: [u32; 2],
        style: DisplayStyle,
        opacity: f32,
        sec: Option<[f64; 4]>,
    ) -> Self {
        Self::from_options(
            cam,
            cp,
            anc,
            vp,
            &RenderOptions::from_legacy(style, opacity, sec, true, false),
        )
    }

    pub fn from_options(
        cam: &OrbitCamera,
        cp: &CPlane,
        anc: [f64; 3],
        vp: [u32; 2],
        opts: &RenderOptions,
    ) -> Self {
        Self::from_options_ppp(cam, cp, anc, vp, opts, 1.0)
    }

    pub fn from_options_ppp(
        cam: &OrbitCamera,
        cp: &CPlane,
        anc: [f64; 3],
        [vw_u, vh_u]: [u32; 2],
        opts: &RenderOptions,
        ppp: f32,
    ) -> Self {
        let (vw, vh) = (f64::from(vw_u.max(1)), f64::from(vh_u.max(1)));
        let eye = cam.eye_mm();
        let (step, maj) = (
            cp.grid_step_mm.max(1.0) as f32,
            cp.major_every.max(1) as f32,
        );
        let mut clip_planes = [[0.0_f32; 4]; MAX_CLIP_PLANES];
        let mut cnt = 0_usize;
        for &[nx, ny, nz, dw] in opts
            .clip_planes
            .iter()
            .take(opts.clip_count.min(MAX_CLIP_PLANES))
        {
            let l = (nx * nx + ny * ny + nz * nz).sqrt();
            if l > 1.0e-9 && dw.is_finite() {
                let (ux, uy, uz, d) = (nx / l, ny / l, nz / l, dw / l);
                let dr = d + ux * anc[0] + uy * anc[1] + uz * anc[2];
                clip_planes[cnt] = [ux as f32, uy as f32, uz as f32, dr as f32];
                cnt += 1;
            }
        }
        let (b, dpr) = (|v: bool| f32::from(u8::from(v)), ppp.clamp(1.0, 4.0));
        let v3w = |v: [f64; 3], w: f32| [v[0] as f32, v[1] as f32, v[2] as f32, w];
        let rel = |p: [f64; 3]| [p[0] - anc[0], p[1] - anc[1], p[2] - anc[2]];
        Self {
            view_proj: cam.view_proj_anchored(vw / vh, anc),
            eye_rel: v3w(rel(eye), opts.style.code()),
            light_dir: [0.485_1, -0.379_0, 0.788_0, opts.opacity.clamp(0.05, 1.0)],
            viewport_px: [vw as f32, vh as f32, step, maj],
            section_plane: clip_planes[0],
            cplane_origin: v3w(rel(cp.origin_mm), cnt as f32),
            cplane_x: v3w(cp.x_axis, GRID_HALF_CELLS as f32),
            cplane_y: v3w(cp.y_axis, step * maj),
            clip_planes,
            view_flags: [
                b(opts.lighting || matches!(opts.style, DisplayStyle::Realistic)),
                b(opts.backfaces),
                if opts.show_edges && !matches!(opts.style, DisplayStyle::Realistic) {
                    dpr
                } else {
                    -dpr
                },
                opts.point_size.clamp(0.25, 16.0),
            ],
            clip_opts: [
                b(opts.clip_fill),
                opts.edl_strength.clamp(0.0, 4.0),
                b(cam.orthographic),
                b(opts.outlines),
            ],
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn quiet_instance(backends: wgpu::Backends) -> wgpu::Instance {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = backends;
    desc.flags = wgpu::InstanceFlags::DISCARD_HAL_LABELS;
    wgpu::Instance::new(desc)
}

/// One instance for all headless devices: threads that open their own crash the Vulkan loader.
#[cfg(not(target_arch = "wasm32"))]
pub static HEADLESS_INSTANCE: std::sync::LazyLock<wgpu::Instance> =
    std::sync::LazyLock::new(|| quiet_instance(wgpu::Backends::PRIMARY));

/// Shared `wgpu` handle usable in headless CLI/test passes and live `eframe` viewports.
#[derive(Clone, Debug)]
pub struct RenderDevice {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl RenderDevice {
    pub fn from_parts(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        Self { device, queue }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn open_headless() -> Result<Self> {
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        };
        let mut found = pollster::block_on(HEADLESS_INSTANCE.request_adapter(&options));
        if found.is_err() {
            // Two threads must not share an OpenGL instance, so each device gets its own.
            found =
                pollster::block_on(quiet_instance(wgpu::Backends::GL).request_adapter(&options));
        }
        let adapter = found.map_err(|e| Error::gpu(format!("no compatible wgpu adapter: {e}")))?;
        let mut limits = wgpu::Limits::default().using_resolution(adapter.limits());
        limits.max_buffer_size = adapter.limits().max_buffer_size.min(MAX_GPU_BUFFER_BYTES);
        let binding = adapter.limits().max_storage_buffer_binding_size;
        limits.max_storage_buffer_binding_size = binding.min(MAX_GPU_BUFFER_BYTES);
        let desc = wgpu::DeviceDescriptor {
            required_features: adapter.features() & crate::points_cs_pipes::POINT_RASTER_FEATURES,
            required_limits: limits,
            ..Default::default()
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&desc))
            .map_err(|e| Error::gpu(format!("wgpu device creation failed: {e}")))?;
        Ok(Self { device, queue })
    }
}

impl FrameUniform {
    pub fn as_bytes(&self) -> &[u8] {
        bytemuck::bytes_of(self)
    }
}

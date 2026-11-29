//! `RenderDevice` (`wgpu::Device` + `wgpu::Queue`) with `256 MiB` safe buffer ceiling and
//! 16-byte-aligned `FrameUniform` shared across all CAD passes.

use bytemuck::{Pod, Zeroable};
use laika_viewer_geometry::{CPlane, OrbitCamera};
#[cfg(not(target_arch = "wasm32"))]
use laika_viewer_model::{Error, Result};
use serde::{Deserialize, Serialize};

/// Viewport shading mode encoded into `FrameUniform::eye_rel[3]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisplayStyle {
    #[default]
    ShadedEdges = 0,
    Shaded = 1,
    Wireframe = 2,
    Arctic = 3,
    XRay = 4,
}

impl DisplayStyle {
    pub const fn code(self) -> f32 {
        match self {
            Self::ShadedEdges => 0.0,
            Self::Shaded => 1.0,
            Self::Wireframe => 2.0,
            Self::Arctic => 3.0,
            Self::XRay => 4.0,
        }
    }

    pub const fn draws_solids(self) -> bool {
        !matches!(self, Self::Wireframe)
    }

    /// Viewport clear colour: Arctic's warm gallery white, otherwise the theme background.
    pub const fn clear_rgba(self, theme_bg: [f32; 4]) -> [f32; 4] {
        match self {
            Self::Arctic => [0.949, 0.949, 0.941, 1.0],
            _ => theme_bg,
        }
    }

    pub const fn draws_edges(self) -> bool {
        matches!(
            self,
            Self::ShadedEdges | Self::Wireframe | Self::Arctic | Self::XRay
        )
    }
}

/// Number of `6`-vertex instanced line quads in the finite Rhino3D `CPlane` grid (`±30` cells + 3 axes).
pub const GRID_HALF_CELLS: u32 = 30;
pub const GRID_INSTANCE_COUNT: u32 = GRID_HALF_CELLS * 4 + 3;

/// 176-byte per-frame uniform buffer (`16 B` aligned on every field for WebGPU WGSL).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct FrameUniform {
    pub view_proj: [f32; 16],    // 64 B: Reverse-Z Proj * View_anchored
    pub eye_rel: [f32; 4],       // 16 B: xyz = eye_mm - anchor_mm, w = DisplayStyle::code
    pub light_dir: [f32; 4],     // 16 B: xyz = studio key light dir, w = global_opacity
    pub viewport_px: [f32; 4],   // 16 B: [width_px, height_px, grid_step_mm, major_every]
    pub section_plane: [f32; 4], // 16 B: [nx, ny, nz, d_anchored]
    pub cplane_origin: [f32; 4], // 16 B: [ox_rel, oy_rel, oz_rel, section_enabled]
    pub cplane_x: [f32; 4],      // 16 B: [xx, xy, xz, grid_half_cells]
    pub cplane_y: [f32; 4],      // 16 B: [yx, yy, yz, z_axis_len_mm]
}

const _: () = assert!(core::mem::size_of::<FrameUniform>() == 176);

impl FrameUniform {
    pub fn from_camera(
        camera: &OrbitCamera,
        cplane: &CPlane,
        anchor_mm: [f64; 3],
        [viewport_w, viewport_h]: [u32; 2],
        style: DisplayStyle,
        opacity: f32,
        section_world: Option<[f64; 4]>,
    ) -> Self {
        let vw = (viewport_w.max(1)) as f64;
        let vh = (viewport_h.max(1)) as f64;
        let view_proj = camera.view_proj_anchored(vw / vh, anchor_mm);
        let eye = camera.eye_mm();
        let eye_rel = [
            (eye[0] - anchor_mm[0]) as f32,
            (eye[1] - anchor_mm[1]) as f32,
            (eye[2] - anchor_mm[2]) as f32,
            style.code(),
        ];
        // Architectural studio key light from azimuth 38 deg, altitude 52 deg (normalized).
        let light_dir = [0.485_1, -0.379_0, 0.788_0, opacity.clamp(0.05, 1.0)];
        let step_mm = cplane.grid_step_mm.max(1.0) as f32;
        let major_n = cplane.major_every.max(1) as f32;
        let viewport_px = [vw as f32, vh as f32, step_mm, major_n];
        let (section_plane, sec_on) = match section_world {
            Some([nx, ny, nz, d_world]) => {
                // Convert `n . x_world + d_world >= 0` to anchored `n . x_rel + d_rel >= 0`:
                let d_rel = d_world + nx * anchor_mm[0] + ny * anchor_mm[1] + nz * anchor_mm[2];
                ([nx as f32, ny as f32, nz as f32, d_rel as f32], 1.0_f32)
            }
            None => ([0.0; 4], 0.0_f32),
        };
        let cplane_origin = [
            (cplane.origin_mm[0] - anchor_mm[0]) as f32,
            (cplane.origin_mm[1] - anchor_mm[1]) as f32,
            (cplane.origin_mm[2] - anchor_mm[2]) as f32,
            sec_on,
        ];
        let cplane_x = [
            cplane.x_axis[0] as f32,
            cplane.x_axis[1] as f32,
            cplane.x_axis[2] as f32,
            GRID_HALF_CELLS as f32,
        ];
        let cplane_y = [
            cplane.y_axis[0] as f32,
            cplane.y_axis[1] as f32,
            cplane.y_axis[2] as f32,
            step_mm * major_n,
        ];
        Self {
            view_proj,
            eye_rel,
            light_dir,
            viewport_px,
            section_plane,
            cplane_origin,
            cplane_x,
            cplane_y,
        }
    }
}

/// Shared `wgpu` handle usable in both headless CLI/test passes and live `eframe` viewports.
#[derive(Clone, Debug)]
pub struct RenderDevice {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// Safe `256 MiB` storage/buffer cap matching portable WebGPU hardware limits.
pub const MAX_GPU_BUFFER_BYTES: u64 = 256 * 1024 * 1024;

impl RenderDevice {
    pub fn from_parts(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        Self { device, queue }
    }

    /// Open a headless native GPU adapter (Vulkan/Metal/DX12/GL fallback) for CLI & snapshot tests.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open_headless() -> Result<Self> {
        pollster::block_on(Self::open_headless_async())
    }

    #[cfg(not(target_arch = "wasm32"))]
    async fn open_headless_async() -> Result<Self> {
        let instance = wgpu::Instance::default();
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
            })
            .await
            .map_err(|e| Error::gpu(format!("no compatible wgpu adapter: {e}")))?;

        let adapter_limits = adapter.limits();
        let mut limits = wgpu::Limits::default().using_resolution(adapter_limits.clone());
        limits.max_buffer_size = adapter_limits.max_buffer_size.min(MAX_GPU_BUFFER_BYTES);
        limits.max_storage_buffer_binding_size = adapter_limits
            .max_storage_buffer_binding_size
            .min(MAX_GPU_BUFFER_BYTES);

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("laika-viewer-headless"),
                required_features: wgpu::Features::empty(),
                required_limits: limits,
                memory_hints: wgpu::MemoryHints::Performance,
                ..Default::default()
            })
            .await
            .map_err(|e| Error::gpu(format!("wgpu device creation failed: {e}")))?;
        Ok(Self { device, queue })
    }
}

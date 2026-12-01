//! L1 `laika-viewer-render`: `wgpu` 29 Reverse-Z CAD renderer, Rhino3D `CPlane` grid,
//! multi-plane (`<= 6`) solid section caps (`SectionPass`), GTAO + ground contact shadow +
//! silhouette pass (`SsaoPass`), PointCloud Eye-Dome Lighting, `Rg32Uint` GPU picking,
//! offscreen PNG snapshots, and Wood-style diagram rasterizer.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod canvas;
pub mod clip;
pub mod device;
pub mod diagram;
pub mod packet;
pub mod pick;
pub mod pipelines;
pub mod scene_gpu;
pub mod shaders;
pub mod snapshot;
pub mod ssao;
pub mod visuals;

pub use clip::SectionPass;
pub use device::{DisplayStyle, FrameUniform, MAX_CLIP_PLANES, RenderDevice, RenderOptions};
pub use diagram::{DiagramCard, DiagramVisual, TechnicalSheet, render_technical_sheet_png};
pub use packet::{GizmoDrawState, ScenePacket};
pub use pick::PickHit;
#[cfg(not(target_arch = "wasm32"))]
pub use pick::pick_id_at;
pub use pipelines::{DEPTH_FORMAT, begin_cad_pass};
pub use scene_gpu::SceneGpu;
pub use snapshot::encode_rgba_png;
#[cfg(not(target_arch = "wasm32"))]
pub use snapshot::{render_scene_rgba8, render_scene_rgba8_ao, render_scene_with_options};
pub use ssao::SsaoPass;

//! L1 `laika-viewer-render`: `wgpu` 29 Reverse-Z CAD renderer, WGSL shaders, 13-handle
//! Gumball pass, cropped `Rg32Uint` GPU ID picking, offscreen PNG snapshots, and pure-Rust
//! Wood-style technical diagram rasterizer.
//!
//! Layer boundary (`AGENTS.md`): zero dependencies on `egui`, `eframe`, `winit`, or `rfd`;
//! builds cleanly for both native targets and `wasm32-unknown-unknown`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod canvas;
pub mod device;
pub mod diagram;
pub mod packet;
pub mod pick;
pub mod pipelines;
pub mod scene_gpu;
pub mod shaders;
pub mod snapshot;
pub mod visuals;

pub use device::{DisplayStyle, FrameUniform, RenderDevice};
pub use diagram::{DiagramCard, DiagramVisual, TechnicalSheet, render_technical_sheet_png};
pub use packet::{GizmoDrawState, ScenePacket};
pub use pick::PickHit;
#[cfg(not(target_arch = "wasm32"))]
pub use pick::pick_id_at;
pub use pipelines::DEPTH_FORMAT;
pub use scene_gpu::SceneGpu;
pub use snapshot::encode_rgba_png;
#[cfg(not(target_arch = "wasm32"))]
pub use snapshot::render_scene_rgba8;

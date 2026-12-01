//! L1 `laika-viewer-render`: `wgpu` 29 Reverse-Z CAD renderer, Rhino3D `CPlane` grid,
//! GTAO + ground contact shadow pass (`SsaoPass`), 13-handle Gumball pass, cropped
//! `Rg32Uint` GPU ID picking (`native` + `wasm32`), offscreen PNG snapshots, and diagrams.
//!
//! Layer boundary (`AGENTS.md`): zero dependencies on `egui`, `eframe`, `winit`, or `rfd`;
//! builds cleanly for both native targets and `wasm32-unknown-unknown`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod canvas;
pub mod device;
pub mod diagram;
pub mod gizmo_gpu;
pub mod packet;
pub mod pick;
pub mod pick_async;
pub mod pipelines;
pub mod scene_gpu;
pub mod shaders;
pub mod snapshot;
pub mod ssao;
pub mod visuals;
pub mod widget_mesh;

pub use device::{DisplayStyle, FrameUniform, RenderDevice};
pub use diagram::{DiagramCard, DiagramVisual, TechnicalSheet, render_technical_sheet_png};
pub use packet::{GizmoDrawState, ScenePacket};
#[cfg(not(target_arch = "wasm32"))]
pub use pick::pick_id_at;
pub use pick::{EDGE_SUB_TAG, PICK_RADIUS, PickFilter, PickHit, PickWindow, decode_pick_window};
pub use pick_async::{AsyncPicker, HarvestedPick, PickKind};
pub use pipelines::{DEPTH_FORMAT, begin_cad_pass};
pub use scene_gpu::SceneGpu;
pub use snapshot::encode_rgba_png;
#[cfg(not(target_arch = "wasm32"))]
pub use snapshot::{render_scene_rgba8, render_scene_rgba8_ao};
pub use ssao::SsaoPass;

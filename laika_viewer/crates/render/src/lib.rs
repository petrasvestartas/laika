//! L1 `laika-viewer-render`: `wgpu` 29 Reverse-Z CAD renderer, Rhino3D `CPlane` grid,
//! multi-plane (`<= 6`) solid section caps (`SectionPass`), Session Viewer Arctic GTAO +
//! ground contact shadow + silhouette pass (`SsaoPass`), `4x MSAA` 3D Gumball pass,
//! PointCloud Eye-Dome Lighting, `Rg32Uint` GPU picking, and offscreen PNG snapshots.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod canvas;
pub mod clip;
pub mod device;
pub mod diagram;
pub mod gizmo_gpu;
pub mod nurbs_pass;
pub mod packet;
pub(crate) mod pass_util;
pub mod pick;
pub mod pick_async;
pub(crate) mod pick_pipes;
pub mod pipelines;
pub mod scene_gpu;
pub mod shaders;
pub mod snapshot;
pub mod ssao;
pub mod visuals;
pub mod widget_mesh;

pub use clip::SectionPass;
pub use device::{DisplayStyle, FrameUniform, MAX_CLIP_PLANES, RenderDevice, RenderOptions};
pub use diagram::{
    DiagramCard, DiagramVisual, TechnicalSheet, compose_stage_split_png, render_technical_sheet_png,
};
pub use packet::{GizmoDrawState, RowSpan, ScenePacket};
#[cfg(not(target_arch = "wasm32"))]
pub use pick::pick_id_at;
pub use pick::{EDGE_SUB_TAG, PICK_RADIUS, PickFilter, PickHit, PickWindow, decode_pick_window};
pub use pick_async::{AsyncPicker, HarvestedPick, PickKind};
pub use pipelines::{DEPTH_FORMAT, begin_cad_pass};
pub use scene_gpu::SceneGpu;
pub use snapshot::encode_rgba_png;
#[cfg(not(target_arch = "wasm32"))]
pub use snapshot::{render_scene_rgba8, render_scene_rgba8_ao, render_scene_with_options};
pub use ssao::SsaoPass;

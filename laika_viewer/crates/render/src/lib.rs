//! L1 `laika-viewer-render`: `wgpu` 29 Reverse-Z CAD renderer, Rhino3D `CPlane` grid,
//! multi-plane (`<= 6`) solid section caps (`SectionPass`), PointCloud Eye-Dome Lighting
//! (`EdlPass`), Session Viewer Arctic GTAO + ground contact shadow + silhouette pass (`SsaoPass`),
//! Realistic PBR + IBL + cached key-light shadow map + ground catcher (`RealisticPass`),
//! `4x MSAA` 3D Gumball pass, `Rg32Uint` GPU picking, `FrameComposer`, and PNG snapshots.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod canvas;
pub mod clip;
pub mod composer;
pub mod cull;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod cull_tests;
pub mod device;
pub mod diagram;
pub mod dirty_rows;
pub mod edl;
pub mod env_map;
pub mod gizmo_gpu;
pub mod gpu_path;
pub mod hzb;
pub mod nurbs_pass;
pub mod occlusion;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod occlusion_history_tests;
pub mod occlusion_mode;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod occlusion_tests;
pub mod overlay_chunks;
pub mod overlay_cull;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod overlay_cull_tests;
pub mod overlay_draw;
pub mod overlay_sync;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod overlay_test_util;
pub mod packet;
pub mod packet_pool;
pub(crate) mod pass_util;
pub mod pick;
pub mod pick_async;
pub(crate) mod pick_pipes;
pub mod pipelines;
pub mod points_cs;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod points_cs_bench;
pub(crate) mod points_cs_data;
pub(crate) mod points_cs_gpu;
pub mod points_cs_pipes;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod points_cs_tests;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod points_lod_tests;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod points_test_util;
pub mod realistic;
pub(crate) mod realistic_pipes;
pub mod scene2;
pub mod scene2_cull;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod scene2_gpu_tests;
pub(crate) mod scene2_pipes;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod scene2_tests;
pub(crate) mod scene2_upload;
pub mod scene_draw;
pub mod scene_gpu;
pub mod shaders;
pub mod shadow_map;
pub mod snapshot;
pub mod ssao;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests_dirty_rows;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests_realistic;
pub mod visuals;
pub mod widget_mesh;

pub use clip::SectionPass;
pub use composer::FrameComposer;
pub use device::{DisplayStyle, FrameUniform, MAX_CLIP_PLANES, RenderDevice, RenderOptions};
pub use diagram::{
    DiagramCard, DiagramVisual, TechnicalSheet, compose_stage_split_png, render_technical_sheet_png,
};
pub use edl::EdlPass;
pub use gpu_path::GpuPath;
pub use packet::{GizmoDrawState, RowSpan, ScenePacket};
#[cfg(not(target_arch = "wasm32"))]
pub use pick::pick_id_at;
pub use pick::{EDGE_SUB_TAG, PICK_RADIUS, PickFilter, PickHit, PickWindow, decode_pick_window};
pub use pick_async::{AsyncPicker, HarvestedPick, PickKind};
pub use pipelines::{DEPTH_FORMAT, begin_cad_pass};
pub use points_cs::{PointLod, PointPath, PointRaster, PointRasterMode};
pub use points_cs_pipes::POINT_RASTER_FEATURES;
pub use realistic::RealisticPass;
pub use scene_gpu::SceneGpu;
pub use snapshot::encode_rgba_png;
#[cfg(not(target_arch = "wasm32"))]
pub use snapshot::{
    render_scene_on, render_scene_rgba8, render_scene_rgba8_ao, render_scene_with_options,
    snapshot_composer,
};
pub use ssao::SsaoPass;

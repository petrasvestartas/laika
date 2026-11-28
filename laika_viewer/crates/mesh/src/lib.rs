//! L1 `laika-viewer-mesh`: `Pod` GPU vertex/instance/stroke/splat layouts, Cigolle `oct32`
//! octahedral normal encoding, `f64` camera-anchor rebasing, and bounded extraction of
//! every `laika_rs::Geometry` variant (`BRep`, `NurbsSurface`, `NurbsCurve`, `Element`, `Mesh`).
//!
//! Layer boundary (`AGENTS.md`): zero dependencies on `wgpu`, `egui`, `eframe`,
//! `winit`, or `rfd`; builds cleanly for `wasm32-unknown-unknown`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod brep_ext;
pub mod curves;
pub mod extract;
pub mod layout;
pub mod mesh_ext;
pub mod nurbs_ext;
pub mod octahedral;
pub mod rebase;

pub use extract::{DisplayBatch, ExtractLimits, extract_geometry};
pub use layout::{
    FLAG_CONTACT, FLAG_HIDDEN, FLAG_HOVERED, FLAG_SELECTED, FLAG_WIREFRAME_ONLY, GpuVertex,
    InstanceRow, MarkerDot, StrokeSegment, pack_rgba8,
};
pub use octahedral::{
    NO_FACING, NO_NORMAL, oct16_encode, oct32_decode, oct32_encode, pack_facing_oct16,
};
pub use rebase::{AnchorRebase, split_world_xform};

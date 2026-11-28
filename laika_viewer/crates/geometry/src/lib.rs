//! L1 `laika-viewer-geometry`: Z-up CAD camera (`OrbitCamera`), Infinite Reverse-Z
//! projection (`projection`), construction planes (`CPlane`), CAD coordinate parser
//! (`coords`), 6-tier `OSnap`, and 13-handle 3D Gumball (`gizmo`) built on `laika_rs`.
//!
//! Layer boundary (`AGENTS.md`): zero dependencies on `wgpu`, `egui`, `eframe`,
//! `winit`, or `rfd`; builds cleanly for `wasm32-unknown-unknown`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod camera;
pub mod coords;
pub mod cplane;
pub mod gizmo;
pub mod projection;
pub mod snap;

pub use camera::{OrbitCamera, StandardView};
pub use coords::{CoordInput, parse_coord, resolve_coord};
pub use cplane::CPlane;
pub use gizmo::{Gizmo, GizmoAxis, GizmoHandle, line_line_parameters};
pub use laika_rs;
pub use snap::{SnapCandidate, SnapConfig, SnapKind, snap_point};

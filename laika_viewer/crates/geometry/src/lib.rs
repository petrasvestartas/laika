//! L1 `laika-viewer-geometry`: Z-up CAD camera (`OrbitCamera`), Infinite Reverse-Z
//! projection (`projection`), construction planes (`CPlane`), CAD coordinate parser
//! (`coords`), 7-tier `OSnap`, and 13-handle 3D Gumball (`gizmo`, `gizmo_drag`).
//!
//! ```rust
//! use laika_viewer_geometry::{CPlane, OrbitCamera, parse_coord, resolve_coord};
//! let cam = OrbitCamera::default();
//! assert_eq!(cam.view_proj_anchored(16.0 / 9.0, [0.0; 3]).len(), 16);
//! let xyz = resolve_coord(parse_coord("120,240")?, &CPlane::world_xy(), None)?;
//! assert_eq!(xyz, [120.0, 240.0, 0.0]);
//! # Ok::<(), laika_viewer_model::Error>(())
//! ```

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod camera;
pub mod coords;
pub mod cplane;
pub mod gizmo;
pub mod gizmo_drag;
pub mod gizmo_hit;
pub mod projection;
pub mod snap;

pub use camera::{OrbitCamera, StandardView};
pub use coords::{CoordInput, parse_coord, resolve_coord};
pub use cplane::CPlane;
pub use gizmo::{
    ARM, BALL_AT, GRAB_PX, Gizmo, GizmoAlign, GizmoAxis, GizmoHandle, HUB, PLANE_MAX, PLANE_MIN,
    RayMm, TOUCH_GRAB_PX, basis_from_xform, basis_rotation, line_line_parameters,
    orthonormal_basis, plane_hit, world_axes,
};
pub use gizmo_drag::{GizmoDrag, MIN_SCALE, typed_value};
pub use laika_rs;
pub use snap::{SnapCandidate, SnapConfig, SnapKind, project_anchored_pixels, snap_point};

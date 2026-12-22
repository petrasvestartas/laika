//! L1 `laika-viewer-mesh`: `Pod` GPU vertex/instance/stroke/splat/NURBS layouts, Cigolle
//! `oct32` normal encoding, `f64` camera-anchor rebasing, and bounded extraction of
//! every `laika_rs::Geometry` variant (`BRep`, `NurbsSurface`, `NurbsCurve`, `Element`, `Mesh`).
//!
//! ```rust
//! use laika_viewer_mesh::{oct32_decode, oct32_encode};
//! let decoded = oct32_decode(oct32_encode([0.0, 0.0, 1.0])).unwrap_or([0.0; 3]);
//! assert!((decoded[2] - 1.0).abs() < 1.0e-4);
//! ```

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod bounds_fast;
pub mod brep_ext;
pub mod cloud_ext;
pub mod cloud_order;
pub mod cluster;
pub mod curves;
pub mod extract;
pub mod layout;
pub mod mesh_edges;
pub mod mesh_ext;
pub mod nurbs_eval;
pub mod nurbs_ext;
pub mod nurbs_gpu;
pub mod nurbs_spans;
pub mod octahedral;
pub mod pool;
pub mod rebase;
#[cfg(test)]
mod tests_mesh;
#[cfg(test)]
mod tests_pool;

pub use bounds_fast::{fast_geometry_bounds, shift_geometry_f64};
pub use cloud_order::{CLOUD_BATCH, CloudNode, NO_PARENT, morton_shuffle};
pub use cluster::{CLUSTER_TRIS, CLUSTER_VERTS, cut_clusters, morton_order};
pub use curves::push_element_features;
pub use extract::{DisplayBatch, ExtractLimits, extract_geometry};
pub use layout::{
    FLAG_ALPHA_OVERRIDE, FLAG_CLIPPING_PLANE, FLAG_CLOSED_SOLID, FLAG_CONTACT, FLAG_EDGE_OVERRIDE,
    FLAG_FACE_OVERRIDE, FLAG_HIDDEN, FLAG_HOVERED, FLAG_NODE_COLOR, FLAG_POINT_CLOUD,
    FLAG_SELECTED, FLAG_WIREFRAME_ONLY, GpuVertex, InstanceRow, MarkerDot, STROKE_ARROWHEAD,
    STROKE_SURFACE_EDGE, StrokeSegment, pack_rgba8,
};
pub use nurbs_eval::cox_de_boor_f64;
pub use nurbs_gpu::{
    GpuCurveSpan, GpuSurfaceSpan, MAX_GPU_NURBS_ORDER, NurbsGpuTable, cox_de_boor_f32,
};
pub use octahedral::{
    NO_FACING, NO_NORMAL, OCT_NORMAL_UNLIT, oct16_encode, oct32_decode, oct32_encode,
    pack_facing_oct16,
};
pub use pool::{CLUSTER_VERTEX_COLORS, GpuCluster, GpuMesh, MeshPool, NO_MESH, PulledVertex};
pub use rebase::{AnchorRebase, split_world_xform};

//! L4 `laika-viewer-io`: hostile-input-bounded serializers and parsers for `.laika`
//! project archives, `laika_proto` `.pb`/`.json`, Wavefront `.obj`, `.xyz` point clouds,
//! and YAML scene/stage manifests.
//!
//! Layer boundary (`AGENTS.md`): zero dependencies on `egui`, `eframe`, `winit`, or `rfd`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod archive;
pub mod laika_pb;
pub mod limits;
pub mod mesh_cloud;

pub use archive::{
    LaikaArchive, SceneManifest, StageSlideSummary, load_laika_archive, parse_scene_manifest,
    parse_stage_deck_summary, save_laika_archive,
};
pub use laika_pb::{
    decode_session_json, decode_session_pb, encode_session_json, encode_session_pb,
};
pub use limits::{MAX_FILE_BYTES, MAX_SCENE_OBJECTS, validate_bytes_len, validate_session};
pub use mesh_cloud::{export_document_obj, export_pointcloud_xyz, import_obj_str, import_xyz_str};

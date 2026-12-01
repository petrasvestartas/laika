//! L4 `laika-viewer-io`: hostile-input-bounded serializers and parsers for `.laika`
//! project archives, `laika_proto` `.pb`/`.pb.gz`/`.json`, `#session=<base64>` URLs,
//! Wavefront `.obj`, `.ply` & `.xyz` point clouds, Potree 2.0 octrees, and YAML manifests.
//!
//! Layer boundary (`AGENTS.md`): zero dependencies on `egui`, `eframe`, `winit`, or `rfd`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod archive;
pub mod laika_pb;
pub mod limits;
pub mod manifest;
pub mod mesh_cloud;
pub mod ply;
pub mod potree;

pub use archive::{
    LaikaArchive, SceneManifest, StageSlideSummary, load_laika_archive, parse_scene_manifest,
    parse_stage_deck_summary, save_laika_archive,
};
pub use laika_pb::{
    decode_base64_bounded, decode_hash_session, decode_session_json, decode_session_pb,
    encode_base64, encode_session_json, encode_session_pb, unpack_gzip_if_needed,
};
pub use limits::{MAX_FILE_BYTES, MAX_SCENE_OBJECTS, validate_bytes_len, validate_session};
pub use manifest::{
    LoadedScene, ManifestItem, import_into_document_bytes, load_manifest_with, open_document_bytes,
};
#[cfg(not(target_arch = "wasm32"))]
pub use manifest::{import_into_document_path, load_scene_manifest_path, open_document_path};
pub use mesh_cloud::{export_document_obj, export_pointcloud_xyz, import_obj_str, import_xyz_str};
pub use ply::import_ply_bytes;
#[cfg(not(target_arch = "wasm32"))]
pub use potree::load_potree_path;
pub use potree::{
    PotreeAttribute, PotreeBoundingBox, PotreeHierarchy, PotreeMetadata, PotreeOptions,
    build_default_lod, decode_potree2, is_potree2_metadata_path, load_potree2_with,
    potree2_sibling_paths,
};

//! L4 `laika-viewer-io`: hostile-input-bounded serializers and parsers for `.laika`/`.session`
//! project archives, `laika_proto` `.pb`/`.pb.gz`/`.json`, `#session=<base64>` URLs,
//! Wavefront `.obj`, `.ply` & `.xyz` point clouds, Potree 2.0 octrees, and YAML manifests.
//!
//! Layer boundary (`AGENTS.md`): zero dependencies on `egui`, `eframe`, `winit`, or `rfd`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod archive;
pub mod driver;
pub mod laika_pb;
pub mod limits;
pub mod manifest;
pub mod mesh_cloud;
pub mod ply;
pub mod ply_header;
pub mod potree;
pub mod potree_meta;

pub use archive::{
    LaikaArchive, SavedArray, SceneManifest, StageSlideSummary, load_laika_archive,
    parse_scene_manifest, parse_stage_deck_summary, save_laika_archive, saved_arrays,
};
pub use driver::{
    FORMAT_DRIVERS, FormatDriver, accepted_extensions, companion_urls, is_archive_name,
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

use laika_viewer_doc::{Document, Layer};
use laika_viewer_model::{Error, LayerId, Result};

/// Open or import an in-memory batch of `(name, bytes)` files, automatically pairing
/// Potree 2.0 `metadata.json` with sibling `hierarchy.bin` and `octree.bin` buffers.
pub fn import_byte_batch(
    doc: &mut Document,
    pairs: &[(String, &[u8])],
    is_open: bool,
    snap: &mut bool,
) -> (usize, Vec<String>, Vec<String>) {
    let has_potree = pairs.iter().any(|(n, _)| is_potree2_metadata_path(n));
    let (mut count, mut names, mut errs) = (0_usize, Vec::new(), Vec::new());
    for &(ref name, bytes) in pairs {
        if has_potree && name.to_ascii_lowercase().ends_with(".bin") {
            continue;
        }
        let res = if is_potree2_metadata_path(name) {
            load_potree_pair(doc, name, bytes, pairs, is_open, snap)
        } else {
            if !*snap {
                doc.snapshot_for_undo();
                *snap = true;
            }
            load_single_file(doc, name, bytes, is_open)
        };
        match res {
            Ok(n) => {
                count += n;
                names.push(name.clone());
            }
            Err(e) => errs.push(format!("File `{name}` failed: {e}")),
        }
    }
    (count, names, errs)
}

/// Open or import one file and count the objects it brought in.
fn load_single_file(doc: &mut Document, name: &str, bytes: &[u8], is_open: bool) -> Result<usize> {
    if is_open || is_archive_name(name) {
        open_document_bytes(doc, name, bytes)?;
        return Ok(doc.records.len());
    }
    let (_, ids) = import_into_document_bytes(doc, name, bytes)?;
    Ok(ids.len())
}

fn load_potree_pair(
    doc: &mut Document,
    name: &str,
    mb: &[u8],
    pairs: &[(String, &[u8])],
    is_open: bool,
    snap: &mut bool,
) -> Result<usize> {
    fn base_of(s: &str) -> &str {
        s.rsplit(['/', '\\']).next().unwrap_or(s)
    }
    let find_slice = |sib: &str| -> Result<&[u8]> {
        let want = base_of(sib);
        for (file_name, data) in pairs {
            if base_of(file_name).eq_ignore_ascii_case(want) {
                return Ok(*data);
            }
        }
        Err(Error::io(format!(
            "missing `{want}` (include hierarchy.bin & octree.bin)"
        )))
    };
    validate_bytes_len(mb.len(), name)?;
    let meta_json = core::str::from_utf8(mb).map_err(|e| Error::io(e.to_string()))?;
    let (hier_path, oct_path) = potree2_sibling_paths(name).ok_or_else(|| Error::invalid(name))?;
    let cloud = decode_potree2(
        meta_json,
        find_slice(&hier_path)?,
        find_slice(&oct_path)?,
        PotreeOptions::default(),
    )?;
    if !*snap {
        doc.snapshot_for_undo();
        *snap = true;
    }
    if is_open {
        reset_root_layer(doc);
        doc.load_session(Document::new().session, LayerId::DEFAULT);
    }
    let lbl = if cloud.name.trim().is_empty() {
        "potree".to_owned()
    } else {
        cloud.name.clone()
    };
    doc.add_point_cloud(cloud, &lbl)?;
    if is_open {
        fit_if_non_empty(doc);
    }
    Ok(1)
}

pub(crate) fn reset_root_layer(doc: &mut Document) {
    doc.layers = vec![Layer::default_root(&doc.theme)];
    doc.active_layer = LayerId::DEFAULT;
}

pub(crate) fn fit_if_non_empty(doc: &mut Document) {
    let b = doc.selection_or_scene_bounds();
    if b.is_valid() {
        let _ = doc.camera.fit_bounds(&b, 16.0 / 9.0);
    }
}

pub(crate) fn finish_open_session(
    doc: &mut Document,
    name: &str,
    decoded: laika_rs::Session,
) -> String {
    reset_root_layer(doc);
    doc.load_session(decoded, LayerId::DEFAULT);
    fit_if_non_empty(doc);
    format!("Opened `{name}` ({} objects)", doc.records.len())
}

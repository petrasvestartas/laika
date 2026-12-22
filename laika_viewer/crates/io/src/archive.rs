//! `.laika` project archive serializer (camera, `CPlane`, layers, display settings, and
//! hex-encoded `laika_proto` payload) plus YAML scene & stage-deck manifest readers.

use crate::laika_pb::{decode_session_pb, encode_session_pb};
use crate::limits::validate_bytes_len;
use laika_viewer_doc::{DisplaySettings, Document, EntityRecord, GizmoSettings, Layer};
use laika_viewer_geometry::{CPlane, OrbitCamera, SnapConfig};
use laika_viewer_model::{Error, InstanceArray, LayerId, MAX_COORD_MM, MAX_COPIES, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Versioned `.laika` project envelope (`format = "laika-viewer-project"`, `version = 1`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LaikaArchive {
    pub format: String,
    pub version: u32,
    pub camera: OrbitCamera,
    pub cplane: CPlane,
    pub snap: SnapConfig,
    #[serde(default)]
    pub gizmo: GizmoSettings,
    pub display: DisplaySettings,
    pub layers: Vec<Layer>,
    pub active_layer: LayerId,
    pub records: Vec<EntityRecord>,
    pub session_pb_hex: String,
    /// Copies of each instance array by record guid; the session holds the geometry once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub instance_arrays: Vec<SavedArray>,
}

/// One instance array of a `.laika` archive.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedArray {
    pub guid: String,
    pub array: InstanceArray,
}

/// The document's instance arrays as archive entries.
pub fn saved_arrays(doc: &Document) -> Vec<SavedArray> {
    let mut out = Vec::new();
    for (id, array) in doc.instance_arrays() {
        if let Some(rec) = doc.record(id) {
            out.push(SavedArray {
                guid: rec.guid.clone(),
                array: array.clone(),
            });
        }
    }
    out
}

/// Serialize `Document` into canonical `.laika` JSON bytes.
pub fn save_laika_archive(doc: &mut Document) -> Result<Vec<u8>> {
    let pb = encode_session_pb(&mut doc.session);
    let archive = LaikaArchive {
        format: "laika-viewer-project".to_owned(),
        version: 1,
        camera: doc.camera.clone(),
        cplane: doc.cplane.clone(),
        snap: doc.snap,
        gizmo: doc.gizmo,
        display: doc.display.clone(),
        layers: doc.layers.clone(),
        active_layer: doc.active_layer,
        records: doc.records.clone(),
        session_pb_hex: encode_hex(&pb),
        instance_arrays: saved_arrays(doc),
    };
    serde_json::to_vec_pretty(&archive)
        .map_err(|e| Error::io(format!(".laika serialize failed: {e}")))
}

/// Whether every value is finite and no larger than `max` in size.
fn all_within(values: &[f64], max: f64) -> bool {
    for value in values {
        if !value.is_finite() || value.abs() > max {
            return false;
        }
    }
    true
}

/// Clamp a saved display value; a NaN or infinite one counts as "not set".
fn clamp_finite(value: Option<f32>, min: f32, max: f32) -> Option<f32> {
    match value {
        Some(number) if number.is_finite() => Some(number.clamp(min, max)),
        _ => None,
    }
}

/// Restore a complete `Document` from `.laika` archive bytes in `O(N)` record time.
pub fn load_laika_archive(bytes: &[u8]) -> Result<Document> {
    validate_bytes_len(bytes.len(), ".laika archive")?;
    let archive: LaikaArchive = serde_json::from_slice(bytes)
        .map_err(|e| Error::io(format!("invalid .laika archive JSON: {e}")))?;
    if archive.format != "laika-viewer-project" || archive.version != 1 {
        return Err(Error::io(format!(
            "unsupported .laika header `{}` v{}",
            archive.format, archive.version
        )));
    }
    let cam = &archive.camera;
    let max_m = MAX_COORD_MM / 1_000.0;
    let target_ok = all_within(&cam.target_m, max_m);
    // A range never contains NaN, so this also refuses a non-finite distance.
    let distance_ok = (1.0e-6..=max_m * 10.0).contains(&cam.distance_m);
    let angles_ok =
        cam.yaw_rad.is_finite() && cam.pitch_rad.is_finite() && cam.fov_y_rad.is_finite();
    let origin_ok = all_within(&archive.cplane.origin_mm, MAX_COORD_MM);
    if !target_ok || !distance_ok || !angles_ok || !origin_ok {
        return Err(Error::non_finite(".laika camera or cplane"));
    }
    let pb = decode_hex(&archive.session_pb_hex)?;
    let session = decode_session_pb(&pb)?;
    let mut doc = Document::new();
    doc.load_session(session, archive.active_layer);
    if !archive.layers.is_empty() {
        doc.layers = archive.layers;
    }
    doc.active_layer = archive.active_layer;
    doc.camera = archive.camera;
    doc.cplane = archive.cplane;
    doc.snap = archive.snap;
    doc.gizmo = archive.gizmo;
    doc.display = archive.display;
    let saved_by_guid: HashMap<&str, &EntityRecord> = archive
        .records
        .iter()
        .map(|s| (s.guid.as_str(), s))
        .collect();
    for rec in &mut doc.records {
        if let Some(saved) = saved_by_guid.get(rec.guid.as_str()) {
            rec.name.clone_from(&saved.name);
            rec.layer = saved.layer;
            rec.visible = saved.visible;
            rec.locked = saved.locked;
            rec.face_color = saved.face_color;
            rec.edge_color = saved.edge_color;
            rec.alpha = clamp_finite(saved.alpha, 0.0, 1.0);
            rec.text.clone_from(&saved.text);
            rec.text_size_pt = clamp_finite(saved.text_size_pt, 6.0, 96.0);
        }
    }
    doc.rebuild_record_index();
    let copies: usize = archive.instance_arrays.iter().map(|s| s.array.len()).sum();
    if copies > MAX_COPIES {
        return Err(Error::out_of_bounds(format!(
            ".laika holds {copies} array copies"
        )));
    }
    for saved in archive.instance_arrays {
        let Some(rec) = doc.record_by_guid(&saved.guid) else {
            let message = format!("array `{}` has no object", saved.guid);
            return Err(Error::io(message));
        };
        let id = rec.id;
        doc.set_instance_array(id, saved.array)?;
    }
    doc.bump_revision();
    Ok(doc)
}

/// YAML scene manifest (`view_local.yaml` / `scene.yaml`) listing geometry asset files.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SceneManifest {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub files: Vec<SceneManifestEntry>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SceneManifestEntry {
    pub file: String,
    #[serde(default)]
    pub layer: Option<String>,
}

pub fn parse_scene_manifest(yaml_text: &str) -> Result<SceneManifest> {
    validate_bytes_len(yaml_text.len(), "scene YAML")?;
    serde_yaml_ng::from_str(yaml_text)
        .map_err(|e| Error::io(format!("invalid scene YAML manifest: {e}")))
}

/// Lightweight summary of a math presentation deck (`examples/stage/<deck>/index.yaml`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StageSlideSummary {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub chapters: Vec<String>,
}

pub fn parse_stage_deck_summary(yaml_text: &str) -> Result<StageSlideSummary> {
    validate_bytes_len(yaml_text.len(), "stage deck YAML")?;
    serde_yaml_ng::from_str(yaml_text)
        .map_err(|e| Error::io(format!("invalid stage deck YAML: {e}")))
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn decode_hex(hex: &str) -> Result<Vec<u8>> {
    let trimmed = hex.trim();
    if !trimmed.len().is_multiple_of(2) {
        return Err(Error::io("hex payload must have even length"));
    }
    validate_bytes_len(trimmed.len() / 2, "decoded hex")?;
    let mut out = Vec::with_capacity(trimmed.len() / 2);
    let bytes = trimmed.as_bytes();
    for pair in bytes.as_chunks::<2>().0 {
        let s = core::str::from_utf8(pair).map_err(|_| Error::io("non-ASCII hex byte"))?;
        let val = u8::from_str_radix(s, 16).map_err(|_| Error::io("invalid hex digit"))?;
        out.push(val);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_rs::BRep;

    #[test]
    fn laika_archive_preserves_camera_layers_and_brep_solids() {
        let mut doc = Document::new();
        let steel = doc.create_layer("Steel", laika_viewer_model::Rgba8::rgb(80, 120, 170), None);
        doc.active_layer = steel;
        doc.add_brep(BRep::create_cylinder(60.0, 420.0), "Pipe_1")
            .unwrap();
        doc.camera.orthographic = true;

        let bytes = save_laika_archive(&mut doc).unwrap();
        let restored = load_laika_archive(&bytes).unwrap();
        assert!(restored.camera.orthographic);
        assert_eq!(restored.records.len(), 1);
        assert_eq!(restored.records[0].name, "Pipe_1");
        assert_eq!(restored.records[0].layer, steel);
    }

    #[test]
    fn laika_archive_round_trips_instance_arrays_and_rejects_bad_copies() {
        use laika_rs::{Geometry, Xform};
        use laika_viewer_model::{CopyRef, Rgba8};
        let mut doc = Document::new();
        let ts: Vec<[f64; 16]> = (0..5)
            .map(|k| Xform::translation(f64::from(k) * 30.0, 0.0, 0.0).m)
            .collect();
        let arr = InstanceArray::new(ts).unwrap();
        let geo = Geometry::BRep(std::rc::Rc::new(BRep::create_box(20.0, 20.0, 20.0)));
        let id = doc
            .add_instance_array(geo, arr, "row", LayerId::DEFAULT)
            .unwrap();
        let c = |index| CopyRef { entity: id, index };
        doc.set_copy_color(c(1), Some(Rgba8::rgb(200, 0, 0)))
            .unwrap();
        doc.set_copy_visible(c(3), false).unwrap();
        let bytes = save_laika_archive(&mut doc).unwrap();
        let back = load_laika_archive(&bytes).unwrap();
        let rid = back.records[0].id;
        assert_eq!(back.instance_array(rid), doc.instance_array(id));
        assert_eq!(back.records[0].kind, laika_viewer_doc::INSTANCE_ARRAY_KIND);
        assert_eq!(back.build_scene_packet().unwrap().0.instances.len(), 6);
        let mut v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        v["instance_arrays"][0]["array"]["transforms"][1][12] = 1.0e300.into();
        let bad = serde_json::to_vec(&v).unwrap();
        assert!(load_laika_archive(&bad).is_err(), "bounded placements");
    }
}

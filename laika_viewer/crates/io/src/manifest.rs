//! YAML / JSON scene manifest loader (`view_floor.yaml`, `view_live.yaml`) and multi-format
//! `Document` open & active-layer import helpers (`.laika`/`.session`, `.pb`, `.json`, Potree 2.0, `.ply`, `.xyz`).

use crate::archive::load_laika_archive;
use crate::driver::is_archive_name;
use crate::laika_pb::{decode_session_json, decode_session_pb};
use crate::limits::validate_bytes_len;
use crate::mesh_cloud::{apply_point_size, cloud_into_session, import_obj_str, import_xyz_str};
use crate::ply::{file_stem_label, import_ply_bytes};
use crate::potree::{PotreeOptions, is_potree2_metadata_path, load_potree2_with};
#[cfg(not(target_arch = "wasm32"))]
use crate::potree_meta::load_potree_named;
use crate::{finish_open_session, fit_if_non_empty, reset_root_layer};
use laika_rs::{Session, Xform};
use laika_viewer_doc::Document;
use laika_viewer_model::{EntityId, Error, LayerId, Result};
use serde::Deserialize;
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Component as C, Path};

const MAX_MANIFEST_BYTES: usize = 4 * 1024 * 1024;
const MAX_MANIFEST_ITEMS: usize = 100_000;

pub struct LoadedScene {
    pub name: String,
    pub session: Session,
    pub items: usize,
    pub grid: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ManifestItem {
    pub file: String,
    pub name: Option<String>,
    pub at: Option<[f64; 3]>,
    pub xform: Option<[f64; 16]>,
    pub point_size: Option<f64>,
}

impl ManifestItem {
    pub fn placement(&self) -> Result<Option<Xform>> {
        if let Some(m) = self.xform {
            if m.iter().any(|v| !v.is_finite()) {
                return Err(Error::non_finite("manifest item xform"));
            }
            if [m[3], m[7], m[11], m[15] - 1.0].iter().any(|&v| v != 0.0) {
                return Err(Error::invalid("manifest item xform must be affine"));
            }
            return Ok(Some(Xform::from_matrix(m)));
        }
        let Some(at) = self.at else { return Ok(None) };
        if at.iter().any(|v| !v.is_finite()) {
            return Err(Error::non_finite("manifest item `at`"));
        }
        let nz = at.iter().any(|&v| v != 0.0);
        Ok(nz.then(|| Xform::translation(at[0], at[1], at[2])))
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct ManifestWire {
    name: Option<String>,
    title: Option<String>,
    grid: Option<bool>,
    items: Vec<ManifestItem>,
    files: Vec<ManifestItem>,
}

pub fn load_manifest_with<F>(yaml_text: &str, label: &str, mut read_item: F) -> Result<LoadedScene>
where
    F: FnMut(&str) -> Result<Vec<u8>>,
{
    if yaml_text.len() > MAX_MANIFEST_BYTES {
        return Err(Error::out_of_bounds(format!("{label} exceeds 4 MiB cap")));
    }
    let wire: ManifestWire = serde_yaml_ng::from_str(yaml_text)
        .map_err(|e| Error::io(format!("{label}: invalid scene manifest: {e}")))?;
    let entries = if !wire.items.is_empty() {
        wire.items
    } else {
        wire.files
    };
    if entries.len() > MAX_MANIFEST_ITEMS {
        return Err(Error::out_of_bounds("manifest exceeds 100,000 items"));
    }
    let name = match wire.name.or(wire.title) {
        Some(text) if !text.is_empty() => text,
        _ => "scene".to_owned(),
    };
    let (mut session, mut count) = (None::<Session>, 0_usize);
    for item in &entries {
        let file = item.file.trim();
        if file.is_empty() {
            continue;
        }
        let (xform, bytes, ps) = (item.placement()?, read_item(file)?, item.point_size);
        let lower = file.to_ascii_lowercase();
        let custom = item.name.as_deref().filter(|s| !s.is_empty());
        let stem = custom.map_or_else(|| file_stem_label(file), str::to_owned);
        let mut part = if is_potree2_metadata_path(file) {
            let c = load_potree2_with(file, &bytes, PotreeOptions::default(), &mut read_item)?;
            cloud_into_session(c, custom, &stem, ps)?
        } else if lower.ends_with(".ply") {
            cloud_into_session(import_ply_bytes(&bytes)?, custom, &stem, ps)?
        } else if lower.ends_with(".xyz") {
            cloud_into_session(import_xyz_str(utf8_str(&bytes)?)?, custom, &stem, ps)?
        } else if lower.ends_with(".json") {
            decode_session_json(utf8_str(&bytes)?)?
        } else {
            decode_session_pb(&bytes)?
        };
        apply_point_size(&mut part, ps);
        if let (Some(xf), Some(root)) = (xform, part.tree.root()) {
            for child in root.borrow().children() {
                let top = child.borrow().name.clone();
                part.set_xform(&top, xf.clone() * part.xform(&top));
            }
        }
        match session.as_mut() {
            None => session = Some(part),
            Some(w) => w
                .graft(&part, None)
                .map_err(|e| Error::io(format!("{file}: {e}")))?,
        }
        count += 1;
    }
    let session = session.ok_or_else(|| Error::io(format!("{label}: empty scene manifest")))?;
    Ok(LoadedScene {
        name,
        session,
        items: count,
        grid: wire.grid,
    })
}

pub fn open_document_bytes(doc: &mut Document, name: &str, bytes: &[u8]) -> Result<String> {
    validate_bytes_len(bytes.len(), name)?;
    let lower = name.to_ascii_lowercase();
    if is_archive_name(&lower) {
        doc.adopt_loaded(load_laika_archive(bytes)?);
        return Ok(format!("Opened `{name}` ({} objects)", doc.records.len()));
    }
    if lower.ends_with(".pb") || lower.ends_with(".pb.gz") || lower.ends_with(".gz") {
        return Ok(finish_open_session(doc, name, decode_session_pb(bytes)?));
    }
    if !is_potree2_metadata_path(name) && lower.ends_with(".json") {
        let decoded = decode_session_json(utf8_str(bytes)?)?;
        return Ok(finish_open_session(doc, name, decoded));
    }
    let (prev_layers, prev_layer) = (doc.layers.clone(), doc.active_layer);
    reset_root_layer(doc);
    doc.load_session(Document::new().session, LayerId::DEFAULT);
    if let Err(err) = import_into_document_bytes(doc, name, bytes) {
        (doc.layers, doc.active_layer) = (prev_layers, prev_layer);
        return Err(err);
    }
    fit_if_non_empty(doc);
    Ok(format!("Opened `{name}` ({} objects)", doc.records.len()))
}

pub fn import_into_document_bytes(
    doc: &mut Document,
    name: &str,
    b: &[u8],
) -> Result<(String, Vec<EntityId>)> {
    validate_bytes_len(b.len(), name)?;
    let (lower, stem) = (name.to_ascii_lowercase(), file_stem_label(name));
    let ids = if lower.ends_with(".pb") || lower.ends_with(".pb.gz") || lower.ends_with(".gz") {
        doc.append_session(decode_session_pb(b)?, doc.active_layer)?
    } else if is_potree2_metadata_path(name) {
        return Err(Error::invalid("Potree metadata.json needs hierarchy.bin"));
    } else if lower.ends_with(".json") {
        doc.append_session(decode_session_json(utf8_str(b)?)?, doc.active_layer)?
    } else if is_archive_name(&lower) {
        doc.append_session(load_laika_archive(b)?.session, doc.active_layer)?
    } else if lower.ends_with(".obj") {
        vec![doc.add_mesh(import_obj_str(utf8_str(b)?)?, &stem)?]
    } else if lower.ends_with(".ply") {
        vec![doc.add_point_cloud(import_ply_bytes(b)?, &stem)?]
    } else if lower.ends_with(".xyz") {
        vec![doc.add_point_cloud(import_xyz_str(utf8_str(b)?)?, &stem)?]
    } else {
        return Err(Error::invalid(format!("unsupported import `{name}`")));
    };
    Ok((format!("Imported `{name}` ({} objects)", ids.len()), ids))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_scene_manifest_path(path: &Path) -> Result<LoadedScene> {
    let yaml =
        std::fs::read_to_string(path).map_err(|e| Error::io(format!("{}: {e}", path.display())))?;
    let base = path.parent().unwrap_or_else(|| Path::new("."));
    load_manifest_with(&yaml, &path.display().to_string(), |rel| {
        let rp = Path::new(rel);
        if rp
            .components()
            .any(|c| matches!(c, C::ParentDir | C::RootDir | C::Prefix(_)))
        {
            return Err(Error::invalid(format!("manifest item `{rel}` escapes dir")));
        }
        let inside = base.join(rp);
        if let Some(parent) = base.parent() {
            let beside = parent.join(rp);
            if beside.exists() && !inside.exists() {
                return read_fs(&beside);
            }
        }
        read_fs(&inside)
    })
}

#[cfg(not(target_arch = "wasm32"))]
pub fn open_document_path(doc: &mut Document, path: &Path) -> Result<String> {
    let name = path.display().to_string();
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".yaml") || lower.ends_with(".yml") {
        let scene = load_scene_manifest_path(path)?;
        if let Some(grid) = scene.grid {
            doc.display.show_grid = grid;
        }
        let _ = finish_open_session(doc, &scene.name, scene.session);
        let n = doc.records.len();
        return Ok(format!("Opened scene `{}` ({n} objects)", scene.name));
    }
    if path.is_dir() || is_potree2_metadata_path(&name) {
        let (cloud, label) = load_potree_named(path)?;
        reset_root_layer(doc);
        doc.load_session(Document::new().session, LayerId::DEFAULT);
        doc.add_point_cloud(cloud, &label)?;
        fit_if_non_empty(doc);
        return Ok(format!("Opened `{name}` ({} objects)", doc.records.len()));
    }
    open_document_bytes(doc, &name, &read_fs(path)?)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn import_into_document_path(
    doc: &mut Document,
    path: &Path,
) -> Result<(String, Vec<EntityId>)> {
    let name = path.display().to_string();
    let lower = name.to_ascii_lowercase();
    if path.is_dir() || is_potree2_metadata_path(&name) {
        let (cloud, label) = load_potree_named(path)?;
        let ids = vec![doc.add_point_cloud(cloud, &label)?];
        return Ok((format!("Imported `{name}` (1 objects)"), ids));
    }
    if lower.ends_with(".yaml") || lower.ends_with(".yml") {
        let scene = load_scene_manifest_path(path)?;
        let ids = doc.append_session(scene.session, doc.active_layer)?;
        let msg = format!("Imported `{}` ({} objects)", scene.name, ids.len());
        return Ok((msg, ids));
    }
    import_into_document_bytes(doc, &name, &read_fs(path)?)
}

#[cfg(not(target_arch = "wasm32"))]
fn read_fs(p: &Path) -> Result<Vec<u8>> {
    std::fs::read(p).map_err(|e| Error::io(format!("cannot read `{}`: {e}", p.display())))
}
fn utf8_str(bytes: &[u8]) -> Result<&str> {
    core::str::from_utf8(bytes).map_err(|e| Error::io(e.to_string()))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    #[test]
    fn loads_native_view_floor_yaml_manifest_and_places_items() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/scenes/view_floor.yaml");
        if p.exists() {
            let mut doc = Document::new();
            let msg = open_document_path(&mut doc, &p).unwrap();
            assert!(msg.contains("vaulted floor") && doc.records.len() > 200);
            assert!(doc.layers.iter().any(|l| l.name.contains("connectors")));
        }
    }
}

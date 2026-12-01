//! YAML / JSON scene manifest loader (`view_floor.yaml`, `view_live.yaml`) resolving
//! `.pb`, `.pb.gz`, and `.json` items with `at` / `xform` placements and `grid` flags,
//! plus multi-format `Document` open & active-layer import helpers.

use crate::archive::load_laika_archive;
use crate::laika_pb::{decode_session_json, decode_session_pb};
use crate::limits::validate_bytes_len;
use crate::mesh_cloud::{import_obj_str, import_xyz_str};
use laika_rs::{Session, Xform};
use laika_viewer_doc::Document;
use laika_viewer_model::{EntityId, Error, LayerId, Result};
use serde::Deserialize;

const MAX_MANIFEST_BYTES: usize = 4 * 1024 * 1024;
const MAX_MANIFEST_ITEMS: usize = 100_000;

/// Assembled scene returned by `load_manifest_with` or `load_scene_manifest_path`.
pub struct LoadedScene {
    pub name: String,
    pub session: Session,
    pub items: usize,
    pub grid: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ManifestItem {
    pub file: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub at: Option<[f64; 3]>,
    #[serde(default)]
    pub xform: Option<[f64; 16]>,
}

impl ManifestItem {
    /// Item placement: 16-number column-major affine `xform`, else non-zero `at` translation.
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
        Ok(at
            .iter()
            .any(|&v| v != 0.0)
            .then(|| Xform::translation(at[0], at[1], at[2])))
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
struct ManifestWire {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    grid: Option<bool>,
    #[serde(default)]
    items: Vec<ManifestItem>,
    #[serde(default)]
    files: Vec<ManifestItem>,
}

/// Parse a YAML/JSON scene manifest and assemble its `Session` via `read_item(file)`.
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
    let name = wire
        .name
        .or(wire.title)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "scene".to_owned());

    let (mut session, mut count) = (None::<Session>, 0_usize);
    for item in &entries {
        let file = item.file.trim();
        if file.is_empty() {
            continue;
        }
        let xform = item.placement()?;
        let bytes = read_item(file)?;
        let mut part = if file.to_ascii_lowercase().ends_with(".json") {
            decode_session_json(utf8_str(&bytes)?)?
        } else {
            decode_session_pb(&bytes)?
        };
        if let Some(xf) = xform
            && let Some(root) = part.tree.root()
        {
            let tops: Vec<String> = root
                .borrow()
                .children()
                .iter()
                .map(|c| c.borrow().name.clone())
                .collect();
            for top in tops {
                part.set_xform(&top, xf.clone() * part.xform(&top));
            }
        }
        match session.as_mut() {
            None => session = Some(part),
            Some(whole) => whole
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

/// Replace `doc` from in-memory file bytes (`.laika`, `.pb`, `.pb.gz`, `.json`, `.obj`, `.xyz`).
pub fn open_document_bytes(doc: &mut Document, name: &str, bytes: &[u8]) -> Result<String> {
    validate_bytes_len(bytes.len(), name)?;
    if name.to_ascii_lowercase().ends_with(".laika") {
        doc.adopt_loaded(load_laika_archive(bytes)?);
        return Ok(format!("Opened `{name}` ({} objects)", doc.records.len()));
    }
    let fresh = Document::new();
    let prev_layer = doc.active_layer;
    doc.load_session(fresh.session, LayerId::DEFAULT);
    doc.active_layer = LayerId::DEFAULT;
    if let Err(err) = import_into_document_bytes(doc, name, bytes) {
        doc.active_layer = prev_layer;
        return Err(err);
    }
    fit_if_non_empty(doc);
    Ok(format!("Opened `{name}` ({} objects)", doc.records.len()))
}

/// Append `.pb`/`.pb.gz`/`.json`/`.obj`/`.xyz`/`.laika` bytes into `doc.active_layer`.
pub fn import_into_document_bytes(
    doc: &mut Document,
    name: &str,
    bytes: &[u8],
) -> Result<(String, Vec<EntityId>)> {
    validate_bytes_len(bytes.len(), name)?;
    let (lower, stem) = (name.to_ascii_lowercase(), file_stem_label(name));
    let created = if lower.ends_with(".pb") || lower.ends_with(".pb.gz") || lower.ends_with(".gz") {
        doc.append_session(decode_session_pb(bytes)?, doc.active_layer)?
    } else if lower.ends_with(".json") {
        doc.append_session(decode_session_json(utf8_str(bytes)?)?, doc.active_layer)?
    } else if lower.ends_with(".laika") {
        doc.append_session(load_laika_archive(bytes)?.session, doc.active_layer)?
    } else if lower.ends_with(".obj") {
        vec![doc.add_mesh(import_obj_str(utf8_str(bytes)?)?, &stem)?]
    } else if lower.ends_with(".xyz") {
        vec![doc.add_point_cloud(import_xyz_str(utf8_str(bytes)?)?, &stem)?]
    } else {
        return Err(Error::invalid(format!("unsupported import `{name}`")));
    };
    Ok((
        format!("Imported `{name}` ({} objects)", created.len()),
        created,
    ))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_scene_manifest_path(path: &std::path::Path) -> Result<LoadedScene> {
    use std::path::{Component, Path};
    let yaml = std::fs::read_to_string(path)
        .map_err(|e| Error::io(format!("cannot read `{}`: {e}", path.display())))?;
    let base = path.parent().unwrap_or_else(|| Path::new("."));
    load_manifest_with(&yaml, &path.display().to_string(), |rel| {
        let rp = Path::new(rel);
        if rp.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        }) {
            return Err(Error::invalid(format!("manifest item `{rel}` escapes dir")));
        }
        let p = base.join(rp);
        let target = if p.exists() {
            p
        } else {
            base.parent()
                .map(|up| up.join(rp))
                .filter(|a| a.exists())
                .unwrap_or(p)
        };
        std::fs::read(&target)
            .map_err(|e| Error::io(format!("cannot read `{}`: {e}", target.display())))
    })
}

#[cfg(not(target_arch = "wasm32"))]
pub fn open_document_path(doc: &mut Document, path: &std::path::Path) -> Result<String> {
    let name = path.display().to_string();
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".yaml") || lower.ends_with(".yml") {
        let scene = load_scene_manifest_path(path)?;
        if let Some(grid) = scene.grid {
            doc.display.show_grid = grid;
        }
        doc.load_session(scene.session, LayerId::DEFAULT);
        fit_if_non_empty(doc);
        return Ok(format!(
            "Opened scene `{}` ({} objects)",
            scene.name,
            doc.records.len()
        ));
    }
    let bytes = std::fs::read(path).map_err(|e| Error::io(format!("cannot read `{name}`: {e}")))?;
    open_document_bytes(doc, &name, &bytes)
}

fn utf8_str(bytes: &[u8]) -> Result<&str> {
    core::str::from_utf8(bytes).map_err(|e| Error::io(e.to_string()))
}

fn fit_if_non_empty(doc: &mut Document) {
    let b = doc.selection_or_scene_bounds();
    if b.is_valid() {
        let _ = doc.camera.fit_bounds(&b, 16.0 / 9.0);
    }
}

fn file_stem_label(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    match base.split('.').next().unwrap_or("") {
        "" => "Imported".to_owned(),
        s => s.to_owned(),
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn loads_native_view_floor_yaml_manifest_and_places_items() {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/scenes/view_floor.yaml");
        if !p.exists() {
            return;
        }
        let mut doc = Document::new();
        assert!(
            open_document_path(&mut doc, &p)
                .unwrap()
                .contains("vaulted floor")
        );
        assert!(doc.records.len() > 200);
        assert!(doc.layers.iter().any(|l| l.name.contains("connectors")));
    }
}

//! Scene URL routing (`?scene=`, short `/laika/view_*` path segments, `?data=`, `?live=1`,
//! `#session=<base64>` Python bridge) and browser YAML/JSON `.pb`/`.pb.gz` manifest loading.

pub use laika_viewer_io::LoadedScene as Scene;
use laika_viewer_io::decode_hash_session;

/// The public bucket scenes come from.
pub const DATA_BASE: &str = "https://pub-61c744ead6ac43928c9a1b0edf594a0f.r2.dev/";

/// The bucket's live scene, opened with `?live=1`.
pub const LIVE_SCENE: &str = "scenes/view_live.yaml";

/// The scene the page opens when its URL names none, served with the page: the vaulted floor.
pub const DEFAULT_SCENE: &str = "scenes/view_floor.yaml";

/// True for a localhost URL.
pub fn is_local_url(url: &str) -> bool {
    url.starts_with("http://localhost:")
        || url.starts_with("http://127.0.0.1:")
        || url.starts_with("http://[::1]:")
}

/// The base a relative path joins, ending in `/`: `?data=`, `off` for this origin, else `DATA_BASE`.
pub fn data_base(data: Option<&str>) -> String {
    let base = match data {
        None => DATA_BASE.to_owned(),
        Some("off") | Some("") => String::new(),
        Some(url) if url.starts_with("https://") || is_local_url(url) => url.to_owned(),
        Some(_) => DATA_BASE.to_owned(),
    };
    if base.is_empty() || base.ends_with('/') {
        base
    } else {
        format!("{base}/")
    }
}

/// A `?scene=` value that stays inside the tree, else `None`.
pub fn safe_scene(scene: Option<String>) -> Option<String> {
    let s = scene?;
    let escapes = s.is_empty()
        || s.starts_with('/')
        || s.contains("//")
        || s.contains(':')
        || s.split('/').any(|seg| seg == "..");
    (!escapes).then_some(s)
}

/// Scene named by a short URL path segment (e.g. `/laika/view_lines` or `/view_floor`),
/// rejecting `.html`, `.`, `..`, `:`, `//`, and bare mount roots (`""`, `"laika"`).
pub fn path_scene(pathname: &str) -> Option<String> {
    if pathname.contains("//") || pathname.split('/').any(|seg| seg == "..") {
        return None;
    }
    let last = pathname.rsplit('/').next()?;
    let safe = !last.is_empty()
        && last != "laika"
        && !last.ends_with(".html")
        && !last.contains(':')
        && !last.contains('.');
    safe.then(|| last.to_owned())
}

/// Route `(manifest_url, item_base)` from `?scene=`, `location.pathname`, `?data=`, and `?live=`.
pub fn route_with_path(
    scene: Option<String>,
    pathname: &str,
    data: Option<&str>,
    live: bool,
) -> (String, String) {
    let base = data_base(data);
    if let Some(name) = safe_scene(scene).or_else(|| path_scene(pathname)) {
        let path = if name.contains('.') {
            name
        } else {
            format!("{name}.yaml")
        };
        let path = if path.contains('/') {
            path
        } else {
            format!("scenes/{path}")
        };
        let manifest = format!("{base}{path}");
        let item_base = if base.is_empty() {
            dir_of(&manifest)
        } else {
            base
        };
        return (manifest, item_base);
    }
    if live {
        return (format!("{DATA_BASE}{LIVE_SCENE}"), DATA_BASE.to_owned());
    }
    (DEFAULT_SCENE.to_owned(), "scenes/".to_owned())
}

/// Shorthand route without `pathname` override.
pub fn route(scene: Option<String>, data: Option<&str>, live: bool) -> (String, String) {
    route_with_path(scene, "", data, live)
}

/// Resolve an item `file` entry against `base` without duplicating relative folder prefixes.
pub fn resolve_item_url(base: &str, file: &str) -> String {
    let trimmed = file.trim_start_matches("./");
    if trimmed.starts_with("https://")
        || is_local_url(trimmed)
        || (!base.is_empty() && !base.contains("://") && trimmed.starts_with(base))
    {
        trimmed.to_owned()
    } else {
        format!("{base}{trimmed}")
    }
}

/// Decode a `#session=<base64_or_url_safe_base64>` hash fragment (`laika_py.viewer`) if present.
pub fn decode_hash(hash: &str) -> Result<Option<Scene>, String> {
    let Some(session) = decode_hash_session(hash).map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    Ok(Some(Scene {
        name: "python-session".to_owned(),
        session,
        items: 1,
        grid: None,
    }))
}

pub(crate) fn dir_of(url: &str) -> String {
    url.rfind('/')
        .map_or_else(String::new, |i| url[..=i].to_owned())
}

/// Extract `(relative_key, resolved_url)` asset entries (including Potree 2.0 companions) from YAML text.
pub fn manifest_asset_urls(yaml_text: &str, base: &str) -> Result<Vec<(String, String)>, String> {
    use serde_yaml_ng::Value;
    let val: Value =
        serde_yaml_ng::from_str(yaml_text).map_err(|e| format!("invalid YAML: {e}"))?;
    let mut out: Vec<(String, String)> = Vec::new();
    for key in ["items", "files"] {
        let Some(seq) = val.get(key).and_then(Value::as_sequence) else {
            continue;
        };
        for entry in seq {
            let Some(raw_file) = entry.get("file").and_then(Value::as_str) else {
                continue;
            };
            let file = raw_file.trim();
            if file.is_empty() {
                continue;
            }
            let mut assets = vec![file.to_owned()];
            assets.extend(laika_viewer_io::companion_urls(file));
            for rel in assets {
                let listed = out.iter().any(|(known, _)| known == &rel);
                if !listed {
                    let url = resolve_item_url(base, &rel);
                    out.push((rel, url));
                }
            }
        }
    }
    Ok(out)
}

#[cfg(target_arch = "wasm32")]
pub async fn fetch_all(urls: &[String]) -> Result<Vec<Vec<u8>>, String> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;
    let win = web_sys::window().ok_or("no window")?;
    let pending: Vec<(&str, js_sys::Promise)> = urls
        .iter()
        .map(|u| (u.as_str(), win.fetch_with_str(u)))
        .collect();
    let mut bodies = Vec::with_capacity(pending.len());
    for (url, prom) in pending {
        let reply = JsFuture::from(prom)
            .await
            .map_err(|e| format!("{url}: {e:?}"))?;
        let resp: web_sys::Response = reply.dyn_into().map_err(|_| format!("{url}: bad reply"))?;
        if !resp.ok() {
            return Err(format!("{url}: HTTP {}", resp.status()));
        }
        let ab = resp.array_buffer().map_err(|e| format!("{url}: {e:?}"))?;
        bodies.push((url, ab));
    }
    let mut out = Vec::with_capacity(bodies.len());
    for (url, ab) in bodies {
        let buf = JsFuture::from(ab)
            .await
            .map_err(|e| format!("{url}: {e:?}"))?;
        out.push(js_sys::Uint8Array::new(&buf).to_vec());
    }
    Ok(out)
}

#[cfg(target_arch = "wasm32")]
pub async fn fetch_bytes(url: &str) -> Result<Vec<u8>, String> {
    fetch_all(&[url.to_owned()])
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| format!("{url}: empty batch"))
}

#[cfg(target_arch = "wasm32")]
pub async fn load(manifest: &str, base: &str) -> Result<Scene, String> {
    use std::collections::BTreeMap;
    let text =
        String::from_utf8(fetch_bytes(manifest).await?).map_err(|e| format!("{manifest}: {e}"))?;
    let pairs = manifest_asset_urls(&text, base).map_err(|e| format!("{manifest}: {e}"))?;
    let urls: Vec<String> = pairs.iter().map(|(_, u)| u.clone()).collect();
    let bodies = fetch_all(&urls).await?;
    let mut payloads: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for ((key, _), body) in pairs.into_iter().zip(bodies) {
        payloads.insert(key, body);
    }
    let scene = laika_viewer_io::load_manifest_with(&text, manifest, |file| {
        let Some(body) = payloads.remove(file) else {
            return Err(laika_viewer_model::Error::not_found(file));
        };
        Ok(body)
    });
    scene.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_viewer_geometry::laika_rs::{BRep, Session};
    use laika_viewer_io::{encode_base64, encode_session_pb};

    #[test]
    fn short_path_routing_and_hash_session_bridge_obey_safety_invariants() {
        assert_eq!(
            path_scene("/laika/view_lines").as_deref(),
            Some("view_lines")
        );
        assert_eq!(path_scene("/view_floor").as_deref(), Some("view_floor"));
        for bad in [
            "/",
            "/laika/",
            "/laika",
            "/laika/index.html",
            "/laika/..",
            "/a//b",
            "/x:y",
            "/.env",
        ] {
            assert_eq!(path_scene(bad), None, "must reject `{bad}`");
        }
        assert_eq!(safe_scene(Some("../x".into())), None);
        assert_eq!(
            route_with_path(None, "/laika/view_lines", None, false),
            (
                format!("{DATA_BASE}scenes/view_lines.yaml"),
                DATA_BASE.to_owned()
            )
        );
        assert_eq!(
            route_with_path(Some("view_floor".into()), "/", Some("off"), false),
            ("scenes/view_floor.yaml".to_owned(), "scenes/".to_owned())
        );

        let mut s = Session::new("py_bridge");
        s.add_brep(BRep::create_box(80.0, 90.0, 120.0), None);
        let hash = format!("#session={}", encode_base64(&encode_session_pb(&mut s)));
        let loaded = decode_hash(&hash).unwrap().unwrap();
        assert_eq!(loaded.session.order().len(), 1);
    }
}

//! Opening a scene the way the Session Viewer did: the YAML or JSON manifest a URL names (`?scene=` under `?data=` or the
//! public bucket, the bucket's live scene with `?live=1`), else the vaulted floor served with the page; its `.pb` files
//! fetched and joined into one session, each placed by its `at` or `xform`.

use laika_rs::session::Session;
use laika_rs::xform::Xform;
use laika_viewer_io::decode_session_pb;
use serde_yaml_ng::Value;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

/// The public bucket scenes come from.
pub const DATA_BASE: &str = "https://pub-dfd304db921140a09a9ad44c30e0aceb.r2.dev/";

/// The bucket's live scene, opened with `?live=1`.
pub const LIVE_SCENE: &str = "scenes/view_live.yaml";

/// The scene the page opens when its URL names none, served with the page: the vaulted floor.
pub const DEFAULT_SCENE: &str = "scenes/view_floor.yaml";

/// A scene read: its name, the session its files make, how many files it has, and whether it shows the grid.
pub struct Scene {
    pub name: String,
    pub session: Session,
    pub items: usize,
    pub grid: Option<bool>,
}

/// True for a URL on this machine.
fn is_local_url(url: &str) -> bool {
    url.starts_with("http://localhost:")
        || url.starts_with("http://127.0.0.1:")
        || url.starts_with("http://[::1]:")
}

/// The base a relative path joins, ending in a slash: `?data=` when it is https or local, else the bucket; none for `off`.
fn data_base(data: Option<&str>) -> String {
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

/// A `?scene=` value that stays inside the tree, else none.
fn safe_scene(scene: Option<String>) -> Option<String> {
    let scene = scene?;
    let escapes = scene.is_empty()
        || scene.starts_with('/')
        || scene.contains("//")
        || scene.contains(':')
        || scene.split('/').any(|segment| segment == "..");
    (!escapes).then_some(scene)
}

/// The manifest to open and the base its files are under: `?scene=` (`scenes/<name>.yaml`) under the data base, the bucket's
/// live scene with `?live=1`, else the vaulted floor served with the page.
pub fn route(scene: Option<String>, data: Option<&str>, live: bool) -> (String, String) {
    let base = data_base(data);
    if let Some(scene) = safe_scene(scene) {
        let path = if scene.contains('.') {
            scene
        } else {
            format!("{scene}.yaml")
        };
        let path = if path.contains('/') {
            path
        } else {
            format!("scenes/{path}")
        };
        return (format!("{base}{path}"), base);
    }
    if live {
        return (format!("{DATA_BASE}{LIVE_SCENE}"), DATA_BASE.to_owned());
    }
    (DEFAULT_SCENE.to_owned(), "scenes/".to_owned())
}

/// The bytes at url; an error names the URL and the HTTP status.
async fn fetch(url: &str) -> Result<Vec<u8>, String> {
    let window = web_sys::window().ok_or("no window")?;
    let reply = JsFuture::from(window.fetch_with_str(url))
        .await
        .map_err(|e| format!("{url}: {e:?}"))?;
    let reply: web_sys::Response = reply
        .dyn_into()
        .map_err(|_| format!("{url}: not a response"))?;
    if !reply.ok() {
        return Err(format!("{url}: HTTP {}", reply.status()));
    }
    let buffer = JsFuture::from(reply.array_buffer().map_err(|e| format!("{url}: {e:?}"))?)
        .await
        .map_err(|e| format!("{url}: {e:?}"))?;
    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}

/// The bytes unpacked when they are gzip (a file stored compressed, read from a server that does not say so), else as they are.
fn unpacked(bytes: Vec<u8>, url: &str) -> Result<Vec<u8>, String> {
    if !bytes.starts_with(&[0x1f, 0x8b]) {
        return Ok(bytes);
    }
    let mut out = Vec::new();
    std::io::Read::read_to_end(
        &mut flate2::read::GzDecoder::new(bytes.as_slice()),
        &mut out,
    )
    .map_err(|e| format!("{url}: {e}"))?;
    Ok(out)
}

/// Numbers of a YAML sequence, none when it is not one of exactly `count` numbers.
fn numbers(value: Option<&Value>, count: usize) -> Option<Vec<f64>> {
    let list = value?.as_sequence()?;
    let numbers: Vec<f64> = list.iter().filter_map(Value::as_f64).collect();
    (numbers.len() == count && list.len() == count).then_some(numbers)
}

/// The placement of an item: its 16-number column-major `xform`, else its `at` translation, else none.
fn placement(item: &Value) -> Option<Xform> {
    if let Some(m) = numbers(item.get("xform"), 16) {
        let mut matrix = [0.0; 16];
        matrix.copy_from_slice(&m);
        return Some(Xform::from_matrix(matrix));
    }
    let at = numbers(item.get("at"), 3)?;
    (at.iter().any(|v| *v != 0.0)).then(|| Xform::translation(at[0], at[1], at[2]))
}

/// The scene the manifest at url names, its files under base.
pub async fn load(manifest: &str, base: &str) -> Result<Scene, String> {
    let text = String::from_utf8(fetch(manifest).await?).map_err(|e| format!("{manifest}: {e}"))?;
    let value: Value = serde_yaml_ng::from_str(&text)
        .map_err(|e| format!("{manifest}: not a YAML or JSON scene: {e}"))?;
    let name = value
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("scene")
        .to_owned();
    let grid = value.get("grid").and_then(Value::as_bool);
    let items = value
        .get("items")
        .and_then(Value::as_sequence)
        .cloned()
        .unwrap_or_default();

    let mut session: Option<Session> = None;
    let mut read = 0;
    for item in &items {
        let Some(file) = item.get("file").and_then(Value::as_str) else {
            continue;
        };
        let url = if file.starts_with("https://") || is_local_url(file) {
            file.to_owned()
        } else {
            format!("{base}{file}")
        };
        let mut part = decode_session_pb(&unpacked(fetch(&url).await?, &url)?)
            .map_err(|e| format!("{url}: {e}"))?;

        // the item placed by its own transform on every top node of its session
        if let Some(xform) = placement(item)
            && let Some(root) = part.tree.root()
        {
            let tops: Vec<String> = root
                .borrow()
                .children()
                .iter()
                .map(|child| child.borrow().name.clone())
                .collect();
            for top in tops {
                let placed = xform.clone() * part.xform(&top);
                part.set_xform(&top, placed);
            }
        }

        match session.as_mut() {
            None => session = Some(part),
            Some(whole) => whole
                .graft(&part, None)
                .map_err(|e| format!("{url}: {e}"))?,
        }
        read += 1;
    }

    let session = session.ok_or_else(|| format!("{manifest}: no file to open"))?;
    Ok(Scene {
        name,
        session,
        items: read,
        grid,
    })
}

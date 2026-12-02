//! Live scene polling (`?live=1` or `?live=<manifest_url>`, `?poll=<sec>` default `5` s)
//! tracking HTTP `ETag`, `Last-Modified`, and 64-bit FNV-1a byte hashes so republished
//! `.yaml` + `.pb`/`.pb.gz`/Potree scenes hot-swap geometry while preserving camera and display!

use crate::scene::{DATA_BASE, LIVE_SCENE, data_base, dir_of, is_local_url, safe_scene};
use std::collections::BTreeMap;

/// Default network check interval in seconds (`Session Viewer` parity).
pub const DEFAULT_POLL_SECS: f64 = 5.0;

/// 64-bit FNV-1a offset basis and prime (Fowler–Noll–Vo specification).
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Deterministic 64-bit FNV-1a hash of a byte slice.
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(FNV_PRIME);
    }
    h
}

/// Parsed live-polling configuration from URL query parameters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveConfig {
    pub manifest_url: String,
    pub base: String,
    pub poll_ms: i32,
}

impl LiveConfig {
    /// Parse `?live=1|<url>`, `?poll=<sec>` (clamped `[1, 3600]`, default `5` s), and `?data=`.
    pub fn parse(live: Option<&str>, poll: Option<&str>, data: Option<&str>) -> Option<Self> {
        let raw = live?.trim();
        if raw.is_empty()
            || raw == "0"
            || raw.eq_ignore_ascii_case("off")
            || raw.eq_ignore_ascii_case("false")
        {
            return None;
        }
        let secs = poll
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|s| s.is_finite())
            .map(|s| s.clamp(1.0, 3_600.0))
            .unwrap_or(DEFAULT_POLL_SECS);
        let poll_ms = (secs * 1_000.0).round() as i32;
        let bucket = data_base(data);
        let (manifest_url, base) =
            if raw == "1" || raw.eq_ignore_ascii_case("on") || raw.eq_ignore_ascii_case("true") {
                let root = if bucket.is_empty() {
                    DATA_BASE.to_owned()
                } else {
                    bucket
                };
                (format!("{root}{LIVE_SCENE}"), root)
            } else if raw.starts_with("https://") || is_local_url(raw) {
                let b = if !bucket.is_empty() && raw.starts_with(&bucket) {
                    bucket
                } else {
                    dir_of(raw)
                };
                (raw.to_owned(), b)
            } else {
                let rel = safe_scene(Some(raw.to_owned()))?;
                let path = if rel.contains('.') {
                    rel
                } else {
                    format!("{rel}.yaml")
                };
                let url = format!("{bucket}{path}");
                let b = if bucket.is_empty() {
                    dir_of(&url)
                } else {
                    bucket
                };
                (url, b)
            };
        Some(Self {
            manifest_url,
            base,
            poll_ms,
        })
    }
}

#[derive(Clone, Debug, Default)]
struct EntryValidator {
    etag: Option<String>,
    last_modified: Option<String>,
    fnv1a: u64,
}

/// Per-URL HTTP validator (`ETag`, `Last-Modified`) and byte FNV-1a tracker.
#[derive(Clone, Debug, Default)]
pub struct Revisions {
    entries: BTreeMap<String, EntryValidator>,
}

impl Revisions {
    pub fn validators(&self, url: &str) -> (Option<&str>, Option<&str>) {
        self.entries.get(url).map_or((None, None), |e| {
            (e.etag.as_deref(), e.last_modified.as_deref())
        })
    }

    pub fn record_changed(
        &mut self,
        url: &str,
        etag: Option<String>,
        last_modified: Option<String>,
        bytes: &[u8],
    ) -> bool {
        let hash = fnv1a_64(bytes);
        let prev = self.entries.insert(
            url.to_owned(),
            EntryValidator {
                etag,
                last_modified,
                fnv1a: hash,
            },
        );
        prev.map(|p| p.fnv1a) != Some(hash)
    }
}

#[cfg(target_arch = "wasm32")]
pub fn spawn_poller<F>(cfg: LiveConfig, primed: bool, on_scene: F)
where
    F: Fn(crate::scene::Scene) + 'static,
{
    wasm_bindgen_futures::spawn_local(async move {
        let mut revs = Revisions::default();
        let mut cached: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        let mut first_pass = primed;
        loop {
            sleep_ms(cfg.poll_ms).await;
            if let Some(scene) = poll_once(&cfg, &mut revs, &mut cached, first_pass).await {
                on_scene(scene);
            }
            first_pass = false;
        }
    });
}

#[cfg(target_arch = "wasm32")]
async fn poll_once(
    cfg: &LiveConfig,
    revs: &mut Revisions,
    cached: &mut BTreeMap<String, Vec<u8>>,
    seed_only: bool,
) -> Option<crate::scene::Scene> {
    use serde_yaml_ng::Value;
    let mut any_changed = match fetch_checked(&cfg.manifest_url, revs).await? {
        Some(b) => {
            cached.insert(cfg.manifest_url.clone(), b);
            true
        }
        None => false,
    };
    let manifest_bytes = cached.get(&cfg.manifest_url)?.clone();
    let text = core::str::from_utf8(&manifest_bytes).ok()?;
    let val: Value = serde_yaml_ng::from_str(text).ok()?;
    let mut item_urls = Vec::new();
    for key in ["items", "files"] {
        if let Some(seq) = val.get(key).and_then(Value::as_sequence) {
            for entry in seq {
                if let Some(f) = entry.get("file").and_then(Value::as_str).map(str::trim)
                    && !f.is_empty()
                {
                    let mut paths = vec![f.to_owned()];
                    if let Some((h, o)) = laika_viewer_io::potree2_sibling_paths(f) {
                        paths.extend([h, o]);
                    }
                    for rel in paths {
                        let url = crate::scene::resolve_item_url(&cfg.base, &rel);
                        if let Some(b) = fetch_checked(&url, revs).await? {
                            cached.insert(url.clone(), b);
                            any_changed = true;
                        }
                        item_urls.push((rel, url));
                    }
                }
            }
        }
    }
    if !any_changed || seed_only {
        return None;
    }
    laika_viewer_io::load_manifest_with(text, &cfg.manifest_url, |f| {
        let url = item_urls
            .iter()
            .find(|(k, _)| k == f)
            .map(|(_, u)| u.as_str())
            .unwrap_or(f);
        cached
            .get(url)
            .cloned()
            .ok_or_else(|| laika_viewer_model::Error::not_found(url))
    })
    .ok()
}

#[cfg(target_arch = "wasm32")]
async fn fetch_checked(url: &str, revs: &mut Revisions) -> Option<Option<Vec<u8>>> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;
    let win = web_sys::window()?;
    let init = web_sys::RequestInit::new();
    init.set_cache(web_sys::RequestCache::NoCache);
    let headers = web_sys::Headers::new().ok()?;
    let (etag, last_mod) = revs.validators(url);
    if let Some(tag) = etag {
        let _ = headers.set("If-None-Match", tag);
    }
    if let Some(lm) = last_mod {
        let _ = headers.set("If-Modified-Since", lm);
    }
    init.set_headers(&headers);
    let req = web_sys::Request::new_with_str_and_init(url, &init).ok()?;
    let resp: web_sys::Response = JsFuture::from(win.fetch_with_request(&req))
        .await
        .ok()?
        .dyn_into()
        .ok()?;
    if resp.status() == 304 {
        return Some(None);
    }
    if !resp.ok() {
        return None;
    }
    let new_etag = resp.headers().get("etag").ok().flatten();
    let new_lm = resp.headers().get("last-modified").ok().flatten();
    let buf = JsFuture::from(resp.array_buffer().ok()?).await.ok()?;
    let bytes = js_sys::Uint8Array::new(&buf).to_vec();
    Some(
        revs.record_changed(url, new_etag, new_lm, &bytes)
            .then_some(bytes),
    )
}

#[cfg(target_arch = "wasm32")]
async fn sleep_ms(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        if let Some(win) = web_sys::window() {
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_config_and_fnv1a_validators_detect_republished_bytes() {
        assert_eq!(fnv1a_64(b""), FNV_OFFSET_BASIS);
        let cfg = LiveConfig::parse(Some("1"), Some("2.5"), None).unwrap();
        assert_eq!(cfg.manifest_url, format!("{DATA_BASE}{LIVE_SCENE}"));
        assert_eq!(cfg.poll_ms, 2_500);
        assert!(LiveConfig::parse(Some("off"), None, None).is_none());

        let mut revs = Revisions::default();
        assert!(revs.record_changed("u", Some("\"v1\"".into()), None, b"abc"));
        assert!(!revs.record_changed("u", Some("\"v2\"".into()), Some("Tue".into()), b"abc"));
        assert_eq!(revs.validators("u"), (Some("\"v2\""), Some("Tue")));
        assert!(revs.record_changed("u", Some("\"v3\"".into()), None, b"def"));
    }
}

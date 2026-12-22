//! Browser URL query-parameter, Session Viewer command compatibility (`?style=`, `?arctic=`,
//! `?shadows=`, `?lit=`, `?outlines=`, `?outline=`, `?edl=`, `?point_size=`, `?ortho=`,
//! `?opacity=`, `?chrome=0`, `?cmd=...`), and `postMessage` reload listener.

/// The page's `#canvas`; each `?` returns `None` when a lookup step fails.
#[cfg(target_arch = "wasm32")]
pub(crate) fn canvas_element() -> Option<web_sys::Element> {
    let dom = web_sys::window()?.document()?;
    dom.get_element_by_id("canvas")
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use laika_viewer_doc::Document;
    use laika_viewer_engine::{run_by_id, run_command_line};
    use serde_json::json;
    use std::cell::RefCell;
    use wasm_bindgen::{JsCast, JsValue, closure::Closure};

    type MsgClosure = Closure<dyn FnMut(web_sys::MessageEvent)>;

    thread_local! {
        static MSG_LISTENER: RefCell<Option<MsgClosure>> = const { RefCell::new(None) };
    }

    pub fn window_aspect(window: &web_sys::Window) -> f64 {
        let w = window
            .inner_width()
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(16.0);
        let h = window
            .inner_height()
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(9.0);
        (w / h.max(1.0)).max(0.1)
    }

    /// Read `data[key]` from a JavaScript object, `None` unless it holds a string.
    fn string_field(data: &JsValue, key: &str) -> Option<String> {
        let value = js_sys::Reflect::get(data, &JsValue::from_str(key)).ok()?;
        value.as_string()
    }

    /// Install same-origin / `window.parent` `message` listener for live scene reload requests.
    pub fn install_message_listener<F>(window: &web_sys::Window, on_reload: F)
    where
        F: Fn(Option<String>) + 'static,
    {
        let cb =
            Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |ev: web_sys::MessageEvent| {
                let Some(win) = web_sys::window() else { return };
                let same_origin = win.location().origin().ok().as_deref() == Some(&ev.origin());
                let mut from_parent = false;
                if let (Ok(Some(parent)), Some(source)) = (win.parent(), ev.source()) {
                    from_parent = JsValue::from(parent) == JsValue::from(source);
                }
                if !same_origin && !from_parent {
                    return;
                }
                let data = ev.data();
                if !data.is_object() {
                    return;
                }
                let kind = string_field(&data, "type");
                if matches!(
                    kind.as_deref(),
                    Some("laika-viewer:reload-scene" | "session-viewer:reload-scene")
                ) {
                    let scene = string_field(&data, "scene");
                    on_reload(scene.filter(|s| !s.trim().is_empty()));
                }
            });
        let _ = window.add_event_listener_with_callback("message", cb.as_ref().unchecked_ref());
        MSG_LISTENER.with(|slot| *slot.borrow_mut() = Some(cb));
    }

    pub fn apply_url_params(doc: &mut Document, search: &str) -> bool {
        apply_url_options(doc, search, true)
    }

    pub fn apply_url_options(doc: &mut Document, search: &str, run_cmds: bool) -> bool {
        let mut chrome = true;
        let Ok(params) = web_sys::UrlSearchParams::new_with_str(search) else {
            return chrome;
        };
        let on =
            |v: &str| v == "1" || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("on");
        if let Some(v) = params.get("style") {
            let _ = run_by_id(doc, "view.display_mode", &json!({ "style": v }));
        }
        if let Some(v) = params.get("arctic") {
            let _ = run_by_id(doc, "view.arctic", &json!({ "enabled": on(&v) }));
        }
        if let Some(v) = params.get("shadows") {
            let _ = run_by_id(doc, "view.shadows", &json!({ "enabled": on(&v) }));
        }
        if let Some(v) = params.get("lit").or_else(|| params.get("lighting")) {
            let _ = run_by_id(doc, "view.lighting", &json!({ "enabled": on(&v) }));
        }
        if let Some(v) = params.get("outlines") {
            let _ = run_by_id(doc, "view.outline", &json!({ "enabled": on(&v) }));
        }
        if params.get("ortho").is_some_and(|v| on(&v)) {
            let _ = run_by_id(doc, "view.projection", &json!({ "orthographic": true }));
        }
        if let Some(v) = params.get("opacity").and_then(|v| v.parse::<f64>().ok()) {
            let _ = run_by_id(doc, "view.opacity", &json!({ "opacity": v }));
        }
        if let Some(v) = params.get("outline").and_then(|v| v.parse::<f32>().ok()) {
            doc.display.outline_px = v.max(0.0);
            if v > 0.0 && params.get("outlines").is_none() {
                doc.display.outlines = true;
            }
        }
        if let Some(s) = params.get("edl").filter(|s| !s.trim().is_empty()) {
            if let Ok(v) = s.parse::<f64>() {
                if v.is_finite() {
                    let _ = run_by_id(doc, "view.edl", &json!({ "strength": v }));
                }
            } else {
                let _ = run_by_id(doc, "view.edl", &json!({ "strength": s }));
            }
        }
        let point_size = params.get("point_size").or_else(|| params.get("cloud"));
        if let Some(text) = point_size
            && let Ok(size) = text.parse::<f64>()
            && size.is_finite()
        {
            let _ = run_by_id(doc, "view.point_size", &json!({ "size": size }));
        }
        if params.get("nogrid").is_some() {
            doc.display.show_grid = false;
        }
        if params.get("chrome").is_some_and(|v| !on(&v)) {
            chrome = false;
        }
        if params.get("ground").is_some_and(|v| !on(&v)) {
            doc.display.ground_shadow = false;
        }
        for val in params.get_all("cmd").iter().filter_map(|v| v.as_string()) {
            for part in val.split(';') {
                let line = part.trim();
                if line.is_empty() {
                    continue;
                }
                if line.eq_ignore_ascii_case("layers off") {
                    chrome = false;
                } else if run_cmds {
                    chrome &= run_session_viewer_command(doc, line);
                }
            }
        }
        chrome
    }

    pub fn apply_boot_scene(
        doc: &mut Document,
        res: Result<crate::scene::Scene, String>,
        search: &str,
        window: &web_sys::Window,
        allow_demo: bool,
    ) -> bool {
        let opened = match res {
            Ok(sc) => {
                if let Some(grid) = sc.grid {
                    doc.display.show_grid = grid;
                }
                doc.load_session(sc.session, laika_viewer_model::LayerId::DEFAULT);
                web_sys::console::log_1(&format!("scene '{}': {} items", sc.name, sc.items).into());
                true
            }
            Err(err) => {
                web_sys::console::warn_1(&format!("no scene opened: {err}").into());
                if allow_demo {
                    let _ = run_by_id(doc, "doc.demo_scene", &json!({}));
                }
                false
            }
        };
        let _ = apply_url_options(doc, search, true);
        if opened {
            let bounds = doc.selection_or_scene_bounds();
            let _ = doc.camera.fit_bounds(&bounds, window_aspect(window));
        }
        opened
    }

    pub async fn fetch_reload_scene(
        win: &web_sys::Window,
        url: Option<String>,
    ) -> Result<crate::scene::Scene, String> {
        let loc = win.location();
        let search = loc.search().unwrap_or_default();
        let params = web_sys::UrlSearchParams::new_with_str(&search).ok();
        let data = params.as_ref().and_then(|p| p.get("data"));
        match url.filter(|s| !s.trim().is_empty()) {
            Some(u) if u.starts_with("https://") || crate::scene::is_local_url(&u) => {
                crate::scene::load(&u, &crate::scene::dir_of(&u)).await
            }
            Some(name) => {
                let (m, b) = crate::scene::route_with_path(Some(name), "", data.as_deref(), false);
                crate::scene::load(&m, &b).await
            }
            None => match crate::scene::decode_hash(&loc.hash().unwrap_or_default()) {
                Ok(Some(s)) => Ok(s),
                _ => {
                    let sq = params.as_ref().and_then(|p| p.get("scene"));
                    let path = loc.pathname().unwrap_or_default();
                    let (m, b) = crate::scene::route_with_path(sq, &path, data.as_deref(), false);
                    crate::scene::load(&m, &b).await
                }
            },
        }
    }

    /// Publish the object count; `index.html` turns its loading ring until `data-laika-ready` is set.
    pub fn set_canvas_attrs(objects: usize, ready: bool) {
        if let Some(el) = super::canvas_element() {
            let _ = el.set_attribute("data-laika-objects", &objects.to_string());
            let _ = if ready {
                el.set_attribute("data-laika-ready", "1")
            } else {
                el.remove_attribute("data-laika-ready")
            };
        }
    }

    fn run_session_viewer_command(doc: &mut Document, line: &str) -> bool {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("layers off") {
            return false;
        }
        if trimmed.eq_ignore_ascii_case("view bottom") {
            let _ = run_by_id(doc, "view.standard", &json!({ "preset": "top" }));
            doc.camera.yaw_rad = -core::f64::consts::FRAC_PI_2;
            doc.camera.pitch_rad = -1.560;
            return true;
        }
        let _ = run_command_line(doc, trimmed);
        true
    }
}

#[cfg(target_arch = "wasm32")]
pub use wasm::{
    apply_boot_scene, apply_url_options, apply_url_params, fetch_reload_scene,
    install_message_listener, set_canvas_attrs, window_aspect,
};

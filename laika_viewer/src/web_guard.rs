//! Keeps the page honest when the graphics chip fails: phones start on the plain GPU path, a lost
//! device reloads the page once, and every failure shows a message instead of a black canvas.

use crate::url_params::canvas_element;
use crate::web_app::with_app;
use laika_viewer_render::GpuPath;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

/// `sessionStorage` key; it lives as long as the browser tab and holds `plain` after a failure.
const PATH_KEY: &str = "laika-gpu";

const NO_WEBGPU: &str = "This browser cannot show the 3D view, because it has no WebGPU. \
    Update the browser, or open this page in a recent Chrome, Edge or Safari.";
const DEVICE_LOST: &str = "The graphics chip stopped, so the 3D view is gone. \
    Reload the page to continue.";

/// Show `text` in place of the 3D view; the first failure stays, later ones only follow from it.
pub(crate) fn show_failure(text: &str) {
    let Some(canvas) = canvas_element() else {
        return;
    };
    if canvas.has_attribute("data-laika-error") {
        return;
    }
    let _ = canvas.set_attribute("data-laika-error", text);
    let page = web_sys::window().and_then(|window| window.document());
    let label = page.and_then(|page| page.get_element_by_id("viewer-failure-text"));
    if let Some(label) = label {
        label.set_text_content(Some(text));
    }
}

/// Choose the GPU path: `?gpu=plain` or `?gpu=full` decides; otherwise phones, and tabs whose
/// graphics chip failed before, take the plain path.
pub(crate) fn choose_gpu_path(window: &web_sys::Window, asked: Option<&str>) {
    let plain = match asked {
        Some("plain") => true,
        Some("full") => false,
        _ => is_touch_device(window) || failed_before(window),
    };
    let path = if plain { GpuPath::Plain } else { GpuPath::Full };
    path.choose();
}

/// Whether the main pointer is a finger. The browser's name is no help: a large phone asks for
/// desktop pages under a desktop name.
fn is_touch_device(window: &web_sys::Window) -> bool {
    match window.match_media("(pointer: coarse)") {
        Ok(Some(query)) => query.matches(),
        _ => false,
    }
}

fn failed_before(window: &web_sys::Window) -> bool {
    let Ok(Some(storage)) = window.session_storage() else {
        return false;
    };
    matches!(storage.get_item(PATH_KEY), Ok(Some(value)) if value == "plain")
}

/// Fail early when no WebGPU adapter answers: the WebGL fallback cannot run the shaders.
pub(crate) async fn require_webgpu(window: &web_sys::Window) -> Result<(), JsValue> {
    if has_adapter(window).await {
        return Ok(());
    }
    Err(JsValue::from_str(NO_WEBGPU))
}

async fn has_adapter(window: &web_sys::Window) -> bool {
    let navigator = window.navigator();
    let Ok(gpu) = js_sys::Reflect::get(&navigator, &JsValue::from_str("gpu")) else {
        return false;
    };
    if !gpu.is_object() {
        return false;
    }
    let Ok(request) = js_sys::Reflect::get(&gpu, &JsValue::from_str("requestAdapter")) else {
        return false;
    };
    let Ok(request) = request.dyn_into::<js_sys::Function>() else {
        return false;
    };
    let Ok(promise) = request.call0(&gpu) else {
        return false;
    };
    let adapter = JsFuture::from(js_sys::Promise::from(promise)).await;
    matches!(adapter, Ok(adapter) if adapter.is_object())
}

/// Call `recover` when the browser takes the graphics device away.
pub(crate) fn watch_device(device: &wgpu::Device) {
    device.set_device_lost_callback(|reason, message| {
        log::error!("graphics device lost ({reason:?}): {message}");
        recover();
    });
}

/// Reload once on the plain path. A second loss, or a scene with edits a reload would lose, shows
/// the message and leaves the choice to the user.
fn recover() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let edited = with_app(|app| app.doc.can_undo()).unwrap_or(true);
    let can_retry = !edited && GpuPath::current() == GpuPath::Full;
    if can_retry && remember_failure(&window) && window.location().reload().is_ok() {
        return;
    }
    show_failure(DEVICE_LOST);
}

/// `false` when the tab cannot store it: reloading would then repeat the failure for ever.
fn remember_failure(window: &web_sys::Window) -> bool {
    let Ok(Some(storage)) = window.session_storage() else {
        return false;
    };
    storage.set_item(PATH_KEY, "plain").is_ok()
}

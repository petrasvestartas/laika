//! Browser WebGPU runtime (`#[wasm_bindgen(start)]`) mounting `LaikaWorkbench` on `#canvas`
//! with concurrent scene preloading, live hot-swap, and JSON command bridges.

use crate::stage_host::StageHost;
use crate::url_params::{
    apply_boot_scene, apply_url_options, fetch_reload_scene, install_message_listener,
    set_canvas_attrs,
};
use laika_viewer_doc::Document;
use laika_viewer_ui_egui::LaikaWorkbench;
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

thread_local! {
    static RUNNER: RefCell<Option<eframe::WebRunner>> = const { RefCell::new(None) };
    static EGUI_CTX: RefCell<Option<eframe::egui::Context>> = const { RefCell::new(None) };
    static RELOAD_GEN: Cell<u64> = const { Cell::new(0) };
}

#[derive(Default)]
struct BootState {
    shell_mounted: bool,
    early_scene: Option<Result<crate::scene::Scene, String>>,
}

#[wasm_bindgen(start)]
pub fn run_web() -> Result<(), JsValue> {
    let _ = eframe::WebLogger::init(log::LevelFilter::Info);
    wasm_bindgen_futures::spawn_local(async {
        if let Err(err) = start_on_canvas().await
            && let Some(el) = web_sys::window()
                .and_then(|w| w.document())
                .and_then(|d| d.get_element_by_id("canvas"))
        {
            let _ = el.set_attribute("data-laika-error", &format!("{err:?}"));
        }
    });
    Ok(())
}

async fn start_on_canvas() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("missing window"))?;
    let dom = window
        .document()
        .ok_or_else(|| JsValue::from_str("missing document"))?;
    let canvas: web_sys::HtmlCanvasElement = dom
        .get_element_by_id("canvas")
        .ok_or_else(|| JsValue::from_str("missing #canvas"))?
        .dyn_into()?;

    let mut doc = Document::new();
    let loc = window.location();
    let search = loc.search().unwrap_or_default();
    let pathname = loc.pathname().unwrap_or_default();
    let hash = loc.hash().unwrap_or_default();
    let params = web_sys::UrlSearchParams::new_with_str(&search).ok();
    let param = |key: &str| params.as_ref().and_then(|p| p.get(key));
    let stage_deck = param("stage").filter(|s| !s.trim().is_empty());
    let stage_theme = param("theme").filter(|s| !s.trim().is_empty());
    let stage_chapter = param("chapter").and_then(|v| v.parse::<usize>().ok());
    let stage_step = param("step").and_then(|v| v.parse::<usize>().ok());
    let data_param = param("data");
    let stage_base = crate::scene::data_base(data_param.as_deref());
    let live_cfg = crate::live::LiveConfig::parse(
        param("live").as_deref(),
        param("poll").as_deref(),
        data_param.as_deref(),
    );

    let allow_demo = stage_deck.is_none();
    let chrome = apply_url_options(&mut doc, &search, false);
    let hide_docs = !chrome || !allow_demo;
    let boot_state = Rc::new(RefCell::new(BootState::default()));
    let mut async_boot = false;
    let mut sync_opened = false;

    if allow_demo || param("scene").is_some() || !hash.is_empty() {
        match crate::scene::decode_hash(&hash) {
            Ok(Some(scene)) => {
                sync_opened = apply_boot_scene(&mut doc, Ok(scene), &search, &window, false);
            }
            Err(err) => {
                sync_opened = apply_boot_scene(&mut doc, Err(err), &search, &window, allow_demo);
            }
            Ok(None) => {
                async_boot = true;
                let (manifest_url, asset_base) = match &live_cfg {
                    Some(cfg) if param("scene").is_none() => {
                        (cfg.manifest_url.clone(), cfg.base.clone())
                    }
                    _ => crate::scene::route_with_path(
                        param("scene"),
                        &pathname,
                        data_param.as_deref(),
                        live_cfg.is_some(),
                    ),
                };
                let boot_ref = boot_state.clone();
                let search_query = search.clone();
                let live_clone = live_cfg.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    let result = crate::scene::load(&manifest_url, &asset_base).await;
                    if boot_ref.borrow().shell_mounted {
                        finish_boot(result, &search_query, live_clone, allow_demo);
                    } else {
                        boot_ref.borrow_mut().early_scene = Some(result);
                    }
                });
            }
        }
    } else {
        let _ = apply_url_options(&mut doc, &search, true);
    }
    let initial_objects = doc.records.len();

    let runner = eframe::WebRunner::new();
    runner
        .start(
            canvas.clone(),
            eframe::WebOptions::default(),
            Box::new(move |cc| {
                EGUI_CTX.with(|c| *c.borrow_mut() = Some(cc.egui_ctx.clone()));
                let mut app =
                    LaikaWorkbench::new(cc, doc).with_stage(Box::new(StageHost::new(stage_base)));
                app.ui_state.loading_scene = async_boot.then(|| "Loading scene...".to_owned());
                app.ui_state.stage_deck = stage_deck;
                app.ui_state.stage_theme = stage_theme;
                app.ui_state.stage_chapter = stage_chapter;
                app.ui_state.stage_step = stage_step;
                if !chrome {
                    let s = &mut app.ui_state;
                    s.show_toolbar = false;
                    s.show_layers_panel = false;
                    s.show_inspector_panel = false;
                    s.show_command_dock = false;
                    s.show_gizmo = false;
                }
                Ok(Box::new(app))
            }),
        )
        .await?;

    if hide_docs && let Some(link) = dom.get_element_by_id("viewer-docs") {
        let _ = link.set_attribute("hidden", "");
        let _ = link.set_attribute("style", "display:none");
    }
    let _ = canvas.set_attribute("data-laika-shell-ready", "1");
    RUNNER.with(|slot| *slot.borrow_mut() = Some(runner));
    install_message_listener(&window, reload_scene);
    if async_boot {
        let early = {
            let mut state = boot_state.borrow_mut();
            state.shell_mounted = true;
            state.early_scene.take()
        };
        if let Some(result) = early {
            finish_boot(result, &search, live_cfg, allow_demo);
        }
    } else {
        set_canvas_attrs(initial_objects, true);
        if let Some(cfg) = live_cfg {
            crate::live::spawn_poller(cfg, sync_opened, hot_swap_scene);
        }
    }
    Ok(())
}

fn with_app<R>(f: impl FnOnce(&mut LaikaWorkbench) -> R) -> Option<R> {
    RUNNER.with(|slot| {
        let mut borrow = slot.borrow_mut();
        let mut app = borrow.as_mut()?.app_mut::<LaikaWorkbench>()?;
        Some(f(&mut app))
    })
}

fn request_repaint() {
    EGUI_CTX.with(|c| {
        if let Some(ctx) = c.borrow().as_ref() {
            ctx.request_repaint();
        }
    });
}

fn finish_boot(
    result: Result<crate::scene::Scene, String>,
    search: &str,
    live_cfg: Option<crate::live::LiveConfig>,
    allow_demo: bool,
) {
    let Some(win) = web_sys::window() else { return };
    let superseded = RELOAD_GEN.with(Cell::get) != 0;
    let mut opened = false;
    with_app(|app| {
        app.ui_state.loading_scene = None;
        if !superseded {
            opened = apply_boot_scene(&mut app.doc, result, search, &win, allow_demo);
        }
        set_canvas_attrs(app.doc.records.len(), true);
    });
    request_repaint();
    if let Some(cfg) = live_cfg {
        crate::live::spawn_poller(cfg, opened, hot_swap_scene);
    }
}

fn hot_swap_scene(scene: crate::scene::Scene) {
    with_app(|app| {
        app.ui_state.loading_scene = None;
        let camera = app.doc.camera.clone();
        let display = app.doc.display.clone();
        let cplane = app.doc.cplane.clone();
        let active_layer = app.doc.active_layer;
        app.doc.load_session(scene.session, active_layer);
        app.doc.camera = camera;
        app.doc.display = display;
        app.doc.cplane = cplane;
        app.ui_state
            .push_log(format!("Reloaded '{}' ({} items)", scene.name, scene.items));
        set_canvas_attrs(app.doc.records.len(), false);
    });
    request_repaint();
}

#[wasm_bindgen]
pub fn reload_scene(url: Option<String>) {
    let generation = RELOAD_GEN.with(|g| {
        let next = g.get().wrapping_add(1);
        g.set(next);
        next
    });
    wasm_bindgen_futures::spawn_local(async move {
        let Some(win) = web_sys::window() else { return };
        if let Ok(scene) = fetch_reload_scene(&win, url).await
            && RELOAD_GEN.with(|g| g.get() == generation)
        {
            hot_swap_scene(scene);
        }
    });
}

#[wasm_bindgen]
pub fn execute_command_json(line: &str) -> String {
    with_app(|app| match app.execute_line(line) {
        Ok(msg) => {
            request_repaint();
            json!({
                "ok": true,
                "message": msg,
                "objects": app.doc.records.len(),
                "revision": app.doc.revision,
            })
            .to_string()
        }
        Err(err) => json!({ "ok": false, "error": err }).to_string(),
    })
    .unwrap_or_else(|| json!({ "ok": false, "error": "viewer not ready" }).to_string())
}

#[wasm_bindgen]
pub fn ui_state_json() -> String {
    with_app(|app| serde_json::to_string(&app.ui_state).ok())
        .flatten()
        .unwrap_or_else(|| "{}".to_owned())
}

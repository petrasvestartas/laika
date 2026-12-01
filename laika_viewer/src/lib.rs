//! Root `laika_viewer` WebAssembly & library crate mounting `LaikaWorkbench` on `#canvas`
//! in browser WebGPU (`#[wasm_bindgen(start)]`) and re-exporting all `L0..L6` crates.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub use laika_viewer_doc as doc;
pub use laika_viewer_engine as engine;
pub use laika_viewer_geometry as geometry;
pub use laika_viewer_io as io;
pub use laika_viewer_mcp as mcp;
pub use laika_viewer_mesh as mesh;
pub use laika_viewer_model as model;
pub use laika_viewer_render as render;
pub use laika_viewer_ui_egui as ui;

#[cfg(target_arch = "wasm32")]
mod scene;

#[cfg(target_arch = "wasm32")]
mod web_app {
    use laika_viewer_doc::Document;
    use laika_viewer_engine::{run_by_id, run_command_line};
    use laika_viewer_model::LayerId;
    use laika_viewer_ui_egui::LaikaWorkbench;
    use serde_json::json;
    use std::cell::RefCell;
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::*;

    thread_local! {
        static RUNNER: RefCell<Option<eframe::WebRunner>> = const { RefCell::new(None) };
        static EGUI_CTX: RefCell<Option<eframe::egui::Context>> = const { RefCell::new(None) };
    }

    #[wasm_bindgen(start)]
    pub fn run_web() -> Result<(), JsValue> {
        let _ = eframe::WebLogger::init(log::LevelFilter::Info);
        wasm_bindgen_futures::spawn_local(async {
            if let Err(err) = start_on_canvas().await
                && let Some(doc) = web_sys::window().and_then(|w| w.document())
                && let Some(el) = doc.get_element_by_id("canvas")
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
        let el = dom
            .get_element_by_id("canvas")
            .ok_or_else(|| JsValue::from_str("missing #canvas"))?;
        let canvas: web_sys::HtmlCanvasElement = el.dyn_into()?;

        // the scene the URL names, the live scene by default, the way the Session Viewer opened it; the demo only when none opens
        let mut doc = Document::new();
        let search = window.location().search().unwrap_or_default();
        let params = web_sys::UrlSearchParams::new_with_str(&search).ok();
        let param = |key: &str| params.as_ref().and_then(|p| p.get(key));
        let live = param("live").is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("on"));
        let (manifest, base) = crate::scene::route(param("scene"), param("data").as_deref(), live);
        let opened = match crate::scene::load(&manifest, &base).await {
            Ok(scene) => {
                if let Some(grid) = scene.grid {
                    doc.display.show_grid = grid;
                }
                doc.load_session(scene.session, LayerId::DEFAULT);
                web_sys::console::log_1(&format!("scene '{}': {} items", scene.name, scene.items).into());
                true
            }
            Err(err) => {
                web_sys::console::warn_1(&format!("no scene opened: {err}").into());
                false
            }
        };
        if !opened {
            let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
        }
        // the Session Viewer's look: Arctic, its solids outlined; the URL may set another
        let _ = run_by_id(&mut doc, "view.arctic", &json!({ "enabled": true }));
        let chrome = apply_url_params(&mut doc, &search);
        if opened {
            let aspect = window_aspect(&window);
            let bounds = doc.selection_or_scene_bounds();
            let _ = doc.camera.fit_bounds(&bounds, aspect);
        }
        let initial_objects = doc.records.len();

        let runner = eframe::WebRunner::new();
        runner
            .start(
                canvas.clone(),
                eframe::WebOptions::default(),
                Box::new(move |cc| {
                    EGUI_CTX.with(|c| *c.borrow_mut() = Some(cc.egui_ctx.clone()));
                    let mut app = LaikaWorkbench::new(cc, doc);
                    if !chrome {
                        app.ui_state.show_toolbar = false;
                        app.ui_state.show_layers_panel = false;
                        app.ui_state.show_inspector_panel = false;
                        app.ui_state.show_command_dock = false;
                        app.ui_state.show_gizmo = false;
                    }
                    Ok(Box::new(app))
                }),
            )
            .await?;

        // the docs link in the corner goes with the panels
        if !chrome && let Some(link) = dom.get_element_by_id("viewer-docs") {
            let _ = link.set_attribute("hidden", "");
            let _ = link.set_attribute("style", "display:none");
        }
        let _ = canvas.set_attribute("data-laika-ready", "1");
        let _ = canvas.set_attribute("data-laika-objects", &initial_objects.to_string());
        RUNNER.with(|slot| {
            *slot.borrow_mut() = Some(runner);
        });
        Ok(())
    }

    /// The window's width over its height, for framing the scene before the canvas has its size.
    fn window_aspect(window: &web_sys::Window) -> f64 {
        let w = window.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(16.0);
        let h = window.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(9.0);
        (w / h.max(1.0)).max(0.1)
    }

    /// The URL's view settings and commands; false when the page should show the canvas alone (the docs' screenshots).
    fn apply_url_params(doc: &mut Document, search: &str) -> bool {
        let mut chrome = true;
        let Ok(params) = web_sys::UrlSearchParams::new_with_str(search) else {
            return chrome;
        };
        let on = |val: &str| val == "1" || val.eq_ignore_ascii_case("true") || val.eq_ignore_ascii_case("on");
        if let Some(val) = params.get("style") {
            let _ = run_by_id(doc, "view.display_mode", &json!({ "style": val }));
        }
        if let Some(val) = params.get("arctic") {
            let _ = run_by_id(doc, "view.arctic", &json!({ "enabled": on(&val) }));
        }
        if let Some(val) = params.get("shadows") {
            let _ = run_by_id(doc, "view.shadows", &json!({ "enabled": on(&val) }));
        }
        if params.get("ortho").is_some_and(|val| on(&val)) {
            let _ = run_by_id(doc, "view.projection", &json!({ "orthographic": true }));
        }
        if let Some(val) = params.get("opacity").and_then(|val| val.parse::<f64>().ok()) {
            let _ = run_by_id(doc, "view.opacity", &json!({ "opacity": val }));
        }
        if let Some(val) = params.get("outline").and_then(|val| val.parse::<f32>().ok()) {
            doc.display.outline_px = val.max(0.0);
        }
        if params.get("nogrid").is_some() {
            doc.display.show_grid = false;
        }
        if params.get("chrome").is_some_and(|val| !on(&val)) {
            chrome = false;
        }
        if params.get("ground").is_some_and(|val| !on(&val)) {
            doc.display.ground_shadow = false;
        }

        // commands, `;` apart in one `cmd` or one per `cmd`: the engine's own, or the Session Viewer's names the docs use
        let lines = params.get_all("cmd");
        for value in lines.iter() {
            let Some(value) = value.as_string() else {
                continue;
            };
            for line in value.split(';').map(str::trim).filter(|line| !line.is_empty()) {
                chrome &= run_session_viewer_command(doc, line);
            }
        }
        // the canvas alone, as the docs' screenshots take it: no shadow on the plane under the objects either
        if !chrome {
            doc.display.ground_shadow = false;
        }
        chrome
    }

    /// One command line: the Session Viewer's names the docs' screenshots send, else the engine's own; false for one that
    /// hides the page's panels (`Layers Off`).
    fn run_session_viewer_command(doc: &mut Document, line: &str) -> bool {
        let preset = |doc: &mut Document, name: &str| {
            let _ = run_by_id(doc, "view.standard", &json!({ "preset": name }));
        };
        match line.to_ascii_lowercase().as_str() {
            "arctic on" => {
                let _ = run_by_id(doc, "view.arctic", &json!({ "enabled": true }));
            }
            "arctic off" => {
                let _ = run_by_id(doc, "view.arctic", &json!({ "enabled": false }));
            }
            "view isometric" => preset(doc, "isometric"),
            "view top" => preset(doc, "top"),
            "view front" => preset(doc, "front"),
            "view right" => preset(doc, "right"),
            "view back" => preset(doc, "back"),
            "view left" => preset(doc, "left"),
            "view bottom" => {
                preset(doc, "top");
                doc.camera.yaw_rad = -core::f64::consts::FRAC_PI_2;
                doc.camera.pitch_rad = -1.560;
            }
            "view orthographic" => {
                let _ = run_by_id(doc, "view.projection", &json!({ "orthographic": true }));
            }
            "view perspective" => {
                let _ = run_by_id(doc, "view.projection", &json!({ "orthographic": false }));
            }
            "fit" => {
                let _ = run_by_id(doc, "view.fit", &json!({}));
            }
            "layers off" => return false,
            "select all" | "escape" | "outline off" | "outline on" | "view names" | "element interactions off"
            | "element attributes off" | "layers on" => {}
            _ => {
                let _ = run_command_line(doc, line);
            }
        }
        true
    }

    /// Execute any dotted engine command line against the live browser `LaikaWorkbench`.
    #[wasm_bindgen]
    pub fn execute_command_json(line: &str) -> String {
        RUNNER.with(|slot| {
            let mut borrow = slot.borrow_mut();
            let Some(runner) = borrow.as_mut() else {
                return json!({ "ok": false, "error": "viewer not ready" }).to_string();
            };
            let Some(mut app) = runner.app_mut::<LaikaWorkbench>() else {
                return json!({ "ok": false, "error": "workbench unavailable" }).to_string();
            };
            match app.execute_line(line) {
                Ok(msg) => {
                    EGUI_CTX.with(|c| {
                        if let Some(ctx) = c.borrow().as_ref() {
                            ctx.request_repaint();
                        }
                    });
                    json!({
                        "ok": true,
                        "message": msg,
                        "objects": app.doc.records.len(),
                        "revision": app.doc.revision,
                    })
                    .to_string()
                }
                Err(err) => json!({ "ok": false, "error": err }).to_string(),
            }
        })
    }

    /// Read the live `serde` `UiState` JSON from the browser workbench (`AGENTS.md`).
    #[wasm_bindgen]
    pub fn ui_state_json() -> String {
        RUNNER.with(|slot| {
            let mut borrow = slot.borrow_mut();
            let Some(runner) = borrow.as_mut() else {
                return "{}".to_owned();
            };
            let Some(app) = runner.app_mut::<LaikaWorkbench>() else {
                return "{}".to_owned();
            };
            serde_json::to_string(&app.ui_state).unwrap_or_else(|_| "{}".to_owned())
        })
    }
}

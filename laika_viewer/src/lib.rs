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
mod web_app {
    use laika_viewer_doc::Document;
    use laika_viewer_engine::{run_by_id, run_command_line};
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

        let mut doc = Document::new();
        let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
        if let Ok(search) = window.location().search() {
            apply_url_params(&mut doc, &search);
        }
        let initial_objects = doc.records.len();

        let runner = eframe::WebRunner::new();
        runner
            .start(
                canvas.clone(),
                eframe::WebOptions::default(),
                Box::new(move |cc| {
                    EGUI_CTX.with(|c| *c.borrow_mut() = Some(cc.egui_ctx.clone()));
                    Ok(Box::new(LaikaWorkbench::new(cc, doc)))
                }),
            )
            .await?;

        let _ = canvas.set_attribute("data-laika-ready", "1");
        let _ = canvas.set_attribute("data-laika-objects", &initial_objects.to_string());
        RUNNER.with(|slot| {
            *slot.borrow_mut() = Some(runner);
        });
        Ok(())
    }

    fn apply_url_params(doc: &mut Document, search: &str) {
        for pair in search.trim_start_matches('?').split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                let val = v.replace("%20", " ").replace('+', " ");
                match k {
                    "style" => {
                        let _ = run_by_id(doc, "view.display_mode", &json!({ "style": val }));
                    }
                    "arctic" => {
                        let on = val == "1"
                            || val.eq_ignore_ascii_case("true")
                            || val.eq_ignore_ascii_case("on");
                        let _ = run_by_id(doc, "view.arctic", &json!({ "enabled": on }));
                    }
                    "shadows" => {
                        let on = val == "1"
                            || val.eq_ignore_ascii_case("true")
                            || val.eq_ignore_ascii_case("on");
                        let _ = run_by_id(doc, "view.shadows", &json!({ "enabled": on }));
                    }
                    "ortho" if val == "1" || val == "true" => {
                        let _ = run_by_id(doc, "view.projection", &json!({ "orthographic": true }));
                    }
                    "cmd" => {
                        let _ = run_command_line(doc, &val);
                    }
                    _ => {}
                }
            }
        }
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
            let out = match app.execute_line(line) {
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
            };
            out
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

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
pub use laika_viewer_stage as stage;
pub use laika_viewer_ui_egui as ui;

pub mod live;
pub mod scene;
pub mod stage_fetch;
pub mod stage_host;
pub mod text_overlay;
pub mod url_params;

#[cfg(target_arch = "wasm32")]
pub use web_app::{execute_command_json, reload_scene, run_web, ui_state_json};

#[cfg(target_arch = "wasm32")]
mod web_app {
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
        let (search, pathname, hash) = (
            loc.search().unwrap_or_default(),
            loc.pathname().unwrap_or_default(),
            loc.hash().unwrap_or_default(),
        );
        let params = web_sys::UrlSearchParams::new_with_str(&search).ok();
        let param = |k: &str| params.as_ref().and_then(|p| p.get(k));
        let (stage_q, stage_th) = (
            param("stage").filter(|s| !s.trim().is_empty()),
            param("theme").filter(|s| !s.trim().is_empty()),
        );
        let (stage_ch, stage_st) = (
            param("chapter").and_then(|v| v.parse::<usize>().ok()),
            param("step").and_then(|v| v.parse::<usize>().ok()),
        );
        let data_q = param("data");
        let stage_base = crate::scene::data_base(data_q.as_deref());
        let live_cfg = crate::live::LiveConfig::parse(
            param("live").as_deref(),
            param("poll").as_deref(),
            data_q.as_deref(),
        );

        let allow_demo = stage_q.is_none();
        let chrome = apply_url_options(&mut doc, &search, false);
        let hide_docs = !chrome || !allow_demo;
        let boot_slot = Rc::new(RefCell::new((false, None)));
        let (mut async_boot, mut sync_opened) = (false, false);

        if allow_demo || param("scene").is_some() || !hash.is_empty() {
            match crate::scene::decode_hash(&hash) {
                Ok(Some(sc)) => {
                    sync_opened = apply_boot_scene(&mut doc, Ok(sc), &search, &window, false)
                }
                Err(e) => {
                    sync_opened = apply_boot_scene(&mut doc, Err(e), &search, &window, allow_demo)
                }
                Ok(None) => {
                    async_boot = true;
                    let (m, b) = match &live_cfg {
                        Some(c) if param("scene").is_none() => {
                            (c.manifest_url.clone(), c.base.clone())
                        }
                        _ => crate::scene::route_with_path(
                            param("scene"),
                            &pathname,
                            data_q.as_deref(),
                            live_cfg.is_some(),
                        ),
                    };
                    let (sc, sr, lv) = (boot_slot.clone(), search.clone(), live_cfg.clone());
                    wasm_bindgen_futures::spawn_local(async move {
                        let res = crate::scene::load(&m, &b).await;
                        if sc.borrow().0 {
                            finish_boot(res, &sr, lv, allow_demo);
                        } else {
                            sc.borrow_mut().1 = Some(res);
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
                    let mut app = LaikaWorkbench::new(cc, doc)
                        .with_stage(Box::new(StageHost::new(stage_base)));
                    app.ui_state.loading_scene = async_boot.then(|| "Loading scene...".to_owned());
                    (app.ui_state.stage_deck, app.ui_state.stage_theme) = (stage_q, stage_th);
                    (app.ui_state.stage_chapter, app.ui_state.stage_step) = (stage_ch, stage_st);
                    if !chrome {
                        let s = &mut app.ui_state;
                        (s.show_toolbar, s.show_layers_panel, s.show_inspector_panel) =
                            (false, false, false);
                        (s.show_command_dock, s.show_gizmo) = (false, false);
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
                let mut b = boot_slot.borrow_mut();
                b.0 = true;
                b.1.take()
            };
            if let Some(res) = early {
                finish_boot(res, &search, live_cfg, allow_demo);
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
            let mut b = slot.borrow_mut();
            let mut app = b.as_mut()?.app_mut::<LaikaWorkbench>()?;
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
        res: Result<crate::scene::Scene, String>,
        search: &str,
        live_cfg: Option<crate::live::LiveConfig>,
        allow_demo: bool,
    ) {
        let Some(win) = web_sys::window() else { return };
        let (mut opened, superseded) = (false, RELOAD_GEN.with(Cell::get) != 0);
        with_app(|app| {
            app.ui_state.loading_scene = None;
            if !superseded {
                opened = apply_boot_scene(&mut app.doc, res, search, &win, allow_demo);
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
            let (cam, disp, cp, layer) = (
                app.doc.camera.clone(),
                app.doc.display.clone(),
                app.doc.cplane.clone(),
                app.doc.active_layer,
            );
            app.doc.load_session(scene.session, layer);
            (app.doc.camera, app.doc.display, app.doc.cplane) = (cam, disp, cp);
            app.ui_state
                .push_log(format!("Reloaded '{}' ({} items)", scene.name, scene.items));
            set_canvas_attrs(app.doc.records.len(), false);
        });
        request_repaint();
    }

    #[wasm_bindgen]
    pub fn reload_scene(url: Option<String>) {
        let my_gen = RELOAD_GEN.with(|g| {
            let n = g.get().wrapping_add(1);
            g.set(n);
            n
        });
        wasm_bindgen_futures::spawn_local(async move {
            let Some(win) = web_sys::window() else { return };
            if let Ok(sc) = fetch_reload_scene(&win, url).await
                && RELOAD_GEN.with(|g| g.get() == my_gen)
            {
                hot_swap_scene(sc);
            }
        });
    }

    #[wasm_bindgen]
    pub fn execute_command_json(line: &str) -> String {
        with_app(|app| match app.execute_line(line) {
            Ok(msg) => {
                request_repaint();
                json!({ "ok": true, "message": msg, "objects": app.doc.records.len(), "revision": app.doc.revision }).to_string()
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
}

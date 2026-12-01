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
    use crate::url_params::{apply_url_params, install_message_listener, window_aspect};
    use laika_viewer_doc::Document;
    use laika_viewer_engine::run_by_id;
    use laika_viewer_model::LayerId;
    use laika_viewer_ui_egui::LaikaWorkbench;
    use serde_json::json;
    use std::cell::{Cell, RefCell};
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
        let stage_q = param("stage").filter(|s| !s.trim().is_empty());
        let stage_ch = param("chapter").and_then(|v| v.parse::<usize>().ok());
        let stage_st = param("step").and_then(|v| v.parse::<usize>().ok());
        let stage_th = param("theme").filter(|s| !s.trim().is_empty());
        let stage_base = crate::scene::data_base(param("data").as_deref());
        let live_cfg = crate::live::LiveConfig::parse(
            param("live").as_deref(),
            param("poll").as_deref(),
            param("data").as_deref(),
        );

        let opened = if stage_q.is_some() && param("scene").is_none() && hash.is_empty() {
            false
        } else {
            let initial = match crate::scene::decode_hash(&hash) {
                Ok(Some(s)) => Ok(s),
                Ok(None) => {
                    let (m, b) = match &live_cfg {
                        Some(c) if param("scene").is_none() => {
                            (c.manifest_url.clone(), c.base.clone())
                        }
                        _ => crate::scene::route_with_path(
                            param("scene"),
                            &pathname,
                            param("data").as_deref(),
                            live_cfg.is_some(),
                        ),
                    };
                    crate::scene::load(&m, &b).await
                }
                Err(e) => Err(e),
            };
            match initial {
                Ok(sc) => {
                    if let Some(grid) = sc.grid {
                        doc.display.show_grid = grid;
                    }
                    doc.load_session(sc.session, LayerId::DEFAULT);
                    web_sys::console::log_1(
                        &format!("scene '{}': {} items", sc.name, sc.items).into(),
                    );
                    true
                }
                Err(err) => {
                    web_sys::console::warn_1(&format!("no scene opened: {err}").into());
                    false
                }
            }
        };
        if !opened && stage_q.is_none() {
            let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
        }
        let _ = run_by_id(&mut doc, "view.arctic", &json!({ "enabled": true }));
        let chrome = apply_url_params(&mut doc, &search);
        if opened {
            let bounds = doc.selection_or_scene_bounds();
            let _ = doc.camera.fit_bounds(&bounds, window_aspect(&window));
        }
        let initial_objects = doc.records.len();
        let hide_docs = !chrome || stage_q.is_some();

        let runner = eframe::WebRunner::new();
        runner
            .start(
                canvas.clone(),
                eframe::WebOptions::default(),
                Box::new(move |cc| {
                    EGUI_CTX.with(|c| *c.borrow_mut() = Some(cc.egui_ctx.clone()));
                    let mut app = LaikaWorkbench::new(cc, doc)
                        .with_stage(Box::new(StageHost::new(stage_base)));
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
        let _ = canvas.set_attribute("data-laika-ready", "1");
        let _ = canvas.set_attribute("data-laika-objects", &initial_objects.to_string());
        RUNNER.with(|slot| *slot.borrow_mut() = Some(runner));
        install_message_listener(&window, reload_scene);
        if let Some(cfg) = live_cfg {
            crate::live::spawn_poller(cfg, opened, hot_swap_scene);
        }
        Ok(())
    }

    fn hot_swap_scene(scene: crate::scene::Scene) {
        RUNNER.with(|slot| {
            if let Some(runner) = slot.borrow_mut().as_mut()
                && let Some(mut app) = runner.app_mut::<LaikaWorkbench>()
            {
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
                if let Some(el) = web_sys::window()
                    .and_then(|w| w.document())
                    .and_then(|d| d.get_element_by_id("canvas"))
                {
                    let _ =
                        el.set_attribute("data-laika-objects", &app.doc.records.len().to_string());
                }
            }
        });
        EGUI_CTX.with(|c| {
            if let Some(ctx) = c.borrow().as_ref() {
                ctx.request_repaint();
            }
        });
    }

    #[wasm_bindgen]
    pub fn reload_scene(url: Option<String>) {
        let my_gen = RELOAD_GEN.with(|g| {
            let next = g.get().wrapping_add(1);
            g.set(next);
            next
        });
        wasm_bindgen_futures::spawn_local(async move {
            let Some(win) = web_sys::window() else { return };
            let loc = win.location();
            let search = loc.search().unwrap_or_default();
            let params = web_sys::UrlSearchParams::new_with_str(&search).ok();
            let data = params.as_ref().and_then(|p| p.get("data"));
            let loaded = match url.filter(|s| !s.trim().is_empty()) {
                Some(u) if u.starts_with("https://") || crate::scene::is_local_url(&u) => {
                    crate::scene::load(&u, &crate::scene::dir_of(&u)).await
                }
                Some(name) => {
                    let (m, b) =
                        crate::scene::route_with_path(Some(name), "", data.as_deref(), false);
                    crate::scene::load(&m, &b).await
                }
                None => match crate::scene::decode_hash(&loc.hash().unwrap_or_default()) {
                    Ok(Some(s)) => Ok(s),
                    _ => {
                        let sq = params.as_ref().and_then(|p| p.get("scene"));
                        let path = loc.pathname().unwrap_or_default();
                        let (m, b) =
                            crate::scene::route_with_path(sq, &path, data.as_deref(), false);
                        crate::scene::load(&m, &b).await
                    }
                },
            };
            if RELOAD_GEN.with(|g| g.get() == my_gen)
                && let Ok(sc) = loaded
            {
                hot_swap_scene(sc);
            }
        });
    }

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
                    EGUI_CTX.with(|c| { if let Some(ctx) = c.borrow().as_ref() { ctx.request_repaint(); } });
                    json!({ "ok": true, "message": msg, "objects": app.doc.records.len(), "revision": app.doc.revision }).to_string()
                }
                Err(err) => json!({ "ok": false, "error": err }).to_string(),
            }
        })
    }

    #[wasm_bindgen]
    pub fn ui_state_json() -> String {
        RUNNER.with(|slot| {
            slot.borrow_mut()
                .as_mut()
                .and_then(|r| r.app_mut::<LaikaWorkbench>())
                .and_then(|a| serde_json::to_string(&a.ui_state).ok())
                .unwrap_or_else(|| "{}".to_owned())
        })
    }
}

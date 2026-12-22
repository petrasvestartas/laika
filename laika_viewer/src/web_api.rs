//! Public `#[wasm_bindgen]` JavaScript / WebAssembly bridge functions for driving
//! a mounted browser `LaikaWorkbench` (`execute_command_json`, `load_scene_bytes`,
//! `export_scene_laika`, `scene_summary_json`, `pick_viewport_json`, `reload_scene`).

use crate::url_params::{fetch_reload_scene, set_canvas_attrs};
use crate::web_app::{RELOAD_GEN, hot_swap_scene, request_repaint, with_app};
use crate::web_loading::show_scene_when_prepared;
use laika_viewer_engine::save_canonical_laika;
use laika_viewer_io::{import_into_document_bytes, open_document_bytes};
use serde_json::json;
use wasm_bindgen::prelude::*;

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
    match with_app(|app| serde_json::to_string(&app.ui_state)) {
        Some(Ok(text)) => text,
        _ => "{}".to_owned(),
    }
}

#[wasm_bindgen]
pub fn load_scene_bytes(filename: &str, bytes: &[u8], append: bool) -> String {
    let mut loaded = false;
    let reply = with_app(|app| {
        let res = app.doc.run_atomic(|doc| {
            if append {
                Ok(import_into_document_bytes(doc, filename, bytes)?.0)
            } else {
                open_document_bytes(doc, filename, bytes)
            }
        });
        match res {
            Ok(msg) => {
                app.ui_state.push_log(msg.clone());
                set_canvas_attrs(app.doc.records.len(), false);
                loaded = true;
                json!({
                    "ok": true,
                    "message": msg,
                    "objects": app.doc.records.len(),
                    "revision": app.doc.revision,
                })
                .to_string()
            }
            Err(err) => json!({ "ok": false, "error": err.to_string() }).to_string(),
        }
    });
    // Only after `with_app` has returned the viewer: this call borrows it again.
    if loaded {
        show_scene_when_prepared();
    }
    reply.unwrap_or_else(|| json!({ "ok": false, "error": "viewer not ready" }).to_string())
}

#[wasm_bindgen]
pub fn export_scene_laika() -> Result<Vec<u8>, JsValue> {
    let Some(saved) = with_app(|app| save_canonical_laika(&mut app.doc)) else {
        return Err(JsValue::from_str("viewer not ready"));
    };
    saved.map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn scene_summary_json() -> String {
    with_app(|app| {
        let b = app.doc.selection_or_scene_bounds();
        let bounds_mm = b.is_valid().then(|| {
            let (lo, hi) = (b.min_point(), b.max_point());
            json!({ "min": [lo[0], lo[1], lo[2]], "max": [hi[0], hi[1], hi[2]] })
        });
        json!({
            "ok": true,
            "revision": app.doc.revision,
            "geom_revision": app.doc.geom_revision,
            "object_count": app.doc.records.len(),
            "objects": app.doc.records,
            "layers": app.doc.layers,
            "active_layer": app.doc.active_layer,
            "selection": app.doc.selection,
            "camera": app.doc.camera,
            "cplane": app.doc.cplane,
            "display": app.doc.display,
            "bounds_mm": bounds_mm,
        })
        .to_string()
    })
    .unwrap_or_else(|| json!({ "ok": false, "error": "viewer not ready" }).to_string())
}

#[wasm_bindgen]
pub fn pick_viewport_json(x_css_px: f64, y_css_px: f64) -> String {
    with_app(|app| {
        let mut hit = None;
        if let Some(id) = app.pick_viewport(x_css_px, y_css_px)
            && let Some(rec) = app.doc.record(id)
        {
            hit = Some(json!({
                "id": rec.id.0,
                "guid": rec.guid,
                "name": rec.name,
                "kind": rec.kind,
                "layer": rec.layer.0,
            }));
        }
        json!({ "ok": true, "hit": hit }).to_string()
    })
    .unwrap_or_else(|| json!({ "ok": false, "error": "viewer not ready" }).to_string())
}

//! Browser & desktop file picker / Blob download hooks (`file.open`, `file.save`,
//! `file.import`, `file.export_obj`, `view.screenshot`) and `egui::DroppedFile` drag-and-drop.

use crate::state::UiState;
use crate::workbench::LaikaWorkbench;
use eframe::egui;
use laika_viewer_doc::Document;
use laika_viewer_engine::CommandOutput;
use laika_viewer_io::{import_into_document_bytes, open_document_bytes};
use serde_json::Value;

impl LaikaWorkbench {
    pub(crate) fn poll_file_io(&mut self, ui: &egui::Ui) {
        let dropped = ui.ctx().input(|i| i.raw.dropped_files.clone());
        if import_dropped_files(&mut self.doc, &mut self.ui_state, &dropped) {
            ui.ctx().request_repaint();
        }
        #[cfg(target_arch = "wasm32")]
        if wasm::drain_pending(&mut self.doc, &mut self.ui_state) {
            ui.ctx().request_repaint();
        }
    }

    pub(crate) fn handle_command_io(&mut self, out: &CommandOutput) {
        let Some(action) = out.data.get("ui_action").and_then(Value::as_str) else {
            return;
        };
        match action {
            "download_text" => {
                let name = str_or(&out.data, "filename", "scene.laika");
                let text = str_or(&out.data, "content", "");
                #[cfg(target_arch = "wasm32")]
                wasm::download_bytes(name, text.as_bytes());
                #[cfg(not(target_arch = "wasm32"))]
                if let Err(e) = std::fs::write(name, text.as_bytes()) {
                    self.ui_state.push_log(format!("Save `{name}` failed: {e}"));
                }
            }
            "pick_open" => {
                #[cfg(target_arch = "wasm32")]
                wasm::pick_file(wasm::ACCEPT_OPEN, true, self.ctx.clone());
            }
            "pick_import" => {
                #[cfg(target_arch = "wasm32")]
                wasm::pick_file(wasm::ACCEPT_IMPORT, false, self.ctx.clone());
            }
            "open_url" => {
                #[cfg(target_arch = "wasm32")]
                wasm::fetch_into_pending(str_or(&out.data, "url", ""), self.ctx.clone());
            }
            "screenshot" => {
                let name = str_or(&out.data, "filename", "laika-viewport.png").to_owned();
                self.capture_viewport_png(&name);
            }
            _ => {}
        }
    }
}

/// Import dropped `.laika`, `.pb`, `.pb.gz`, `.json`, `.obj`, `.xyz`, or `.yaml` files with 1 undo step.
pub fn import_dropped_files(
    doc: &mut Document,
    state: &mut UiState,
    files: &[egui::DroppedFile],
) -> bool {
    if files.is_empty() {
        return false;
    }
    let (mut snapshotted, mut count, mut names) = (false, 0_usize, Vec::new());
    for df in files {
        let name = dropped_name(df);
        match apply_one_dropped(doc, df, &name, &mut snapshotted) {
            Ok(n) => {
                count += n;
                names.push(name);
            }
            Err(err) => state.push_log(format!("Drop `{name}` failed: {err}")),
        }
    }
    if !names.is_empty() {
        state.push_log(format!("Imported {} ({count} object(s))", names.join(", ")));
    }
    snapshotted
}

fn dropped_name(df: &egui::DroppedFile) -> String {
    if !df.name.is_empty() {
        return df.name.clone();
    }
    df.path
        .as_ref()
        .and_then(|p| p.file_name())
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "drop".to_owned())
}

fn apply_one_dropped(
    doc: &mut Document,
    df: &egui::DroppedFile,
    name: &str,
    snap: &mut bool,
) -> laika_viewer_model::Result<usize> {
    #[cfg(not(target_arch = "wasm32"))]
    if df.bytes.is_none()
        && let Some(path) = &df.path
    {
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".yaml") || lower.ends_with(".yml") {
            if !*snap {
                doc.snapshot_for_undo();
                *snap = true;
            }
            laika_viewer_io::open_document_path(doc, path)?;
            return Ok(doc.records.len());
        }
        let b = std::fs::read(path).map_err(|e| laika_viewer_model::Error::io(e.to_string()))?;
        return apply_dropped_bytes(doc, name, &b, snap);
    }
    let bytes = df
        .bytes
        .as_deref()
        .ok_or_else(|| laika_viewer_model::Error::io("dropped file has no bytes"))?;
    apply_dropped_bytes(doc, name, bytes, snap)
}

fn apply_dropped_bytes(
    doc: &mut Document,
    name: &str,
    bytes: &[u8],
    snap: &mut bool,
) -> laika_viewer_model::Result<usize> {
    if !*snap {
        doc.snapshot_for_undo();
        *snap = true;
    }
    if name.to_ascii_lowercase().ends_with(".laika") {
        open_document_bytes(doc, name, bytes)?;
        Ok(doc.records.len())
    } else {
        Ok(import_into_document_bytes(doc, name, bytes)?.1.len())
    }
}

fn str_or<'a>(v: &'a Value, key: &str, fallback: &'a str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or(fallback)
}

#[cfg(target_arch = "wasm32")]
pub(crate) mod wasm {
    use super::*;
    use laika_viewer_io::MAX_FILE_BYTES;
    use std::cell::RefCell;
    use wasm_bindgen::{JsCast, closure::Closure};
    use wasm_bindgen_futures::JsFuture;

    pub(crate) const ACCEPT_OPEN: &str = ".laika,.pb,.gz,.json,.obj,.xyz,.yaml,.yml";
    pub(crate) const ACCEPT_IMPORT: &str = ".laika,.pb,.gz,.json,.obj,.xyz";

    enum Pending {
        File(String, Vec<u8>, bool),
        Status(String),
    }

    type PickerSlot = Option<(web_sys::HtmlInputElement, Closure<dyn FnMut()>)>;

    thread_local! {
        static QUEUE: RefCell<Vec<Pending>> = const { RefCell::new(Vec::new()) };
        static LAST_URL: RefCell<Option<String>> = const { RefCell::new(None) };
        static PICKER: RefCell<PickerSlot> = const { RefCell::new(None) };
    }

    pub(crate) fn drain_pending(doc: &mut Document, state: &mut UiState) -> bool {
        let items: Vec<Pending> = QUEUE.with(|q| core::mem::take(&mut *q.borrow_mut()));
        let mut changed = false;
        for item in items {
            match item {
                Pending::File(name, bytes, is_open) => {
                    doc.snapshot_for_undo();
                    let res = if is_open {
                        open_document_bytes(doc, &name, &bytes)
                    } else {
                        import_into_document_bytes(doc, &name, &bytes).map(|(m, _)| m)
                    };
                    state.push_log(res.unwrap_or_else(|e| format!("File `{name}` failed: {e}")));
                    changed = true;
                }
                Pending::Status(msg) => state.push_log(msg),
            }
        }
        changed
    }

    pub(crate) fn download_bytes(filename: &str, bytes: &[u8]) {
        let _ = try_download(filename, bytes);
    }

    fn try_download(filename: &str, bytes: &[u8]) -> Option<()> {
        let dom = web_sys::window()?.document()?;
        let arr = js_sys::Uint8Array::from(bytes);
        let blob = web_sys::Blob::new_with_u8_array_sequence(&js_sys::Array::of1(&arr)).ok()?;
        let url = web_sys::Url::create_object_url_with_blob(&blob).ok()?;
        let a = dom
            .create_element("a")
            .ok()?
            .dyn_into::<web_sys::HtmlAnchorElement>()
            .ok()?;
        a.set_href(&url);
        a.set_download(filename);
        if let Some(body) = dom.body() {
            let _ = body.append_child(&a);
        }
        a.click();
        a.remove();
        LAST_URL.with(|prev| {
            if let Some(old) = prev.borrow_mut().replace(url) {
                let _ = web_sys::Url::revoke_object_url(&old);
            }
        });
        Some(())
    }

    pub(crate) fn pick_file(accept: &str, is_open: bool, ctx: Option<egui::Context>) {
        let Some(input) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.create_element("input").ok())
            .and_then(|el| el.dyn_into::<web_sys::HtmlInputElement>().ok())
        else {
            return;
        };
        input.set_type("file");
        input.set_accept(accept);
        let input_cb = input.clone();
        let cb = Closure::<dyn FnMut()>::new(move || {
            let Some(file) = input_cb.files().and_then(|fl| fl.get(0)) else {
                return;
            };
            let (name, size, ctx2) = (file.name(), file.size(), ctx.clone());
            if size > MAX_FILE_BYTES as f64 {
                push_pending(Pending::Status(format!("`{name}` exceeds 128 MiB")), &ctx2);
                return;
            }
            let promise = file.array_buffer();
            wasm_bindgen_futures::spawn_local(async move {
                match JsFuture::from(promise).await {
                    Ok(buf) => {
                        let b = js_sys::Uint8Array::new(&buf).to_vec();
                        push_pending(Pending::File(name, b, is_open), &ctx2);
                    }
                    Err(e) => push_pending(Pending::Status(format!("Read error: {e:?}")), &ctx2),
                }
            });
        });
        input.set_onchange(Some(cb.as_ref().unchecked_ref()));
        input.click();
        PICKER.with(|slot| *slot.borrow_mut() = Some((input, cb)));
    }

    pub(crate) fn fetch_into_pending(url: &str, ctx: Option<egui::Context>) {
        let url = url.to_owned();
        wasm_bindgen_futures::spawn_local(async move {
            let Some(win) = web_sys::window() else { return };
            if let Ok(r) = JsFuture::from(win.fetch_with_str(&url)).await
                && let Ok(resp) = r.dyn_into::<web_sys::Response>()
                && let Ok(p) = resp.array_buffer()
                && let Ok(buf) = JsFuture::from(p).await
            {
                let b = js_sys::Uint8Array::new(&buf).to_vec();
                push_pending(Pending::File(url, b, true), &ctx);
            }
        });
    }

    fn push_pending(item: Pending, ctx: &Option<egui::Context>) {
        QUEUE.with(|q| q.borrow_mut().push(item));
        if let Some(c) = ctx {
            c.request_repaint();
        }
    }
}

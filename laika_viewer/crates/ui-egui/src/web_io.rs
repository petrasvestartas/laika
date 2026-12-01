//! Browser & desktop file picker / Blob download hooks (`file.open`, `file.save`,
//! `file.import`, `file.export_obj`, `view.screenshot`) and `egui::DroppedFile` drag-and-drop.

use crate::state::UiState;
use crate::workbench::LaikaWorkbench;
use eframe::egui;
use laika_viewer_doc::Document;
use laika_viewer_engine::CommandOutput;
use laika_viewer_io::import_byte_batch;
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
                let (n, t) = (
                    str_or(&out.data, "filename", "scene.laika"),
                    str_or(&out.data, "content", ""),
                );
                #[cfg(target_arch = "wasm32")]
                wasm::download_bytes(n, t.as_bytes());
                #[cfg(not(target_arch = "wasm32"))]
                if let Err(e) = std::fs::write(n, t.as_bytes()) {
                    self.ui_state.push_log(format!("Save `{n}` failed: {e}"));
                }
            }
            "pick_open" | "pick_import" => {
                #[cfg(target_arch = "wasm32")]
                wasm::pick_file(action == "pick_open", self.ctx.clone());
                #[cfg(not(target_arch = "wasm32"))]
                self.ui_state
                    .push_log("Use `open <path>` or drag onto window".into());
            }
            "open_url" => {
                #[cfg(target_arch = "wasm32")]
                wasm::fetch_into_pending(str_or(&out.data, "url", ""), self.ctx.clone());
            }
            "screenshot" => {
                self.capture_viewport_png(str_or(&out.data, "filename", "laika-viewport.png"))
            }
            _ => {}
        }
    }
}

/// Import dropped `.laika`, `.pb`, `.json`, `.obj`, `.ply`, `.xyz`, Potree 2.0, or `.yaml` with 1 undo step.
pub fn import_dropped_files(
    doc: &mut Document,
    state: &mut UiState,
    files: &[egui::DroppedFile],
) -> bool {
    if files.is_empty() {
        return false;
    }
    let was_empty = doc.records.is_empty();
    let (mut snap, mut count, mut names, mut mem) = (false, 0_usize, Vec::new(), Vec::new());
    for df in files {
        let name = if !df.name.is_empty() {
            df.name.clone()
        } else {
            df.path
                .as_ref()
                .and_then(|p| p.file_name())
                .map_or_else(|| "drop".into(), |s| s.to_string_lossy().into_owned())
        };
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = &df.path {
            match apply_native_drop(doc, path, &name, &mut snap) {
                Ok(n) => {
                    count += n;
                    names.push(name);
                }
                Err(e) => state.push_log(format!("Drop `{name}` failed: {e}")),
            }
            continue;
        }
        match df.bytes.as_deref() {
            Some(b) => mem.push((name, b)),
            None => state.push_log(format!("Drop `{name}` failed: no bytes")),
        }
    }
    if !mem.is_empty() {
        let (n, nms, errs) = import_byte_batch(doc, &mem, false, &mut snap);
        count += n;
        names.extend(nms);
        errs.into_iter().for_each(|e| state.push_log(e));
    }
    if was_empty && !doc.records.is_empty() {
        let _ = doc
            .camera
            .fit_bounds(&doc.selection_or_scene_bounds(), 16.0 / 9.0);
    }
    if !names.is_empty() {
        state.push_log(format!("Imported {} ({count} object(s))", names.join(", ")));
    }
    snap
}

#[cfg(not(target_arch = "wasm32"))]
fn apply_native_drop(
    doc: &mut Document,
    path: &std::path::Path,
    name: &str,
    snap: &mut bool,
) -> laika_viewer_model::Result<usize> {
    if !*snap {
        doc.snapshot_for_undo();
        *snap = true;
    }
    let l = name.to_ascii_lowercase();
    if l.ends_with(".yaml") || l.ends_with(".yml") || l.ends_with(".laika") {
        laika_viewer_io::open_document_path(doc, path)?;
        return Ok(doc.records.len());
    }
    Ok(laika_viewer_io::import_into_document_path(doc, path)?
        .1
        .len())
}

fn str_or<'a>(v: &'a Value, key: &str, fallback: &'a str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or(fallback)
}

#[cfg(target_arch = "wasm32")]
pub(crate) mod wasm {
    use super::*;
    use laika_viewer_io::{MAX_FILE_BYTES, potree2_sibling_paths};
    use std::cell::RefCell;
    use wasm_bindgen::{JsCast, closure::Closure};
    use wasm_bindgen_futures::JsFuture;

    const ACCEPT_OPEN: &str = ".laika,.pb,.gz,.json,.obj,.xyz,.ply,.bin,.yaml,.yml";
    const ACCEPT_IMPORT: &str = ".laika,.pb,.gz,.json,.obj,.xyz,.ply,.bin";

    enum Pending {
        Batch(Vec<(String, Vec<u8>)>, bool),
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
                Pending::Batch(files, is_open) => {
                    let refs: Vec<_> = files
                        .iter()
                        .map(|(n, b)| (n.clone(), b.as_slice()))
                        .collect();
                    let mut snap = false;
                    let (cnt, nms, errs) = import_byte_batch(doc, &refs, is_open, &mut snap);
                    errs.into_iter().for_each(|e| state.push_log(e));
                    if !nms.is_empty() {
                        state.push_log(format!("Loaded {} ({cnt} object(s))", nms.join(", ")));
                        changed = true;
                    }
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
        let a: web_sys::HtmlAnchorElement = dom.create_element("a").ok()?.dyn_into().ok()?;
        a.set_href(&url);
        a.set_download(filename);
        a.click();
        LAST_URL.with(|prev| {
            if let Some(old) = prev.borrow_mut().replace(url) {
                let _ = web_sys::Url::revoke_object_url(&old);
            }
        });
        Some(())
    }

    pub(crate) fn pick_file(is_open: bool, ctx: Option<egui::Context>) {
        let Some(inp) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.create_element("input").ok())
            .and_then(|el| el.dyn_into::<web_sys::HtmlInputElement>().ok())
        else {
            return;
        };
        inp.set_type("file");
        inp.set_multiple(true);
        inp.set_accept(if is_open { ACCEPT_OPEN } else { ACCEPT_IMPORT });
        let inp2 = inp.clone();
        let cb = Closure::<dyn FnMut()>::new(move || {
            let Some(fl) = inp2.files() else { return };
            let (mut list, ctx2) = (Vec::new(), ctx.clone());
            for i in 0..fl.length() {
                if let Some(f) = fl.get(i) {
                    if f.size() > MAX_FILE_BYTES as f64 {
                        push_q(Pending::Status(format!("`{}` > 128 MiB", f.name())), &ctx2);
                        return;
                    }
                    list.push(f);
                }
            }
            wasm_bindgen_futures::spawn_local(async move {
                let mut out = Vec::with_capacity(list.len());
                for f in list {
                    if let Ok(buf) = JsFuture::from(f.array_buffer()).await {
                        out.push((f.name(), js_sys::Uint8Array::new(&buf).to_vec()));
                    }
                }
                if !out.is_empty() {
                    push_q(Pending::Batch(out, is_open), &ctx2);
                }
            });
        });
        inp.set_onchange(Some(cb.as_ref().unchecked_ref()));
        inp.click();
        PICKER.with(|slot| *slot.borrow_mut() = Some((inp, cb)));
    }

    pub(crate) fn fetch_into_pending(url: &str, ctx: Option<egui::Context>) {
        let u = url.to_owned();
        wasm_bindgen_futures::spawn_local(async move {
            if let Some(b) = fetch_one(&u).await {
                let mut batch = vec![(u.clone(), b)];
                if let Some((hu, ou)) = potree2_sibling_paths(&u) {
                    batch.extend(fetch_one(&hu).await.map(|hb| (hu, hb)));
                    batch.extend(fetch_one(&ou).await.map(|ob| (ou, ob)));
                }
                push_q(Pending::Batch(batch, true), &ctx);
            }
        });
    }

    async fn fetch_one(url: &str) -> Option<Vec<u8>> {
        let p = web_sys::window()?.fetch_with_str(url);
        let resp: web_sys::Response = JsFuture::from(p).await.ok()?.dyn_into().ok()?;
        resp.ok().then_some(())?;
        let buf = JsFuture::from(resp.array_buffer().ok()?).await.ok()?;
        Some(js_sys::Uint8Array::new(&buf).to_vec())
    }

    fn push_q(item: Pending, ctx: &Option<egui::Context>) {
        QUEUE.with(|q| q.borrow_mut().push(item));
        if let Some(c) = ctx {
            c.request_repaint();
        }
    }
}

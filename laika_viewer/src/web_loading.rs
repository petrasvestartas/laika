//! Loads a large scene without freezing the page: display triangles are prepared in short slices,
//! and the browser draws the progress badge and handles input between two slices.

use crate::live::sleep_ms;
use crate::url_params::set_canvas_attrs;
use crate::web_app::{request_repaint, with_app};
use laika_viewer_ui_egui::LaikaWorkbench;
use std::cell::Cell;

/// Work time per slice, so the page still draws about 30 times per second.
const SLICE_MS: f64 = 25.0;

thread_local! {
    /// Number of the newest loading run; an older run stops when a newer scene arrives.
    static NEWEST_RUN: Cell<u64> = const { Cell::new(0) };
}

/// Prepare every shape of the open scene, then show it and set `data-laika-ready`.
///
/// Call it right after replacing the scene; the viewport keeps its last picture until the end.
pub(crate) fn show_scene_when_prepared() {
    let run = NEWEST_RUN.with(Cell::get).wrapping_add(1);
    NEWEST_RUN.with(|newest| newest.set(run));
    with_app(|app| app.ui_state.preparing_scene = true);
    wasm_bindgen_futures::spawn_local(async move {
        let mut next_row = 0;
        while NEWEST_RUN.with(Cell::get) == run {
            let progress = with_app(|app| prepare_slice(app, next_row));
            request_repaint();
            let Some(Some(row)) = progress else { return };
            next_row = row;
            sleep_ms(0).await;
        }
    });
}

/// Work for one slice; returns the row to continue from, or `None` when the scene is shown.
fn prepare_slice(app: &mut LaikaWorkbench, first_row: usize) -> Option<usize> {
    let row_count = app.doc.records.len();
    let start = js_sys::Date::now();
    // A hidden tab draws nothing, and its timers are slowed down: finish there in one slice.
    let hidden = is_page_hidden();
    let has_time = || {
        let spent_ms = js_sys::Date::now() - start;
        hidden || (0.0..SLICE_MS).contains(&spent_ms)
    };
    let next_row = app.doc.prepare_shapes(first_row, has_time);
    if next_row < row_count {
        let percent = 100 * next_row / row_count;
        app.ui_state.loading_scene = Some(format!("Loading scene... {percent}%"));
        return Some(next_row);
    }
    app.ui_state.loading_scene = None;
    app.ui_state.preparing_scene = false;
    set_canvas_attrs(row_count, true);
    None
}

fn is_page_hidden() -> bool {
    let window = web_sys::window();
    let document = window.and_then(|w| w.document());
    document.is_some_and(|d| d.hidden())
}

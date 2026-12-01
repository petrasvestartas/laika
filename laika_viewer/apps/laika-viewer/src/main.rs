//! Native desktop `Laika Viewer` binary (`eframe` on `wgpu`).
//!
//! Usage: `cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- [scene.laika|scene.yaml|scene.pb|mesh.obj]`

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    if let Err(err) = desktop::run() {
        eprintln!("laika-viewer: {err}");
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}

#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use laika_viewer_doc::Document;
    use laika_viewer_engine::run_by_id;
    use laika_viewer_io::open_document_path;
    use laika_viewer_ui_egui::LaikaWorkbench;
    use serde_json::json;
    use std::path::Path;

    pub fn run() -> Result<(), String> {
        let mut doc = Document::new();
        if let Some(path) = std::env::args().nth(1) {
            load_file_into_doc(&mut doc, &path)?;
        } else {
            run_by_id(&mut doc, "doc.demo_scene", &json!({})).map_err(|e| e.to_string())?;
        }

        let options = eframe::NativeOptions {
            viewport: eframe::egui::ViewportBuilder::default()
                .with_title("Laika Viewer")
                .with_inner_size([1360.0, 840.0]),
            renderer: eframe::Renderer::Wgpu,
            ..Default::default()
        };
        eframe::run_native(
            "laika-viewer",
            options,
            Box::new(move |cc| Ok(Box::new(LaikaWorkbench::new(cc, doc)))),
        )
        .map_err(|e| format!("eframe window error: {e}"))
    }

    fn load_file_into_doc(doc: &mut Document, path: &str) -> Result<(), String> {
        open_document_path(doc, Path::new(path))
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

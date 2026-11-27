//! Native desktop `Laika Viewer` binary (`eframe` on `wgpu`).
//!
//! Usage: `cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- [scene.laika|scene.pb|mesh.obj]`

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
    use laika_viewer_io::{
        decode_session_json, decode_session_pb, import_obj_str, import_xyz_str, load_laika_archive,
    };
    use laika_viewer_model::LayerId;
    use laika_viewer_ui_egui::LaikaWorkbench;
    use serde_json::json;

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
        let bytes = std::fs::read(path).map_err(|e| format!("cannot read `{path}`: {e}"))?;
        let lower = path.to_ascii_lowercase();
        if lower.ends_with(".laika") {
            *doc = load_laika_archive(&bytes).map_err(|e| e.to_string())?;
        } else if lower.ends_with(".pb") {
            let s = decode_session_pb(&bytes).map_err(|e| e.to_string())?;
            doc.load_session(s, LayerId::DEFAULT);
        } else if lower.ends_with(".json") {
            let txt = core::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
            let s = decode_session_json(txt).map_err(|e| e.to_string())?;
            doc.load_session(s, LayerId::DEFAULT);
        } else if lower.ends_with(".obj") {
            let txt = core::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
            let m = import_obj_str(txt).map_err(|e| e.to_string())?;
            doc.add_mesh(m, "ImportedMesh").map_err(|e| e.to_string())?;
        } else if lower.ends_with(".xyz") {
            let txt = core::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
            let c = import_xyz_str(txt).map_err(|e| e.to_string())?;
            doc.add_point_cloud(c, "ImportedCloud")
                .map_err(|e| e.to_string())?;
        } else {
            return Err(format!("unsupported extension on `{path}`"));
        }
        let _ = run_by_id(doc, "view.fit", &json!({}));
        Ok(())
    }
}

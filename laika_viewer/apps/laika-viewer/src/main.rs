//! Native desktop `Laika Viewer` binary (`eframe` on `wgpu`).
//!
//! Usage:
//!   `cargo run -p laika-viewer -- [file_or_potree_dir ...] [--lit] [--arctic] [--edl <0..2>] [--point-size <px>] [--cmd "<cmd>"] [--capture <out.png>]`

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
    use eframe::egui;
    use laika_viewer_doc::Document;
    use laika_viewer_engine::{run_by_id, run_command_line};
    use laika_viewer_io::{import_into_document_path, open_document_path};
    use laika_viewer_ui_egui::LaikaWorkbench;
    use serde_json::json;
    use std::path::Path;

    const WIN_SIZE: [f32; 2] = [1360.0, 840.0];

    #[derive(Debug, Default, PartialEq)]
    pub(crate) struct DesktopArgs {
        pub paths: Vec<String>,
        pub cmds: Vec<String>,
        pub capture_png: Option<String>,
    }

    pub(crate) fn parse_args<I: IntoIterator<Item = String>>(
        iter: I,
    ) -> Result<DesktopArgs, String> {
        let mut out = DesktopArgs::default();
        let mut it = iter.into_iter();
        while let Some(arg) = it.next() {
            match arg.as_str() {
                "--arctic" => out.cmds.push("view.arctic true".into()),
                "--lit" | "--lighting" => out.cmds.push("view.lighting true".into()),
                "--unlit" => out.cmds.push("view.lighting false".into()),
                "--edl" => {
                    let v = it.next().ok_or("--edl expects a number")?;
                    out.cmds.push(format!("view.edl {v}"));
                }
                "--point-size" => {
                    let v = it.next().ok_or("--point-size expects a number")?;
                    out.cmds.push(format!("view.point_size {v}"));
                }
                "--cmd" => out.cmds.push(it.next().ok_or("--cmd expects a command")?),
                "--capture" => {
                    out.capture_png = Some(it.next().ok_or("--capture expects a PNG path")?)
                }
                s if s.starts_with('-') => return Err(format!("unknown option `{s}`")),
                path => out.paths.push(path.to_owned()),
            }
        }
        Ok(out)
    }

    pub(crate) fn build_initial_doc(cfg: &DesktopArgs) -> Result<Document, String> {
        let mut doc = Document::new();
        if cfg.paths.is_empty() {
            run_by_id(&mut doc, "doc.demo_scene", &json!({})).map_err(|e| e.to_string())?;
        } else {
            for (idx, p) in cfg.paths.iter().enumerate() {
                let path = Path::new(p);
                if idx == 0 {
                    open_document_path(&mut doc, path).map_err(|e| e.to_string())?;
                } else {
                    import_into_document_path(&mut doc, path).map_err(|e| e.to_string())?;
                }
            }
            if !cfg.paths[0].to_ascii_lowercase().ends_with(".laika") {
                let b = doc.selection_or_scene_bounds();
                if b.is_valid() {
                    let _ = doc
                        .camera
                        .fit_bounds(&b, f64::from(WIN_SIZE[0] / WIN_SIZE[1]));
                }
            }
        }
        for cmd in &cfg.cmds {
            run_command_line(&mut doc, cmd).map_err(|e| format!("`{cmd}`: {e}"))?;
        }
        Ok(doc)
    }

    pub fn run() -> Result<(), String> {
        let cfg = parse_args(std::env::args().skip(1))?;
        let doc = build_initial_doc(&cfg)?;
        let capture = cfg.capture_png;
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("Laika Viewer")
                .with_inner_size(WIN_SIZE),
            renderer: eframe::Renderer::Wgpu,
            wgpu_options: point_raster_wgpu(),
            ..Default::default()
        };
        eframe::run_native(
            "laika-viewer",
            options,
            Box::new(move |cc| {
                let app = LaikaWorkbench::new(cc, doc);
                Ok(Box::new(DesktopShell {
                    app,
                    capture,
                    frames: 0,
                }))
            }),
        )
        .map_err(|e| format!("eframe window error: {e}"))
    }

    /// Request 64-bit atomics when the adapter has them, so clouds use the one-pass compute path.
    fn point_raster_wgpu() -> eframe::egui_wgpu::WgpuConfiguration {
        use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
        use eframe::wgpu::Features;
        let mut setup = WgpuSetupCreateNew::without_display_handle();
        let base = std::sync::Arc::clone(&setup.device_descriptor);
        setup.device_descriptor = std::sync::Arc::new(move |adapter| {
            let mut desc = base(adapter);
            let int64 = Features::SHADER_INT64 | Features::SHADER_INT64_ATOMIC_MIN_MAX;
            desc.required_features |= adapter.features() & int64;
            desc
        });
        WgpuConfiguration {
            wgpu_setup: WgpuSetup::CreateNew(setup),
            ..Default::default()
        }
    }

    struct DesktopShell {
        app: LaikaWorkbench,
        capture: Option<String>,
        frames: u32,
    }

    impl eframe::App for DesktopShell {
        fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
            eframe::App::ui(&mut self.app, ui, frame);
            if self.capture.is_some() {
                self.frames = self.frames.saturating_add(1);
                ui.ctx().request_repaint();
                if self.frames >= 4
                    && let Some(path) = self.capture.take()
                {
                    let _ = self.app.execute_line(&format!("view.screenshot {path}"));
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn default_desktop_doc_starts_in_softly_lit_shaded_edges_and_applies_flags() {
            let cfg = parse_args(["--edl".into(), "0.4".into(), "--unlit".into()]).unwrap();
            let doc = build_initial_doc(&cfg).unwrap();
            assert_eq!(format!("{:?}", doc.display.style), "ShadedEdges");
            assert!(!doc.display.lighting && (doc.display.edl_strength - 0.4).abs() < 1e-5);
            let def = build_initial_doc(&DesktopArgs::default()).unwrap();
            assert!(def.display.lighting && !def.display.outlines && !def.display.shadows);
        }
    }
}

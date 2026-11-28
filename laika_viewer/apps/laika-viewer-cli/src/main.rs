//! Headless `laika-viewer-cli`: executes dotted engine commands, serves pure-Rust MCP
//! over stdio, renders offscreen WGPU PNG snapshots + Wood-style tutorial figures, and
//! compiles all 12 tutorial stages one-by-one (`verify-stages`).

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

#[cfg(not(target_arch = "wasm32"))]
mod gallery;
#[cfg(not(target_arch = "wasm32"))]
mod sheets;
#[cfg(not(target_arch = "wasm32"))]
mod verify;

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    if let Err(err) = cli::run() {
        eprintln!("laika-viewer-cli: {err}");
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}

#[cfg(not(target_arch = "wasm32"))]
mod cli {
    use laika_viewer_doc::Document;
    use laika_viewer_engine::{COMMANDS, run_by_id, run_command_line};
    use laika_viewer_io::{
        decode_session_pb, export_document_obj, load_laika_archive, save_laika_archive,
    };
    use laika_viewer_mcp::McpServer;
    use laika_viewer_model::LayerId;
    use laika_viewer_render::{RenderDevice, encode_rgba_png, render_scene_rgba8};
    use serde_json::json;
    use std::io::{self, BufRead, Write};
    use std::path::Path;

    pub fn run() -> Result<(), String> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        match args.first().map(String::as_str) {
            Some("exec") => run_exec(&args[1..]),
            Some("mcp") => run_mcp(),
            Some("schema") => run_schema(),
            Some("render-tutorials") => {
                let out = args
                    .get(1)
                    .map(String::as_str)
                    .unwrap_or("docs/screenshots/tutorials");
                let written = crate::gallery::render_all_tutorials(Path::new(out))?;
                println!("Rendered {} tutorial figures into {out}", written.len());
                Ok(())
            }
            Some("verify-stages") => crate::verify::verify_all_twelve_stages(),
            Some("-h" | "--help" | "help") | None => {
                println!(
                    "Usage:\n  \
                     laika-viewer-cli exec [--open <file>] [--cmd <line>]... [--save <out.laika>] [--export-obj <out.obj>] [--render <out.png>]\n  \
                     laika-viewer-cli mcp\n  \
                     laika-viewer-cli schema\n  \
                     laika-viewer-cli render-tutorials [out_dir]\n  \
                     laika-viewer-cli verify-stages"
                );
                Ok(())
            }
            Some(other) => Err(format!("unknown subcommand `{other}`")),
        }
    }

    fn run_exec(args: &[String]) -> Result<(), String> {
        let mut doc = Document::new();
        let mut cmds: Vec<String> = Vec::new();
        let mut save_path: Option<String> = None;
        let mut obj_path: Option<String> = None;
        let mut png_path: Option<String> = None;
        let (mut width, mut height) = (1_280_u32, 720_u32);

        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--open" => {
                    i += 1;
                    let p = args.get(i).ok_or("missing path after --open")?;
                    let bytes = std::fs::read(p).map_err(|e| e.to_string())?;
                    if p.ends_with(".laika") {
                        doc = load_laika_archive(&bytes).map_err(|e| e.to_string())?;
                    } else {
                        let s = decode_session_pb(&bytes).map_err(|e| e.to_string())?;
                        doc.load_session(s, LayerId::DEFAULT);
                    }
                }
                "--cmd" => {
                    i += 1;
                    cmds.push(args.get(i).ok_or("missing line after --cmd")?.clone());
                }
                "--save" => {
                    i += 1;
                    save_path = Some(args.get(i).ok_or("missing path after --save")?.clone());
                }
                "--export-obj" => {
                    i += 1;
                    obj_path = Some(
                        args.get(i)
                            .ok_or("missing path after --export-obj")?
                            .clone(),
                    );
                }
                "--render" => {
                    i += 1;
                    png_path = Some(args.get(i).ok_or("missing path after --render")?.clone());
                }
                "--width" => {
                    i += 1;
                    width = args
                        .get(i)
                        .ok_or("missing width")?
                        .parse()
                        .map_err(|_| "invalid --width")?;
                }
                "--height" => {
                    i += 1;
                    height = args
                        .get(i)
                        .ok_or("missing height")?
                        .parse()
                        .map_err(|_| "invalid --height")?;
                }
                other => return Err(format!("unknown exec flag `{other}`")),
            }
            i += 1;
        }

        for line in &cmds {
            let out = run_command_line(&mut doc, line).map_err(|e| e.to_string())?;
            println!(
                "{}",
                serde_json::to_string(&out).map_err(|e| e.to_string())?
            );
        }

        if let Some(p) = save_path {
            let bytes = save_laika_archive(&mut doc).map_err(|e| e.to_string())?;
            std::fs::write(&p, bytes).map_err(|e| e.to_string())?;
        }
        if let Some(p) = obj_path {
            std::fs::write(&p, export_document_obj(&doc)).map_err(|e| e.to_string())?;
        }
        if let Some(p) = png_path {
            if doc.records.is_empty() {
                let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
            }
            let rd = RenderDevice::open_headless().map_err(|e| e.to_string())?;
            let (pkt, _, _) = doc.build_scene_packet().map_err(|e| e.to_string())?;
            let rgba = render_scene_rgba8(
                &rd,
                &pkt,
                &doc.camera,
                &doc.cplane,
                width,
                height,
                doc.theme.viewport_bg,
                doc.display.style,
                doc.display.opacity,
                doc.display.section_plane,
                None,
                doc.display.show_grid,
            )
            .map_err(|e| e.to_string())?;
            let png = encode_rgba_png(width, height, &rgba).map_err(|e| e.to_string())?;
            std::fs::write(&p, png).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn run_mcp() -> Result<(), String> {
        let mut srv = McpServer::default();
        let stdin = io::stdin();
        let mut stdout = io::stdout().lock();
        for line in stdin.lock().lines() {
            let line = line.map_err(|e| e.to_string())?;
            if line.trim().is_empty() {
                continue;
            }
            if let Some(reply) = srv.handle_line(&line) {
                writeln!(stdout, "{reply}").map_err(|e| e.to_string())?;
                stdout.flush().map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    fn run_schema() -> Result<(), String> {
        let list: Vec<_> = COMMANDS
            .iter()
            .map(|c| {
                json!({
                    "id": c.id,
                    "label": c.label,
                    "summary": c.summary,
                    "schema": c.json_schema(),
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?
        );
        Ok(())
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod architecture_tests {
    use std::path::Path;

    #[test]
    fn lower_crates_never_depend_on_higher_layers_or_ui_toolkits() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let rules: &[(&str, &[&str])] = &[
            (
                "crates/model/Cargo.toml",
                &[
                    "laika_rs",
                    "wgpu",
                    "egui",
                    "eframe",
                    "winit",
                    "rfd",
                    "laika-viewer-",
                ],
            ),
            (
                "crates/geometry/Cargo.toml",
                &[
                    "wgpu",
                    "egui",
                    "eframe",
                    "winit",
                    "rfd",
                    "laika-viewer-mesh",
                    "laika-viewer-render",
                    "laika-viewer-doc",
                    "laika-viewer-io",
                    "laika-viewer-engine",
                    "laika-viewer-ui",
                ],
            ),
            (
                "crates/mesh/Cargo.toml",
                &[
                    "wgpu",
                    "egui",
                    "eframe",
                    "winit",
                    "rfd",
                    "laika-viewer-geometry",
                    "laika-viewer-render",
                    "laika-viewer-doc",
                ],
            ),
            (
                "crates/render/Cargo.toml",
                &[
                    "egui",
                    "eframe",
                    "winit",
                    "rfd",
                    "laika-viewer-doc",
                    "laika-viewer-io",
                    "laika-viewer-engine",
                    "laika-viewer-ui",
                ],
            ),
            (
                "crates/doc/Cargo.toml",
                &[
                    "egui",
                    "eframe",
                    "winit",
                    "rfd",
                    "laika-viewer-io",
                    "laika-viewer-engine",
                    "laika-viewer-ui",
                ],
            ),
            (
                "crates/io/Cargo.toml",
                &[
                    "egui",
                    "eframe",
                    "winit",
                    "rfd",
                    "laika-viewer-engine",
                    "laika-viewer-ui",
                ],
            ),
            (
                "crates/engine/Cargo.toml",
                &[
                    "egui",
                    "eframe",
                    "winit",
                    "rfd",
                    "laika-viewer-ui",
                    "laika-viewer-mcp",
                ],
            ),
        ];
        for (manifest_rel, forbidden) in rules {
            let content = std::fs::read_to_string(root.join(manifest_rel)).unwrap();
            let after_deps = content.split("[dependencies]").nth(1).unwrap_or("");
            let deps_section = after_deps
                .split("[dev-dependencies]")
                .next()
                .unwrap_or(after_deps);
            for bad in *forbidden {
                assert!(
                    !deps_section.contains(bad),
                    "{manifest_rel} violates AGENTS.md layer boundary by referencing `{bad}`"
                );
            }
        }
    }
}

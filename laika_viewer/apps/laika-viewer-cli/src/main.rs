//! Headless `laika-viewer-cli`: executes dotted engine commands, serves pure-Rust MCP
//! over stdio, renders offscreen WGPU PNG snapshots + Wood-style tutorial figures, and
//! compiles all 12 tutorial stages one-by-one (`verify-stages`).

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

#[cfg(not(target_arch = "wasm32"))]
mod audit;
#[cfg(not(target_arch = "wasm32"))]
mod gallery;
#[cfg(not(target_arch = "wasm32"))]
mod render_pb;
#[cfg(not(target_arch = "wasm32"))]
mod scenes;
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
    use laika_viewer_geometry::GizmoHandle;
    use laika_viewer_io::{
        decode_session_json, decode_session_pb, export_document_obj, import_obj_str,
        import_xyz_str, load_laika_archive, save_laika_archive,
    };
    use laika_viewer_mcp::McpServer;
    use laika_viewer_model::LayerId;
    use laika_viewer_render::{
        GizmoDrawState, RenderDevice, encode_rgba_png, render_scene_rgba8_ao,
    };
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
            Some("render-pb") => crate::render_pb::run_render_pb(&args[1..]),
            Some("verify-stages") => crate::verify::verify_all_twelve_stages(),
            Some("-h" | "--help" | "help") | None => {
                println!(
                    "Usage:\n  \
                     laika-viewer-cli exec [--open <file>] [--cmd <line>]... [--save <out.laika>] [--export-obj <out.obj>] [--render <out.png>]\n  \
                     laika-viewer-cli render-pb <out.png|out.ppm> <in.pb>\n  \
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
        let (mut save_path, mut obj_path, mut png_path) = (None, None, None);
        let (mut width, mut height) = (1_280_u32, 720_u32);
        let (mut show_gizmo, mut gizmo_handle) = (false, None);

        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--open" => {
                    i += 1;
                    let p = args.get(i).ok_or("missing path after --open")?;
                    load_cli_input(&mut doc, p)?;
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
                        .map_err(|_| "bad --width")?;
                }
                "--height" => {
                    i += 1;
                    height = args
                        .get(i)
                        .ok_or("missing height")?
                        .parse()
                        .map_err(|_| "bad --height")?;
                }
                "--gizmo" => show_gizmo = true,
                "--gizmo-handle" => {
                    i += 1;
                    let id: u32 = args
                        .get(i)
                        .ok_or("missing id after --gizmo-handle")?
                        .parse()
                        .map_err(|_| "bad --gizmo-handle id")?;
                    gizmo_handle = GizmoHandle::from_shader_id(id);
                    show_gizmo = true;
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
            write_with_dirs(&p, &bytes)?;
        }
        if let Some(p) = obj_path {
            write_with_dirs(&p, export_document_obj(&doc).as_bytes())?;
        }
        if let Some(p) = png_path {
            if doc.records.is_empty() {
                let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
            }
            let rd = RenderDevice::open_headless().map_err(|e| e.to_string())?;
            let (pkt, _, _) = doc.build_scene_packet().map_err(|e| e.to_string())?;
            let gs = show_gizmo
                .then(|| doc.active_gizmo())
                .flatten()
                .map(|gizmo| GizmoDrawState {
                    gizmo,
                    active_handle: gizmo_handle,
                });
            let rgba = render_scene_rgba8_ao(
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
                gs.as_ref(),
                doc.display.show_grid,
                doc.display.uses_ao(),
            )
            .map_err(|e| e.to_string())?;
            let png = encode_rgba_png(width, height, &rgba).map_err(|e| e.to_string())?;
            write_with_dirs(&p, &png)?;
        }
        Ok(())
    }

    fn write_with_dirs(path: &str, bytes: &[u8]) -> Result<(), String> {
        if let Some(parent) = Path::new(path).parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(path, bytes).map_err(|e| e.to_string())
    }

    fn load_cli_input(doc: &mut Document, path: &str) -> Result<(), String> {
        let bytes = std::fs::read(path).map_err(|e| format!("cannot read `{path}`: {e}"))?;
        let lower = path.to_ascii_lowercase();
        if lower.ends_with(".laika") {
            *doc = load_laika_archive(&bytes).map_err(|e| e.to_string())?;
        } else if lower.ends_with(".pb") {
            doc.load_session(
                decode_session_pb(&bytes).map_err(|e| e.to_string())?,
                LayerId::DEFAULT,
            );
        } else if lower.ends_with(".json") {
            let txt = core::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
            doc.load_session(
                decode_session_json(txt).map_err(|e| e.to_string())?,
                LayerId::DEFAULT,
            );
        } else if lower.ends_with(".obj") {
            let txt = core::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
            doc.add_mesh(import_obj_str(txt).map_err(|e| e.to_string())?, "Mesh")
                .map_err(|e| e.to_string())?;
        } else if lower.ends_with(".xyz") {
            let txt = core::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
            doc.add_point_cloud(import_xyz_str(txt).map_err(|e| e.to_string())?, "Cloud")
                .map_err(|e| e.to_string())?;
        } else {
            return Err(format!("unsupported file extension on `{path}`"));
        }
        Ok(())
    }

    fn run_mcp() -> Result<(), String> {
        let mut srv = McpServer::default();
        let stdin = io::stdin();
        let mut stdout = io::stdout().lock();
        for line in stdin.lock().lines() {
            let line = line.map_err(|e| e.to_string())?;
            if !line.trim().is_empty()
                && let Some(reply) = srv.handle_line(&line)
            {
                writeln!(stdout, "{reply}").map_err(|e| e.to_string())?;
                stdout.flush().map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    fn run_schema() -> Result<(), String> {
        let list: Vec<_> = COMMANDS
            .iter()
            .map(|c| json!({ "id": c.id, "label": c.label, "summary": c.summary, "schema": c.json_schema() }))
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?
        );
        Ok(())
    }
}

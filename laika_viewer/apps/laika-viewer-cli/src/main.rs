//! Headless `laika-viewer-cli`: executes dotted commands & JSON ops (`exec`), serves
//! pure-Rust MCP over stdio (`mcp` / `serve`), inspects & converts scenes (`inspect`,
//! `convert`), renders WGPU stills + tutorial galleries, and runs `verify-stages`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

#[cfg(not(target_arch = "wasm32"))]
mod audit;
#[cfg(not(target_arch = "wasm32"))]
mod cli_ops;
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
    use crate::cli_ops::{load_cli_input, run_convert, run_exec, run_inspect};
    use laika_viewer_engine::COMMANDS;
    use laika_viewer_mcp::McpServer;
    use serde_json::json;
    use std::io::{self, BufRead, Write};
    use std::path::Path;

    pub fn run() -> Result<(), String> {
        let args: Vec<String> = std::env::args().skip(1).collect();
        match args.first().map(String::as_str) {
            Some("exec") => run_exec(&args[1..]),
            Some("mcp" | "serve") => run_mcp(&args[1..]),
            Some("inspect") => run_inspect(&args[1..]),
            Some("convert") => run_convert(&args[1..]),
            Some("schema") => run_schema(),
            Some("render-tutorials") => {
                let out = args
                    .get(1)
                    .map(String::as_str)
                    .unwrap_or("target/tutorials");
                let written = crate::gallery::render_all_tutorials(Path::new(out))?;
                println!("Rendered {} tutorial figures into {out}", written.len());
                Ok(())
            }
            Some("render-pb") => crate::render_pb::run_render_pb(&args[1..]),
            Some("verify-stages") => crate::verify::verify_all_thirteen_stages(),
            Some("-h" | "--help" | "help") | None => {
                println!(
                    "Usage:\n  \
                     laika-viewer-cli exec [<file>...] [--open <file>] [--cmd <line>]... [--op <json>]... [--save <out.laika>] [--export-obj <out.obj>] [--render <out.png|out.ppm>]\n  \
                     laika-viewer-cli inspect <file>\n  \
                     laika-viewer-cli convert <in> <out.laika|out.session|out.obj>\n  \
                     laika-viewer-cli render-pb <out.png|out.ppm> <in.pb>\n  \
                     laika-viewer-cli mcp [--open <file>]\n  \
                     laika-viewer-cli serve [--stdio] [--open <file>]\n  \
                     laika-viewer-cli schema\n  \
                     laika-viewer-cli render-tutorials [out_dir]\n  \
                     laika-viewer-cli verify-stages"
                );
                Ok(())
            }
            Some(other) => Err(format!("unknown subcommand `{other}`")),
        }
    }

    fn run_mcp(args: &[String]) -> Result<(), String> {
        let mut srv = McpServer::default();
        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--stdio" => {}
                "--open" => {
                    i += 1;
                    let p = args.get(i).ok_or("missing path after --open")?;
                    load_cli_input(&mut srv.doc, p, true)?;
                }
                s if !s.starts_with('-') => load_cli_input(&mut srv.doc, s, true)?,
                other => return Err(format!("unknown mcp/serve flag `{other}`")),
            }
            i += 1;
        }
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

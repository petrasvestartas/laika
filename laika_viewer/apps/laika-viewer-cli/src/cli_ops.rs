//! Headless batch operations (`exec`, `inspect`, `convert`) with interleaved `--cmd`
//! and `--op` JSON execution, positional file loading, and PNG / binary `P6` PPM output.

use laika_viewer_doc::Document;
use laika_viewer_engine::{CommandOutput, run_by_id, run_command_line, save_canonical_laika};
use laika_viewer_geometry::GizmoHandle;
use laika_viewer_io::{
    export_document_obj, import_into_document_path, is_archive_name, open_document_path,
};
use laika_viewer_render::{
    GizmoDrawState, RenderDevice, encode_rgba_png, render_scene_with_options,
};
use serde_json::{Map, Value, json};
use std::path::Path;

pub fn run_exec(args: &[String]) -> Result<(), String> {
    let mut doc = Document::new();
    let (mut save_path, mut obj_path, mut render_path) = (None, None, None);
    let (mut width, mut height) = (1_280_u32, 720_u32);
    let (mut show_gizmo, mut gizmo_handle) = (false, None);
    let (mut had_inputs, mut opened_any) = (false, false);

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--open" => {
                i += 1;
                let p = args.get(i).ok_or("missing path after --open")?;
                load_cli_input(&mut doc, p, true)?;
                (had_inputs, opened_any) = (true, true);
            }
            "--cmd" => {
                i += 1;
                let line = args.get(i).ok_or("missing line after --cmd")?;
                let out = run_command_line(&mut doc, line).map_err(|e| e.to_string())?;
                print_output(&out)?;
                had_inputs = true;
            }
            "--op" => {
                i += 1;
                let raw = args.get(i).ok_or("missing JSON after --op")?;
                let out = exec_op_json(&mut doc, raw)?;
                print_output(&out)?;
                had_inputs = true;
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
                render_path = Some(args.get(i).ok_or("missing path after --render")?.clone());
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
            s if !s.starts_with('-') => {
                load_cli_input(&mut doc, s, !opened_any)?;
                (had_inputs, opened_any) = (true, true);
            }
            other => return Err(format!("unknown exec flag `{other}`")),
        }
        i += 1;
    }

    if let Some(p) = save_path {
        let bytes = save_canonical_laika(&mut doc).map_err(|e| e.to_string())?;
        write_with_dirs(&p, &bytes)?;
    }
    if let Some(p) = obj_path {
        write_with_dirs(&p, export_document_obj(&doc).as_bytes())?;
    }
    if let Some(p) = render_path {
        if !had_inputs && doc.records.is_empty() {
            let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
        }
        render_to_file(&doc, &p, width, height, show_gizmo, gizmo_handle)?;
    }
    Ok(())
}

/// Value of the first of `keys` that `obj` has.
fn first_value<'a>(obj: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a Value> {
    for key in keys {
        if let Some(value) = obj.get(*key) {
            return Some(value);
        }
    }
    None
}

pub fn exec_op_json(doc: &mut Document, raw: &str) -> Result<CommandOutput, String> {
    let parsed: Value = serde_json::from_str(raw).map_err(|e| format!("bad --op JSON: {e}"))?;
    let obj = parsed
        .as_object()
        .ok_or("--op payload must be a JSON object")?;
    let name_value = first_value(obj, &["id", "cmd", "op"]);
    let raw_name = name_value
        .and_then(Value::as_str)
        .ok_or("--op object requires `id`, `cmd`, or `op`")?;
    let canonical = if raw_name.contains('.') {
        raw_name.to_owned()
    } else {
        raw_name.replacen('_', ".", 1)
    };
    let arguments = first_value(obj, &["arguments", "args"]);
    if canonical == "command.run" {
        let mut line_value = obj.get("line");
        if line_value.is_none() {
            line_value = arguments.and_then(|a| a.get("line"));
        }
        let line = line_value
            .and_then(Value::as_str)
            .ok_or("command.run requires `line`")?;
        return run_command_line(doc, line).map_err(|e| e.to_string());
    }
    let op_args = if let Some(nested) = arguments
        && nested.is_object()
    {
        nested.clone()
    } else {
        let mut rest = Map::new();
        for (k, v) in obj {
            if !matches!(k.as_str(), "id" | "cmd" | "op") {
                rest.insert(k.clone(), v.clone());
            }
        }
        Value::Object(rest)
    };
    run_by_id(doc, &canonical, &op_args).map_err(|e| e.to_string())
}

pub fn run_inspect(args: &[String]) -> Result<(), String> {
    let path = args.first().ok_or("usage: inspect <file>")?;
    let mut doc = Document::new();
    load_cli_input(&mut doc, path, true)?;
    let b = doc.selection_or_scene_bounds();
    let bounds_mm = b.is_valid().then(|| {
        let (lo, hi) = (b.min_point(), b.max_point());
        json!({ "min": [lo[0], lo[1], lo[2]], "max": [hi[0], hi[1], hi[2]] })
    });
    let summary = json!({
        "path": path,
        "object_count": doc.records.len(),
        "layer_count": doc.layers.len(),
        "layers": doc.layers,
        "bounds_mm": bounds_mm,
        "objects": doc.records,
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&summary).map_err(|e| e.to_string())?
    );
    Ok(())
}

pub fn run_convert(args: &[String]) -> Result<(), String> {
    let src = args
        .first()
        .ok_or("usage: convert <in> <out.laika|out.obj>")?;
    let dst = args
        .get(1)
        .ok_or("usage: convert <in> <out.laika|out.obj>")?;
    let mut doc = Document::new();
    load_cli_input(&mut doc, src, true)?;
    if dst.to_ascii_lowercase().ends_with(".obj") {
        write_with_dirs(dst, export_document_obj(&doc).as_bytes())
    } else if is_archive_name(dst) {
        let bytes = save_canonical_laika(&mut doc).map_err(|e| e.to_string())?;
        write_with_dirs(dst, &bytes)
    } else {
        Err(format!(
            "unsupported convert output `{dst}` (expected .laika, .session, or .obj)"
        ))
    }
}

pub fn load_cli_input(doc: &mut Document, path: &str, as_open: bool) -> Result<(), String> {
    let path = Path::new(path);
    if as_open {
        open_document_path(doc, path).map_err(|e| e.to_string())?;
    } else {
        import_into_document_path(doc, path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn print_output(out: &CommandOutput) -> Result<(), String> {
    println!("{}", serde_json::to_string(out).map_err(|e| e.to_string())?);
    Ok(())
}

fn render_to_file(
    doc: &Document,
    path: &str,
    width: u32,
    height: u32,
    show_gizmo: bool,
    gizmo_handle: Option<GizmoHandle>,
) -> Result<(), String> {
    let rd = RenderDevice::open_headless().map_err(|e| e.to_string())?;
    let (pkt, _, _) = doc.build_scene_packet().map_err(|e| e.to_string())?;
    let mut gizmo_state = None;
    if show_gizmo && let Some(gizmo) = doc.active_gizmo() {
        gizmo_state = Some(GizmoDrawState {
            gizmo,
            active_handle: gizmo_handle,
        });
    }
    let opts = doc.display.to_render_options();
    let rgba = render_scene_with_options(
        &rd,
        &pkt,
        &doc.camera,
        &doc.cplane,
        width,
        height,
        doc.theme.viewport_bg,
        &opts,
        gizmo_state.as_ref(),
    )
    .map_err(|e| e.to_string())?;
    let bytes = if path.to_ascii_lowercase().ends_with(".ppm") {
        let mut ppm = format!("P6\n{width} {height}\n255\n").into_bytes();
        ppm.reserve((width as usize) * (height as usize) * 3);
        for &[r, g, b, _] in rgba.as_chunks::<4>().0 {
            ppm.extend_from_slice(&[r, g, b]);
        }
        ppm
    } else {
        encode_rgba_png(width, height, &rgba).map_err(|e| e.to_string())?
    };
    write_with_dirs(path, &bytes)
}

fn write_with_dirs(path: &str, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = Path::new(path).parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

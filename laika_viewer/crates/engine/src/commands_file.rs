//! File Open / Save / Import / Export (`.laika`, `.pb`, `.pb.gz`, `.json`, `.obj`, `.xyz`,
//! `.yaml`) and Viewport Screenshot (`view.screenshot`) engine commands.

use crate::spec::{CommandOutput, ParamSpec};
use laika_viewer_doc::Document;
#[cfg(not(target_arch = "wasm32"))]
use laika_viewer_io::open_document_path;
use laika_viewer_io::{
    decode_base64_bounded, export_document_obj, import_into_document_bytes, open_document_bytes,
};
#[cfg(not(target_arch = "wasm32"))]
use laika_viewer_model::Error;
use laika_viewer_model::{EntityId, Result};
use serde_json::{Value, json};

pub const P_FILE_SAVE: &[ParamSpec] = &[ParamSpec::opt("path", "string", "Output .laika path")];
pub const P_EXPORT_OBJ: &[ParamSpec] = &[ParamSpec::opt("path", "string", "Output .obj path")];
pub const P_FILE_IO: &[ParamSpec] = &[
    ParamSpec::opt(
        "path",
        "string",
        "File path (.laika|.pb|.gz|.json|.obj|.xyz|.yaml)",
    ),
    ParamSpec::opt("content", "string", "Inline UTF-8 or base64 payload"),
    ParamSpec::opt("format", "string", "Format hint (laika|pb|json|obj|xyz)"),
];
pub const P_SCREENSHOT: &[ParamSpec] = &[
    ParamSpec::opt("path", "string", "Output PNG or binary P6 PPM path"),
    ParamSpec::opt("width", "u64", "Viewport width px (default 1280)"),
    ParamSpec::opt("height", "u64", "Viewport height px (default 720)"),
];

fn ok_data(id: &str, msg: impl Into<String>, data: Value) -> Result<CommandOutput> {
    Ok(CommandOutput::ok(id, msg, data))
}

fn ok_ids(
    id: &str,
    msg: impl Into<String>,
    created: Vec<EntityId>,
    data: Value,
) -> Result<CommandOutput> {
    Ok(CommandOutput::with_created(id, msg, created, data))
}

pub fn cmd_file_save(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let b = crate::canonical_laika::save_canonical_laika(doc)?;
    save_or_download("file.save", "scene.laika", "application/json", b, args)
}

pub fn cmd_file_export_obj(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let b = export_document_obj(doc).into_bytes();
    save_or_download("file.export_obj", "scene.obj", "text/plain", b, args)
}

pub fn cmd_file_open(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    open_or_import(doc, args, true)
}

pub fn cmd_file_import(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    open_or_import(doc, args, false)
}

fn save_or_download(
    id: &str,
    fb: &str,
    mime: &str,
    bytes: Vec<u8>,
    args: &Value,
) -> Result<CommandOutput> {
    let (len, path_opt) = (bytes.len(), arg_str(args, "path"));
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(p) = path_opt {
        write_with_dirs(p, &bytes)?;
        let d = json!({ "path": p, "bytes": len });
        return ok_data(id, format!("Wrote `{p}` ({len} bytes)"), d);
    }
    let name = filename_or(path_opt, fb);
    let content = String::from_utf8(bytes).unwrap_or_default();
    let d = json!({ "ui_action": "download_text", "filename": name, "mime": mime, "bytes": len, "content": content });
    ok_data(id, format!("Prepared `{name}` ({len} bytes)"), d)
}

fn open_or_import(doc: &mut Document, args: &Value, is_open: bool) -> Result<CommandOutput> {
    let id = if is_open { "file.open" } else { "file.import" };
    let (path_opt, content_opt, fmt_opt) = (
        arg_str(args, "path"),
        arg_str(args, "content"),
        arg_str(args, "format"),
    );
    if let Some(raw) = content_opt {
        let vname = virtual_name(path_opt, fmt_opt, "inline.json");
        let bytes = inline_bytes(&vname, raw)?;
        doc.snapshot_for_undo();
        let (msg, ids) = if is_open {
            (
                open_document_bytes(doc, &vname, &bytes)?,
                doc.records.iter().map(|r| r.id).collect(),
            )
        } else {
            import_into_document_bytes(doc, &vname, &bytes)?
        };
        return ok_ids(id, msg, ids, json!({ "objects": doc.records.len() }));
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(p) = path_opt {
        let path = std::path::Path::new(p);
        if !path.exists() {
            return Err(Error::io(format!("file not found: `{p}`")));
        }
        doc.snapshot_for_undo();
        let (msg, ids) = if is_open {
            (
                open_document_path(doc, path)?,
                doc.records.iter().map(|r| r.id).collect(),
            )
        } else {
            laika_viewer_io::import_into_document_path(doc, path)?
        };
        let data = json!({ "path": p, "objects": doc.records.len() });
        return ok_ids(id, msg, ids, data);
    }
    #[cfg(target_arch = "wasm32")]
    if is_open && let Some(url) = path_opt {
        let data = json!({ "ui_action": "open_url", "url": url });
        return ok_data(id, format!("Opening `{url}`..."), data);
    }
    let action = if is_open { "pick_open" } else { "pick_import" };
    ok_data(
        id,
        format!("Choose file ({action})..."),
        json!({ "ui_action": action }),
    )
}

pub fn cmd_view_screenshot(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let (w, h, path_opt) = (
        arg_dim(args, "width", 1_280),
        arg_dim(args, "height", 720),
        arg_str(args, "path"),
    );
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(p) = path_opt {
        use laika_viewer_render::{RenderDevice, encode_rgba_png, render_scene_with_options};
        let rd = RenderDevice::open_headless()?;
        let (pkt, _, _) = doc.build_scene_packet()?;
        let rgba = render_scene_with_options(
            &rd,
            &pkt,
            &doc.camera,
            &doc.cplane,
            w,
            h,
            doc.theme.viewport_bg,
            &doc.display.to_render_options(),
            None,
        )?;
        let encoded = if p.to_ascii_lowercase().ends_with(".ppm") {
            encode_rgba_ppm(w, h, &rgba)
        } else {
            encode_rgba_png(w, h, &rgba)?
        };
        write_with_dirs(p, &encoded)?;
        let data = json!({ "path": p, "bytes": encoded.len() });
        return ok_data("view.screenshot", format!("Rendered `{p}`"), data);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = doc;
    let name = filename_or(path_opt, "laika-viewport.png");
    let data = json!({ "ui_action": "screenshot", "filename": name, "width": w, "height": h });
    ok_data("view.screenshot", format!("Capturing `{name}`..."), data)
}

fn arg_dim(args: &Value, key: &str, default: u64) -> u32 {
    let pixels = args.get(key).and_then(Value::as_u64).unwrap_or(default);
    pixels.clamp(64, 4_096) as u32
}

fn arg_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    let text = args.get(key).and_then(Value::as_str)?.trim();
    if text.is_empty() { None } else { Some(text) }
}

fn filename_or(path: Option<&str>, fallback: &str) -> String {
    let ext = fallback.rfind('.').map(|i| &fallback[i..]).unwrap_or("");
    let mut raw = fallback;
    if let Some(path) = path
        && let Some(last_part) = path.rsplit(['/', '\\']).next()
        && !last_part.is_empty()
    {
        raw = last_part;
    }
    if raw.to_ascii_lowercase().ends_with(ext) {
        raw.to_owned()
    } else {
        format!("{raw}{ext}")
    }
}

fn virtual_name(path: Option<&str>, fmt: Option<&str>, fallback: &str) -> String {
    match (path, fmt) {
        (Some(p), _) => p.to_owned(),
        (None, Some(f)) => format!("inline.{}", f.trim_start_matches('.')),
        (None, None) => fallback.to_owned(),
    }
}

fn inline_bytes(vname: &str, raw: &str) -> Result<Vec<u8>> {
    let l = vname.to_ascii_lowercase();
    if l.ends_with(".pb") || l.ends_with(".pb.gz") || l.ends_with(".gz") {
        decode_base64_bounded(raw)
    } else {
        Ok(raw.as_bytes().to_vec())
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn encode_rgba_ppm(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let header = format!("P6\n{w} {h}\n255\n");
    let mut out = Vec::with_capacity(header.len() + (w as usize) * (h as usize) * 3);
    out.extend_from_slice(header.as_bytes());
    for &[r, g, b, _] in rgba.as_chunks::<4>().0 {
        out.extend_from_slice(&[r, g, b]);
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
fn write_with_dirs(path: &str, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = std::path::Path::new(path).parent()
        && !dir.as_os_str().is_empty()
    {
        std::fs::create_dir_all(dir).map_err(|e| Error::io(e.to_string()))?;
    }
    std::fs::write(path, bytes).map_err(|e| Error::io(format!("cannot write `{path}`: {e}")))
}

#[cfg(test)]
mod tests {
    use crate::{parse::run_command_line, registry::run_by_id};
    use laika_viewer_doc::Document;
    use serde_json::json;

    #[test]
    fn save_open_import_and_export_commands_preserve_layers_and_undo() {
        let mut doc = Document::new();
        run_command_line(&mut doc, "box 100 100 100").unwrap();
        let archive = run_command_line(&mut doc, "save").unwrap().data["content"].clone();
        let obj = run_command_line(&mut doc, "export").unwrap().data["content"].clone();
        assert!(obj.as_str().unwrap().contains("\nf "));
        run_command_line(&mut doc, "layer.create Imported").unwrap();
        let imp = run_by_id(
            &mut doc,
            "file.import",
            &json!({ "format": "obj", "content": obj }),
        )
        .unwrap();
        assert_eq!((imp.created.len(), doc.records.len()), (1, 2));
        run_command_line(&mut doc, "undo").unwrap();
        assert_eq!(doc.records.len(), 1);
        run_by_id(
            &mut doc,
            "file.open",
            &json!({ "format": "laika", "content": archive }),
        )
        .unwrap();
        assert_eq!(doc.records.len(), 1);
    }
}

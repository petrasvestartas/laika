//! Headless `.pb` session renderer for Wood documentation stills and assembly GIFs.

use laika_viewer_doc::Document;
use laika_viewer_engine::run_by_id;
use laika_viewer_io::decode_session_pb;
use laika_viewer_model::{LayerId, Rgba8};
use laika_viewer_render::{DisplayStyle, RenderDevice, encode_rgba_png, render_scene_rgba8};
use serde_json::json;

pub fn run_render_pb(args: &[String]) -> Result<(), String> {
    let out_path = args
        .first()
        .ok_or("usage: render-pb <out.png|out.ppm> <in.pb>")?;
    let pb_path = args
        .get(1)
        .ok_or("usage: render-pb <out.png|out.ppm> <in.pb>")?;
    let bytes = std::fs::read(pb_path).map_err(|e| e.to_string())?;
    let session = decode_session_pb(&bytes).map_err(|e| e.to_string())?;
    let mut doc = Document::new();
    doc.load_session(session, LayerId::DEFAULT);

    let width: u32 = std::env::var("VIEWER_W")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1_920);
    let height: u32 = std::env::var("VIEWER_H")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1_280);
    let opacity: f32 = std::env::var("VIEWER_OPACITY")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.0);
    let no_grid = std::env::var("VIEWER_NO_GRID").ok().as_deref() == Some("1");
    let view = std::env::var("VIEWER_VIEW").unwrap_or_else(|_| "iso".to_owned());
    let preset = match view.to_ascii_lowercase().as_str() {
        "top" => "top",
        "front" => "front",
        "right" => "right",
        "back" => "back",
        "left" => "left",
        _ => "isometric",
    };
    let outlines = std::env::var("VIEWER_OUTLINES").ok().as_deref() != Some("0");

    doc.display.show_grid = !no_grid;
    doc.display.opacity = opacity;
    doc.display.style = if opacity < 0.99 {
        DisplayStyle::XRay
    } else if outlines {
        DisplayStyle::ShadedEdges
    } else {
        DisplayStyle::Arctic
    };
    doc.theme.viewport_bg = Rgba8::rgb(247, 247, 247);
    doc.camera.orthographic = !view.eq_ignore_ascii_case("eye");
    let _ = run_by_id(&mut doc, "view.standard", &json!({ "preset": preset }));
    if view.eq_ignore_ascii_case("bottom") {
        doc.camera.yaw_rad = 0.0;
        doc.camera.pitch_rad = -1.560;
    }
    let (pkt, bounds, _) = doc.build_scene_packet().map_err(|e| e.to_string())?;
    if bounds.is_valid() {
        let _ = doc
            .camera
            .fit_bounds(&bounds, f64::from(width) / f64::from(height).max(1.0));
    }
    if let Ok(target_str) = std::env::var("VIEWER_TARGET") {
        let parts: Vec<f64> = target_str
            .split(',')
            .filter_map(|s| s.trim().parse::<f64>().ok())
            .collect();
        if parts.len() == 3 {
            doc.camera.target_m = [parts[0] / 1_000.0, parts[1] / 1_000.0, parts[2] / 1_000.0];
        }
    }

    let rd = RenderDevice::open_headless().map_err(|e| e.to_string())?;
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

    if let Some(parent) = std::path::Path::new(out_path).parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if out_path.ends_with(".ppm") {
        let mut ppm = format!("P6\n{width} {height}\n255\n").into_bytes();
        ppm.reserve((width as usize) * (height as usize) * 3);
        for px in rgba.as_chunks::<4>().0 {
            ppm.extend_from_slice(&px[..3]);
        }
        std::fs::write(out_path, ppm).map_err(|e| e.to_string())?;
    } else {
        let png = encode_rgba_png(width, height, &rgba).map_err(|e| e.to_string())?;
        std::fs::write(out_path, png).map_err(|e| e.to_string())?;
    }
    Ok(())
}

//! Headless `.pb` session renderer for Wood documentation stills and assembly GIFs.

use laika_viewer_doc::Document;
use laika_viewer_engine::run_by_id;
use laika_viewer_io::decode_session_pb;
use laika_viewer_model::{LayerId, Rgba8};
use laika_viewer_render::{DisplayStyle, RenderDevice, encode_rgba_png, render_scene_with_options};
use serde_json::json;

pub fn run_render_pb(args: &[String]) -> Result<(), String> {
    let out_path = args
        .first()
        .ok_or("usage: render-pb <out.png|out.ppm> <in.pb>")?;
    let pb_path = args
        .get(1)
        .ok_or("usage: render-pb <out.png|out.ppm> <in.pb>")?;
    let file_bytes = std::fs::read(pb_path).map_err(|e| e.to_string())?;
    let session = decode_session_pb(&file_bytes).map_err(|e| e.to_string())?;
    let mut doc = Document::new();
    doc.load_session(session, LayerId::DEFAULT);

    let env_u32 = |k, d| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let env_on = |k| {
        std::env::var(k).ok().is_some_and(|v| {
            v != "0" && !v.eq_ignore_ascii_case("off") && !v.eq_ignore_ascii_case("false")
        })
    };
    let (width, height) = (env_u32("VIEWER_W", 1_920), env_u32("VIEWER_H", 1_280));
    let opacity: f32 = std::env::var("VIEWER_OPACITY")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.0);
    let no_grid = std::env::var("VIEWER_NO_GRID").ok().as_deref() == Some("1");
    let arctic = env_on("VIEWER_ARCTIC");
    let outlines_off = std::env::var("VIEWER_OUTLINES").ok().as_deref() == Some("0");
    let view = std::env::var("VIEWER_VIEW").unwrap_or_else(|_| "iso".to_owned());
    let preset = match view.to_ascii_lowercase().as_str() {
        "top" => "top",
        "front" => "front",
        "right" => "right",
        "back" => "back",
        "left" => "left",
        _ => "isometric",
    };

    doc.display.show_grid = !no_grid;
    doc.display.opacity = opacity;
    doc.display.style = if opacity < 0.99 {
        DisplayStyle::XRay
    } else if arctic {
        DisplayStyle::Arctic
    } else {
        DisplayStyle::ShadedEdges
    };
    doc.display.outlines = (arctic || env_on("VIEWER_OUTLINES")) && !outlines_off;
    if env_on("VIEWER_LIT") {
        doc.display.lighting = true;
    } else if std::env::var("VIEWER_LIT").is_ok() {
        doc.display.lighting = false;
    }
    if let Ok(s) = std::env::var("VIEWER_EDL")
        && let Ok(v) = s.parse::<f32>()
        && v.is_finite()
    {
        doc.display.edl_strength = v.clamp(0.0, 4.0);
    }
    if std::env::var("VIEWER_GROUND").ok().as_deref() == Some("0") {
        doc.display.ground_shadow = false;
    }
    doc.theme.viewport_bg = Rgba8::rgb(247, 247, 247);
    doc.camera.orthographic = !view.eq_ignore_ascii_case("eye") && !env_on("VIEWER_PERSP");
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
        None,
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

#[cfg(test)]
mod tests {
    use crate::cli_ops::run_exec;
    use std::path::PathBuf;

    #[test]
    fn exec_renders_the_realistic_display_style_to_png() {
        if laika_viewer_render::RenderDevice::open_headless().is_err() {
            return;
        }
        let out = std::env::var_os("CARGO_TARGET_DIR")
            .map_or_else(
                || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target"),
                PathBuf::from,
            )
            .join("cli-realistic");
        let mut pngs = Vec::new();
        for style in ["shaded", "realistic"] {
            let path = out.join(format!("{style}.png")).display().to_string();
            let args = ["--cmd", "solid.box 0,0,0 300 200 250", "--cmd", "view.fit"];
            let mut args: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
            let style_cmd = format!("view.display_mode {style}");
            args.extend(
                [
                    "--cmd", &style_cmd, "--width", "320", "--height", "200", "--render", &path,
                ]
                .map(str::to_owned),
            );
            run_exec(&args).unwrap();
            pngs.push(std::fs::read(&path).unwrap());
        }
        assert!(pngs.iter().all(|p| p.starts_with(b"\x89PNG")));
        assert_ne!(pngs[0], pngs[1]);
    }
}

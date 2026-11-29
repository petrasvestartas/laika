//! Headless `.pb` session renderer for Wood documentation stills and assembly GIFs.
//!
//! Wood's settings: `VIEWER_W`/`VIEWER_H` (device px), `VIEWER_DPR` (device px per CSS px),
//! `VIEWER_THICKNESS` (pen and outline width, CSS px), `VIEWER_OPACITY` (Arctic faces stay shaded
//! and hidden edges show through), `VIEWER_AO=1` (Arctic GTAO), `VIEWER_OUTLINES=1` (silhouette),
//! `VIEWER_VIEW` (`iso` looks along `(0.433, 0.75, -0.5)`, screen right `(0.866, -0.5, 0)`),
//! `VIEWER_TARGET=x,y,z` (mm), `VIEWER_NO_GRID=1`, `VIEWER_PLANE_SIZE=0` (no construction plane;
//! the soft contact shadow then falls on the scene's lowest point). `VIEWER_SHEETS` is accepted;
//! this renderer draws no sheets.

use laika_rs::AABB;
use laika_viewer_doc::Document;
use laika_viewer_engine::run_by_id;
use laika_viewer_geometry::OrbitCamera;
use laika_viewer_io::decode_session_pb;
use laika_viewer_model::{LayerId, MM_PER_METRE, Rgba8};
use laika_viewer_render::{
    DisplayStyle, PostFx, RenderDevice, encode_rgba_png, outline_width_px, render_scene_rgba8_fx,
};
use serde_json::json;
use std::f64::consts::{FRAC_PI_6, PI};

fn env_f64(name: &str) -> Option<f64> {
    let v: f64 = std::env::var(name).ok()?.trim().parse().ok()?;
    v.is_finite().then_some(v)
}

fn env_flag(name: &str) -> Option<bool> {
    std::env::var(name).ok().map(|v| {
        let v = v.trim();
        v != "0" && !v.eq_ignore_ascii_case("off") && !v.eq_ignore_ascii_case("false")
    })
}

/// Wood's published isometric: 30 deg down, turned so screen right is `(0.866, -0.5, 0)`, framed
/// orthographically like a `60 deg` lens fitted to every box corner with a `5%` margin.
fn fit_wood_iso(cam: &mut OrbitCamera, b: &AABB, aspect: f64) {
    cam.yaw_rad = -2.0 * PI / 3.0;
    cam.pitch_rad = FRAC_PI_6;
    cam.orthographic = true;
    let c = b.center();
    cam.target_m = [c[0], c[1], c[2]].map(|v| v / MM_PER_METRE);
    let (r, u, f) = cam.basis();
    let (mn, mx) = (b.min_point(), b.max_point());
    let (ty, mut reach) = (FRAC_PI_6.tan(), 0.0_f64);
    for i in 0..8 {
        let p = [0, 1, 2].map(|k| if i >> k & 1 == 0 { mn[k] } else { mx[k] } - c[k]);
        let dot = |a: [f64; 3]| a[0] * p[0] + a[1] * p[1] + a[2] * p[2];
        let (x, y, z) = (dot(r), dot(u), dot(f));
        reach = reach.max(x.abs() / (aspect * ty) + z).max(y.abs() / ty + z);
    }
    let half_h_mm = (reach * 1.05).max(1.0e-3) * ty;
    cam.distance_m = half_h_mm / (0.5 * cam.fov_y_rad).tan() / MM_PER_METRE;
}

pub fn run_render_pb(args: &[String]) -> Result<(), String> {
    let usage = "usage: render-pb <out.png|out.ppm> <in.pb>";
    let (out_path, pb_path) = (args.first().ok_or(usage)?, args.get(1).ok_or(usage)?);
    let bytes = std::fs::read(pb_path).map_err(|e| e.to_string())?;
    let session = decode_session_pb(&bytes).map_err(|e| e.to_string())?;
    let mut doc = Document::new();
    doc.load_session(session, LayerId::DEFAULT);

    let px = |name, default: u32| env_f64(name).map_or(default, |v| v.clamp(1.0, 4_096.0) as u32);
    let (width, height) = (px("VIEWER_W", 1_920), px("VIEWER_H", 1_280));
    let opacity = env_f64("VIEWER_OPACITY").map_or(1.0, |v| v.clamp(0.0, 1.0)) as f32;
    let dpr = env_f64("VIEWER_DPR").map_or(1.0, |v| v.clamp(0.25, 8.0)) as f32;
    let thickness = env_f64("VIEWER_THICKNESS").map_or(1.0, |v| v.clamp(0.1, 16.0)) as f32;
    let floor = env_f64("VIEWER_PLANE_SIZE").is_none_or(|v| v > 0.0);
    let (ao, outlines) = (env_flag("VIEWER_AO"), env_flag("VIEWER_OUTLINES"));
    let view = std::env::var("VIEWER_VIEW").unwrap_or_else(|_| "iso".to_owned());
    let preset = match view.to_ascii_lowercase().as_str() {
        "top" => "top",
        "front" => "front",
        "right" => "right",
        "back" => "back",
        "left" => "left",
        _ => "isometric",
    };

    doc.display.show_grid = floor && env_flag("VIEWER_NO_GRID") != Some(true);
    doc.display.opacity = opacity;
    doc.display.style = if ao == Some(true) {
        DisplayStyle::Arctic
    } else if opacity < 0.99 {
        DisplayStyle::XRay
    } else if outlines != Some(false) {
        DisplayStyle::ShadedEdges
    } else {
        DisplayStyle::Arctic
    };
    let arctic = doc.display.style == DisplayStyle::Arctic;
    let outline = outlines.unwrap_or(arctic);
    let fx = PostFx {
        ao: ao.unwrap_or(arctic),
        ground: true,
        outline_px: if outline {
            outline_width_px(thickness, dpr)
        } else {
            0.0
        },
    };
    doc.theme.viewport_bg = Rgba8::rgb(247, 247, 247);
    doc.camera.orthographic = !view.eq_ignore_ascii_case("eye");
    let _ = run_by_id(&mut doc, "view.standard", &json!({ "preset": preset }));
    if view.eq_ignore_ascii_case("bottom") {
        doc.camera.yaw_rad = 0.0;
        doc.camera.pitch_rad = -1.560;
    }
    let (mut pkt, bounds, _) = doc.build_scene_packet().map_err(|e| e.to_string())?;
    // `ribbon.wgsl` draws `1.35 * line_width_px + 1.1` device px (edge width plus AA feather):
    // pick the multiplier that makes creases `thickness * dpr` device px wide.
    let pen = ((thickness * dpr - 1.1) / 1.35).max(0.5);
    for row in &mut pkt.instances {
        row.line_width_px *= pen;
        row.point_size_px *= dpr;
    }
    let aspect = f64::from(width) / f64::from(height);
    if bounds.is_valid() && !floor {
        doc.cplane.origin_mm[2] = bounds.min_point()[2];
    }
    if bounds.is_valid() && preset == "isometric" && doc.camera.orthographic {
        fit_wood_iso(&mut doc.camera, &bounds, aspect);
    } else if bounds.is_valid() {
        let _ = doc.camera.fit_bounds(&bounds, aspect);
    }
    if let Ok(target_str) = std::env::var("VIEWER_TARGET") {
        let parts: Vec<f64> = target_str
            .split(',')
            .filter_map(|s| s.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .collect();
        if parts.len() == 3 {
            doc.camera.target_m = [parts[0], parts[1], parts[2]].map(|v| v / MM_PER_METRE);
        }
    }

    let rd = RenderDevice::open_headless().map_err(|e| e.to_string())?;
    let bg = doc.theme.viewport_bg.to_f32_array();
    let rgba = render_scene_rgba8_fx(
        &rd,
        &pkt,
        &doc.camera,
        &doc.cplane,
        width,
        height,
        bg,
        doc.display.style,
        doc.display.opacity,
        doc.display.section_plane,
        None,
        doc.display.show_grid,
        fx,
    )
    .map_err(|e| e.to_string())?;
    write_image(out_path, width, height, &rgba)
}

fn write_image(out_path: &str, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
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
        std::fs::write(out_path, ppm).map_err(|e| e.to_string())
    } else {
        let png = encode_rgba_png(width, height, rgba).map_err(|e| e.to_string())?;
        std::fs::write(out_path, png).map_err(|e| e.to_string())
    }
}

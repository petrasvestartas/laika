//! Headless `wgpu` generator for the 13 tutorial viewport screenshots (`t01..t13.png`)
//! and 13 vector technical sheets (`explain-01-model.png` .. `explain-13-stage.png`).

use crate::scenes::{
    WOOD_GREEN, WOOD_GREY, WOOD_TIMBER, build_mcp_timber_portal_scene, build_plane_cut_scene,
    build_potree_dome_scene, build_two_bay_colonnade_scene, load_diagram_font,
};
use crate::sheets::tutorial_sheets;
use laika_rs::{Primitives, Xform};
use laika_viewer_doc::Document;
use laika_viewer_engine::{run_by_id, run_command_line};
use laika_viewer_geometry::{Gizmo, GizmoAxis, GizmoHandle};
use laika_viewer_model::{Rgba8, ThemeTokens};
use laika_viewer_render::{
    GizmoDrawState, RenderDevice, compose_stage_split_png, encode_rgba_png,
    render_scene_with_options, render_technical_sheet_png,
};
use serde_json::json;
use std::path::Path;

pub fn render_all_tutorials(out_dir: &Path) -> Result<Vec<String>, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let viewer_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let font_bytes = load_diagram_font(&viewer_root)?;
    let tokens = ThemeTokens::wood_light();
    let rd = RenderDevice::open_headless().map_err(|e| e.to_string())?;

    let mut written = Vec::new();
    for (slug, sheet) in tutorial_sheets() {
        let png =
            render_technical_sheet_png(&sheet, &tokens, &font_bytes).map_err(|e| e.to_string())?;
        let file = out_dir.join(format!("explain-{slug}.png"));
        std::fs::write(&file, png).map_err(|e| e.to_string())?;
        written.push(file.display().to_string());
    }

    for stage in 1..=13_u8 {
        let (mut doc, gizmo) = build_stage_scene(stage)?;
        let (w_px, h_px) = if stage == 13 {
            (640, 720)
        } else {
            (1_280, 720)
        };
        let bounds = doc.build_scene_packet().map_err(|e| e.to_string())?.1;
        if bounds.is_valid() {
            let _ = doc
                .camera
                .fit_bounds(&bounds, f64::from(w_px) / f64::from(h_px));
        }
        let (pkt, _, _) = doc.build_scene_packet().map_err(|e| e.to_string())?;
        let opts = doc.display.to_render_options();
        let rgba = render_scene_with_options(
            &rd,
            &pkt,
            &doc.camera,
            &doc.cplane,
            w_px,
            h_px,
            doc.theme.viewport_bg,
            &opts,
            gizmo.as_ref(),
        )
        .map_err(|e| e.to_string())?;
        let png = if stage == 13 {
            compose_stage_split_png(&rgba, &tokens, &font_bytes).map_err(|e| e.to_string())?
        } else {
            encode_rgba_png(w_px, h_px, &rgba).map_err(|e| e.to_string())?
        };
        let file = out_dir.join(format!("t{stage:02}.png"));
        std::fs::write(&file, png).map_err(|e| e.to_string())?;
        written.push(file.display().to_string());
    }
    Ok(written)
}

fn exec(doc: &mut Document, cmd: &str) -> Result<laika_viewer_engine::CommandOutput, String> {
    run_command_line(doc, cmd).map_err(|e| e.to_string())
}

fn apply_wood_studio(doc: &mut Document, show_grid: bool) {
    doc.theme.viewport_bg = Rgba8::rgb(248, 248, 248);
    doc.camera.orthographic = true;
    doc.display.show_grid = show_grid;
    doc.display.shadows = true;
    doc.display.ground_shadow = true;
}

fn recolor_layers_wood(doc: &mut Document) {
    for (idx, layer) in doc.layers.iter_mut().enumerate() {
        layer.color = match idx % 3 {
            0 => WOOD_GREY,
            1 => WOOD_TIMBER,
            _ => WOOD_GREEN,
        };
    }
}

fn build_stage_scene(stage: u8) -> Result<(Document, Option<GizmoDrawState>), String> {
    let mut doc = Document::new();
    let mut gizmo = None;
    match stage {
        1 => {
            let timber = doc.create_layer("Timber", WOOD_TIMBER, None);
            let grey = doc.create_layer("Solids", WOOD_GREY, None);
            let accent = doc.create_layer("Accent", WOOD_GREEN, None);
            doc.active_layer = timber;
            exec(&mut doc, "solid.box -320,0,0 200 200 420")?;
            doc.active_layer = accent;
            exec(&mut doc, "solid.block_with_hole 30,0,0 260 260 96 72")?;
            doc.active_layer = grey;
            exec(&mut doc, "solid.sphere 360,0,120 120")?;
            doc.display.lighting = true;
            doc.selection.clear();
            apply_wood_studio(&mut doc, false);
        }
        2 => {
            let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
            recolor_layers_wood(&mut doc);
            doc.selection.clear();
            apply_wood_studio(&mut doc, true);
            gizmo = Some(GizmoDrawState {
                gizmo: Gizmo::world_at([0.0, -320.0, 580.0]),
                active_handle: Some(GizmoHandle::Translate(GizmoAxis::Z)),
            });
        }
        3 => {
            let timber = doc.create_layer("Machined", WOOD_TIMBER, None);
            let grey = doc.create_layer("Rings", WOOD_GREY, None);
            let crv_layer = doc.create_layer("Spiral", WOOD_GREEN, None);
            doc.active_layer = timber;
            exec(&mut doc, "solid.block_with_hole -380,0,0 280 280 110 92")?;
            doc.active_layer = grey;
            exec(&mut doc, "solid.torus 20,0,80 165 48")?;
            doc.active_layer = crv_layer;
            let mut spiral = Primitives::spiral(95.0, 95.0, 105.0, 2.5);
            spiral.transform(&Xform::translation(380.0, 0.0, 0.0));
            doc.add_nurbs_curve(spiral, "HelixRail")
                .map_err(|e| e.to_string())?;
            doc.display.lighting = true;
            doc.selection.clear();
            apply_wood_studio(&mut doc, false);
            doc.camera.pitch_rad = 0.58;
        }
        4 => {
            for sx in [-360.0, 360.0] {
                for sy in [-320.0, 320.0] {
                    exec(&mut doc, &format!("solid.cylinder {sx},{sy},0 46 460"))?;
                }
            }
            exec(&mut doc, "solid.block_with_hole 0,0,0 380 380 48 95")?;
            exec(&mut doc, "surface.revolve 0,0,48 135 280")?;
            exec(&mut doc, "surface.wave 0,0,545 860 72")?;
            doc.selection.clear();
            exec(&mut doc, "arctic")?;
            apply_wood_studio(&mut doc, true);
            doc.camera.pitch_rad = 0.42;
        }
        5 => {
            let accent = doc.create_layer("Picked", WOOD_GREEN, None);
            let grey = doc.create_layer("Context", WOOD_GREY, None);
            doc.active_layer = accent;
            exec(&mut doc, "solid.block_with_hole 0,0,0 440 440 180 135")?;
            doc.active_layer = grey;
            exec(&mut doc, "solid.cone 0,0,180 120 260")?;
            exec(&mut doc, "solid.torus 0,0,90 290 36")?;
            doc.selection.clear();
            doc.display.lighting = true;
            apply_wood_studio(&mut doc, false);
        }
        6 => {
            let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
            recolor_layers_wood(&mut doc);
            doc.selection.clear();
            doc.display.section_plane = Some([0.0, 0.0, -1.0, 595.0]);
            apply_wood_studio(&mut doc, false);
        }
        7 => {
            build_potree_dome_scene(&mut doc)?;
            apply_wood_studio(&mut doc, false);
        }
        8 => {
            let timber = doc.create_layer("Solids", WOOD_TIMBER, None);
            let grey = doc.create_layer("NURBS", WOOD_GREY, None);
            let accent = doc.create_layer("Active", WOOD_GREEN, None);
            doc.active_layer = timber;
            exec(&mut doc, "solid.box -640,0,0 180 180 280")?;
            exec(&mut doc, "solid.block_with_hole -320,0,0 220 220 120 62")?;
            doc.active_layer = accent;
            exec(&mut doc, "solid.cylinder 0,0,0 95 260")?;
            doc.active_layer = grey;
            exec(&mut doc, "surface.revolve 320,0,0 110 260")?;
            exec(&mut doc, "solid.torus 640,0,110 125 38")?;
            exec(&mut doc, "curve.arc -640,0,340 0,0,520 640,0,340")?;
            doc.selection.clear();
            doc.display.lighting = true;
            apply_wood_studio(&mut doc, false);
            gizmo = Some(GizmoDrawState {
                gizmo: Gizmo::world_at([0.0, 0.0, 260.0]),
                active_handle: None,
            });
        }
        9 => {
            let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
            recolor_layers_wood(&mut doc);
            doc.selection.clear();
            apply_wood_studio(&mut doc, false);
            gizmo = Some(GizmoDrawState {
                gizmo: Gizmo::world_at([0.0, -320.0, 580.0]),
                active_handle: None,
            });
        }
        10 => {
            build_mcp_timber_portal_scene(&mut doc)?;
            apply_wood_studio(&mut doc, false);
        }
        11 => {
            build_plane_cut_scene(&mut doc)?;
            apply_wood_studio(&mut doc, false);
        }
        12 => {
            build_two_bay_colonnade_scene(&mut doc)?;
            doc.display.lighting = true;
            apply_wood_studio(&mut doc, false);
        }
        _ => {
            let net = doc.create_layer("FunicularNet", Rgba8::rgb(26, 26, 26), None);
            let forces = doc.create_layer("ThrustVectors", WOOD_GREEN, None);
            doc.active_layer = net;
            for sy in [-240.0, 240.0] {
                exec(
                    &mut doc,
                    &format!("curve.parabola -480,{sy},0 0,{sy},380 480,{sy},0"),
                )?;
                for sx in [-480.0, 480.0] {
                    exec(&mut doc, &format!("solid.sphere {sx},{sy},0 24"))?;
                }
            }
            for (sx, z) in [(-240.0, 285.0), (0.0, 380.0), (240.0, 285.0)] {
                exec(&mut doc, &format!("curve.line {sx},-240,{z} {sx},240,{z}"))?;
                doc.active_layer = forces;
                exec(
                    &mut doc,
                    &format!("curve.arrow {sx},0,{} {sx},0,{z}", z + 150.0),
                )?;
                doc.active_layer = net;
            }
            doc.selection.clear();
            apply_wood_studio(&mut doc, false);
        }
    }
    Ok((doc, gizmo))
}

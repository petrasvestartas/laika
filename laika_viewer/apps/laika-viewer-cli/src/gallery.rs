//! Pure-Rust generator for all 13 real `wgpu` tutorial viewport screenshots (`t01..t13.png`)
//! and all 13 Wood-style 3-panel technical diagrams (`explain-01..13.png`), using authentic
//! `laika_rs` BRep, trimmed hole, plane-cut, rational NURBS, Potree/LOD `PointCloud`, and Stage geometry.

use crate::scenes::{
    build_mcp_timber_portal_scene, build_two_bay_colonnade_scene, load_diagram_font,
};
use crate::sheets::tutorial_sheets;
use laika_rs::{BRep, Plane, Point, PointCloud, Primitives, Vector, Xform};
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
        if stage == 13 {
            let b = doc.selection_or_scene_bounds();
            let _ = doc.camera.fit_bounds(&b, 640.0 / 720.0);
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

fn build_stage_scene(stage: u8) -> Result<(Document, Option<GizmoDrawState>), String> {
    let mut doc = Document::new();
    let mut gizmo = None;
    match stage {
        1 => {
            let timber = doc.create_layer("Timber", Rgba8::rgb(212, 178, 136), None);
            let steel = doc.create_layer("Steel", Rgba8::rgb(138, 174, 196), None);
            doc.active_layer = timber;
            exec(&mut doc, "solid.box -320,0,0 200 200 420")?;
            doc.active_layer = steel;
            exec(&mut doc, "solid.block_with_hole 30,0,0 260 260 96 72")?;
            exec(&mut doc, "solid.sphere 360,0,120 120")?;
            doc.display.lighting = true;
            doc.selection.clear();
            let _ = run_by_id(&mut doc, "view.fit", &json!({}));
        }
        2 => {
            let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
            doc.camera.orthographic = true;
            gizmo = Some(GizmoDrawState {
                gizmo: Gizmo::world_at([0.0, -320.0, 580.0]),
                active_handle: Some(GizmoHandle::Translate(GizmoAxis::Z)),
            });
        }
        3 => {
            let bronze = doc.create_layer("Machined", Rgba8::rgb(206, 174, 134), None);
            let shell = doc.create_layer("Rings", Rgba8::rgb(132, 174, 198), None);
            let crv_layer = doc.create_layer("Spiral", Rgba8::rgb(0, 124, 85), None);
            doc.active_layer = bronze;
            exec(&mut doc, "solid.block_with_hole -380,0,0 280 280 110 92")?;
            doc.active_layer = shell;
            exec(&mut doc, "solid.torus 20,0,80 165 48")?;
            doc.active_layer = crv_layer;
            let mut spiral = Primitives::spiral(95.0, 95.0, 105.0, 2.5);
            spiral.transform(&Xform::translation(380.0, 0.0, 0.0));
            doc.add_nurbs_curve(spiral, "HelixRail")
                .map_err(|e| e.to_string())?;
            doc.display.lighting = true;
            doc.selection.clear();
            let _ = run_by_id(&mut doc, "view.fit", &json!({}));
            doc.camera.pitch_rad = 0.62;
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
            let _ = run_by_id(&mut doc, "view.fit", &json!({}));
            doc.camera.pitch_rad = 0.40;
            doc.camera.distance_m *= 1.06;
        }
        5 => {
            let warm = doc.create_layer("Assembly", Rgba8::rgb(212, 178, 138), None);
            let cool = doc.create_layer("Core", Rgba8::rgb(126, 170, 198), None);
            doc.active_layer = warm;
            let main_id = exec(&mut doc, "solid.block_with_hole 0,0,0 440 440 180 135")?.created[0];
            doc.active_layer = cool;
            exec(&mut doc, "solid.cone 0,0,180 120 260")?;
            exec(&mut doc, "solid.torus 0,0,90 290 36")?;
            doc.selection.select_single(main_id, None);
            exec(&mut doc, "arctic")?;
            let bounds = doc.build_scene_packet().map_err(|e| e.to_string())?.1;
            let _ = doc.camera.fit_bounds(&bounds, 16.0 / 9.0);
        }
        6 => {
            let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
            doc.display.section_plane = Some([0.0, 0.0, -1.0, 595.0]);
        }
        7 => {
            let (mut coords, mut colors) = (Vec::new(), Vec::new());
            for ix in -64..=64 {
                for iy in -64..=64 {
                    let (x, y) = (f64::from(ix) * 7.5, f64::from(iy) * 7.5);
                    let r2 = x * x + y * y;
                    if !(68.0 * 68.0..=480.0 * 480.0).contains(&r2) {
                        continue;
                    }
                    let rad = r2.sqrt();
                    let rib = (y.atan2(x) * 6.0).cos() * 22.0;
                    let z = 110.0 + 220.0 * (1.0 - r2 / (480.0 * 480.0)).max(0.0).sqrt() + rib;
                    coords.extend_from_slice(&[x + 240.0, y, z]);
                    let t = ((z - 100.0) / 250.0).clamp(0.0, 1.0);
                    colors.extend_from_slice(&[
                        (182.0 + 48.0 * t) as i32,
                        (148.0 + 42.0 * (1.0 - (rad / 480.0))) as i32,
                        (112.0 + 76.0 * (1.0 - t)) as i32,
                        255,
                    ]);
                }
            }
            let mut cloud = PointCloud::from_coords(coords, colors, Vec::new());
            cloud.point_size = 3.6;
            cloud.build_lod(24.0, 2_048);
            let solid_layer = doc.create_layer("Monument", Rgba8::rgb(212, 180, 140), None);
            doc.active_layer = solid_layer;
            doc.add_point_cloud(cloud, "PotreeRibbedDome")
                .map_err(|e| e.to_string())?;
            exec(&mut doc, "solid.block_with_hole -460,0,0 320 320 96 95")?;
            doc.selection.clear();
            let _ = run_by_id(&mut doc, "view.fit", &json!({}));
        }
        8 => {
            let solids = doc.create_layer("Solids", Rgba8::rgb(212, 180, 140), None);
            let nurbs = doc.create_layer("NURBS", Rgba8::rgb(132, 174, 198), None);
            doc.active_layer = solids;
            exec(&mut doc, "solid.box -640,0,0 180 180 280")?;
            exec(&mut doc, "solid.block_with_hole -320,0,0 220 220 120 62")?;
            let picked = exec(&mut doc, "solid.cylinder 0,0,0 95 260")?.created[0];
            doc.active_layer = nurbs;
            exec(&mut doc, "surface.revolve 320,0,0 110 260")?;
            exec(&mut doc, "solid.torus 640,0,110 125 38")?;
            exec(&mut doc, "curve.arc -640,0,340 0,0,520 640,0,340")?;
            doc.selection.clear();
            let _ = run_by_id(&mut doc, "view.fit", &json!({}));
            doc.selection.select_single(picked, None);
            gizmo = Some(GizmoDrawState {
                gizmo: Gizmo::world_at([0.0, 0.0, 260.0]),
                active_handle: None,
            });
        }
        9 => {
            let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
            gizmo = Some(GizmoDrawState {
                gizmo: Gizmo::world_at([0.0, -320.0, 580.0]),
                active_handle: None,
            });
        }
        10 => build_mcp_timber_portal_scene(&mut doc)?,
        11 => {
            let solids = doc.create_layer("CutSolids", Rgba8::rgb(212, 178, 136), None);
            let shells = doc.create_layer("Shells", Rgba8::rgb(132, 174, 198), None);
            doc.active_layer = solids;

            let mut box_b = BRep::create_box(220.0, 220.0, 400.0);
            box_b.transform(&Xform::translation(-360.0, 0.0, 200.0));
            let p1 = Plane::from_point_normal(
                Point::new(-360.0, 0.0, 270.0),
                Vector::new(0.32, -0.28, -0.90),
                Some(true),
            );
            doc.add_brep(box_b.cut_by_plane(&p1), "BevelColumn")
                .map_err(|e| e.to_string())?;

            let pyr_b = BRep::create_pyramid(280.0, 360.0);
            let p2 = Plane::from_point_normal(
                Point::new(0.0, 0.0, 210.0),
                Vector::new(-0.18, 0.22, -0.96),
                Some(true),
            );
            doc.add_brep(pyr_b.cut_by_plane(&p2), "TruncatedFrustum")
                .map_err(|e| e.to_string())?;

            doc.active_layer = shells;
            let arc = Primitives::arc(
                &Point::new(280.0, -170.0, 0.0),
                &Point::new(430.0, 0.0, 0.0),
                &Point::new(280.0, 170.0, 0.0),
            );
            let wall = Primitives::create_extrusion(&arc, &Vector::new(0.0, 0.0, 320.0));
            doc.add_nurbs_surface(wall, "CurvedWall")
                .map_err(|e| e.to_string())?;
            doc.selection.clear();
            let _ = run_by_id(&mut doc, "view.fit", &json!({}));
        }
        12 => build_two_bay_colonnade_scene(&mut doc)?,
        _ => {
            let net = doc.create_layer("FunicularNet", Rgba8::rgb(0, 123, 196), None);
            let forces = doc.create_layer("ThrustVectors", Rgba8::rgb(255, 45, 122), None);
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
            doc.display.show_grid = false;
            doc.camera.orthographic = true;
            let _ = run_by_id(&mut doc, "view.fit", &json!({}));
        }
    }
    Ok((doc, gizmo))
}

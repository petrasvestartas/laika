//! Pure-Rust generator for all 12 real `wgpu` tutorial viewport screenshots (`t01..t12.png`)
//! and all 12 Wood-style 3-panel technical diagrams (`explain-01..12.png`).

use laika_rs::{Point, PointCloud};
use laika_viewer_doc::Document;
use laika_viewer_engine::{run_by_id, run_command_line};
use laika_viewer_geometry::{Gizmo, GizmoAxis, GizmoHandle};
use laika_viewer_model::ThemeTokens;
use laika_viewer_render::diagram::DiagramVisual;
use laika_viewer_render::{
    DiagramCard, DisplayStyle, GizmoDrawState, RenderDevice, TechnicalSheet, encode_rgba_png,
    render_scene_rgba8, render_technical_sheet_png,
};
use serde_json::json;
use std::path::Path;

pub fn render_all_tutorials(out_dir: &Path) -> Result<Vec<String>, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let viewer_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let font_path = viewer_root.join("assets/text/NotoSans-Regular.ttf");
    let font_bytes = std::fs::read(&font_path)
        .map_err(|e| format!("cannot read {}: {e}", font_path.display()))?;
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

    for stage in 1..=12_u8 {
        let mut doc = build_stage_scene(stage)?;
        let gizmo = (stage == 2 || stage >= 8).then(|| GizmoDrawState {
            gizmo: Gizmo::world_at([0.0, 320.0, 590.0]),
            active_handle: (stage == 2).then_some(GizmoHandle::Translate(GizmoAxis::Z)),
        });
        let (pkt, _, _) = doc.build_scene_packet().map_err(|e| e.to_string())?;
        let rgba = render_scene_rgba8(
            &rd,
            &pkt,
            &doc.camera,
            &doc.cplane,
            1_280,
            720,
            doc.theme.viewport_bg,
            doc.display.style,
            doc.display.opacity,
            doc.display.section_plane,
            gizmo.as_ref(),
            doc.display.show_grid,
        )
        .map_err(|e| e.to_string())?;
        let png = encode_rgba_png(1_280, 720, &rgba).map_err(|e| e.to_string())?;
        let file = out_dir.join(format!("t{stage:02}.png"));
        std::fs::write(&file, png).map_err(|e| e.to_string())?;
        written.push(file.display().to_string());
        let _ = &mut doc;
    }
    Ok(written)
}

fn build_stage_scene(stage: u8) -> Result<Document, String> {
    let mut doc = Document::new();
    match stage {
        1 => {
            run_command_line(&mut doc, "solid.box 0,0,0 240 240 480").map_err(|e| e.to_string())?;
            let _ = run_by_id(&mut doc, "view.fit", &json!({}));
        }
        2 => {
            let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
            doc.camera.orthographic = true;
        }
        3 => {
            run_command_line(&mut doc, "solid.torus 0,0,220 320 75").map_err(|e| e.to_string())?;
            run_command_line(&mut doc, "solid.box -420,-260,0 180 180 420")
                .map_err(|e| e.to_string())?;
            run_command_line(&mut doc, "curve.circle 0,0,0 560").map_err(|e| e.to_string())?;
            let _ = run_by_id(&mut doc, "view.fit", &json!({}));
        }
        4 => {
            let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
            doc.display.style = DisplayStyle::Arctic;
        }
        5 => {
            let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
            doc.display.style = DisplayStyle::XRay;
        }
        6 => {
            let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
            doc.display.section_plane = Some([0.0, 0.0, -1.0, 560.0]);
        }
        7 => {
            let mut cloud = PointCloud::default();
            for ix in -12..=12 {
                for iy in -12..=12 {
                    let x = f64::from(ix) * 38.0;
                    let y = f64::from(iy) * 38.0;
                    let r = (x * x + y * y).sqrt() / 220.0;
                    let z = 180.0 + 110.0 * r.cos();
                    cloud.add_point(&Point::new(x, y, z));
                }
            }
            doc.add_point_cloud(cloud, "ScanDome")
                .map_err(|e| e.to_string())?;
            run_command_line(&mut doc, "solid.cylinder 0,0,0 90 220").map_err(|e| e.to_string())?;
            let _ = run_by_id(&mut doc, "view.fit", &json!({}));
        }
        8..=12 => {
            let _ = run_by_id(&mut doc, "doc.demo_scene", &json!({}));
            if stage == 10 {
                let _ = run_command_line(&mut doc, "element.box 0,0,120 340 120 160");
            }
        }
        _ => {}
    }
    Ok(doc)
}

fn card(
    badge: &str,
    title: &str,
    formula: &str,
    bullets: [&str; 3],
    kind: DiagramVisual,
) -> DiagramCard {
    DiagramCard {
        badge: badge.to_owned(),
        title: title.to_owned(),
        formula: formula.to_owned(),
        bullets: bullets.into_iter().map(str::to_owned).collect(),
        kind,
    }
}

fn tutorial_sheets() -> Vec<(&'static str, TechnicalSheet)> {
    vec![
        (
            "01-model",
            TechnicalSheet {
                kicker: "TUTORIAL 01 · L0 LAIKA-VIEWER-MODEL".to_owned(),
                heading: "Layered Craft Workspace, SI Units, and Theme Tokens".to_owned(),
                subtitle: "Strict L0->L6 crate DAG, hostile-input finiteness guards, and zero-hardcode ThemeTokens.".to_owned(),
                cards: [
                    card("L0->L6", "Acyclic Crate Stack", "lower -> higher = forbidden", ["Zero egui/wgpu/laika_rs in L0", "wasm32 clean below native apps", "Result<T> everywhere, zero unwrap"], DiagramVisual::LayeredStack),
                    card("SI / MM", "Boundary Unit Contract", "1.0 m = 1,000.0 mm (Z is up)", ["Camera & volume in SI m / m^3", "CAD geometry in millimetres", "|coord| <= 10^10 mm guard"], DiagramVisual::UnitScaleAndBounds),
                    card("IDS", "Dotted Command Grammar", "<area>.<thing>[.<variant>]", ["solid.box, view.fit, doc.undo", "1-based EntityId GPU pick slot", "Wood-light drafting ThemeTokens"], DiagramVisual::DottedCommandBus),
                ],
            },
        ),
        (
            "02-geometry",
            TechnicalSheet {
                kicker: "TUTORIAL 02 · L1 LAIKA-VIEWER-GEOMETRY".to_owned(),
                heading: "Reverse-Z SI Camera, CPlane, OSnap, and 13-Handle Gumball".to_owned(),
                subtitle: "Matched Perspective/Ortho scale, cursor-pinned zoom, and skew-ray gizmo axis solver.".to_owned(),
                cards: [
                    card("REV-Z", "Infinite Reverse-Z", "z_ndc = z_near / (-z_cam)", ["Near plane -> 1.0, infinity -> 0.0", "Eliminates distant z-fighting", "Ortho h = d * tan(fov_y / 2)"], DiagramVisual::ReverseZFrustum),
                    card("CPLANE", "Orthonormal CAD Frame", "P_world = O + u*X + v*Y + w*Z", ["Gram-Schmidt 3-point constructor", "Local, w-world, @rel, r<deg polar", "6-tier OSnap within 12 px"], DiagramVisual::UnitScaleAndBounds),
                    card("GIZMO", "Skew-Ray Axis Solver", "s* = (b*e - c*d) / (a*c - b^2)", ["Bijective handle IDs 0..=12", "Grazing guard |u x v|^2 > 1e-8", "Pivot conjugation T(p)*R*T(-p)"], DiagramVisual::SkewRayGizmo),
                ],
            },
        ),
        (
            "03-mesh",
            TechnicalSheet {
                kicker: "TUTORIAL 03 · L1 LAIKA-VIEWER-MESH".to_owned(),
                heading: "Cigolle oct32 Normals, f64 Rebasing, and 25 deg Creases".to_owned(),
                subtitle: "Compact Pod GPU records, jitter-free 10 km coordinates, and diagonal-free CAD wires.".to_owned(),
                cards: [
                    card("OCT32", "Octahedral Unit Normals", "Snorm16x2 -> < 0.014 deg error", ["24 B GpuVertex, 112 B InstanceRow", "48 B StrokeSegment, 32 B MarkerDot", "0x80008000 unlit point sentinel"], DiagramVisual::OctahedralSphere),
                    card("REBASE", "f64 Camera Rebasing", "t_gpu = f32(T_world - anchor_mm)", ["1 ULP at 10^7 mm is 1.0 mm in f32", "Subtracting f64 anchor restores um", "Re-anchors only every 50 metres"], DiagramVisual::AnchorRebasePrecision),
                    card("CREASE", "Sharp Dihedral Edges", "dot(n0, n1) < cos(25 deg)", ["Boundary + crease edges emitted", "Coplanar mesh diagonals suppressed", "Element joint features highlighted"], DiagramVisual::StudioShadingLobes),
                ],
            },
        ),
        (
            "04-render",
            TechnicalSheet {
                kicker: "TUTORIAL 04 · L1 LAIKA-VIEWER-RENDER (PASSES)".to_owned(),
                heading: "WGPU 29 Studio Shading, Arctic Dome, and Screen-Space Ribbons".to_owned(),
                subtitle: "Cofactor normal transforms, section clipping, and antialiased curve/arrow extrusion.".to_owned(),
                cards: [
                    card("UBO", "144 B FrameUniform", "16-byte WebGPU struct alignment", ["Headless + windowed RenderDevice", "256 MiB portable buffer cap", "Naga-validated WGSL shader suite"], DiagramVisual::LayeredStack),
                    card("SHADE", "Cofactor & Arctic Modes", "n_w = normalize(adj(M) * n_local)", ["Preserves perpendicularity under scale", "Arctic clay dome + X-Ray Fresnel", "Section plane backface cut tint"], DiagramVisual::StudioShadingLobes),
                    card("RIBBON", "Pixel-Width Extrusion", "clip.xy += (nrm * half_px / vp) * w", ["Instanced 9-vertex quad + arrow cap", "+2e-5 w Reverse-Z crease bias", "Procedural Z-up CPlane grid fade"], DiagramVisual::ReverseZFrustum),
                ],
            },
        ),
        (
            "05-picking",
            TechnicalSheet {
                kicker: "TUTORIAL 05 · L1 LAIKA-VIEWER-RENDER (PICK & DIAGRAMS)".to_owned(),
                heading: "Cropped Rg32Uint GPU Picking and Pure-Rust Technical Sheets".to_owned(),
                subtitle: "19x19 scissor ID readback, offscreen RGBA8 PNG snapshots, and ab_glyph drafting.".to_owned(),
                cards: [
                    card("PICK", "19x19 Scissor ID Window", "Rg32Uint = (entity_slot, sub_id)", ["256-byte row-aligned GPU readback", "Closest pixel inside 9 px radius", "Handles both solids and thin curves"], DiagramVisual::CroppedPickWindow),
                    card("SNAP", "Offscreen PNG Verification", "render_scene_rgba8 -> encode_png", ["Identical Rgba8Unorm + Depth32Float", "Drives CLI --render & regression tests", "Zero window server required"], DiagramVisual::StudioShadingLobes),
                    card("SHEET", "Wood-Style Vector Cards", "ab_glyph + AA line rasterizer", ["100% pure Rust (zero JS/Mermaid)", "Styled from ThemeTokens::wood_light", "Deterministic PNG documentation"], DiagramVisual::LayeredStack),
                ],
            },
        ),
        (
            "06-document",
            TechnicalSheet {
                kicker: "TUTORIAL 06 · L3 LAIKA-VIEWER-DOC".to_owned(),
                heading: "Session-Backed Document, Layer Tree, and Lossless Undo Ring".to_owned(),
                subtitle: "Authoritative scene state mapping monotonic EntityIds to laika_rs::Session GUIDs.".to_owned(),
                cards: [
                    card("DOC", "Session + EntityIndex", "EntityId(1..N) <-> Session GUID", ["Hierarchical Layer visibility/lock", "Object / Edge / Face SelectionState", "Incremental revision counter"], DiagramVisual::LayeredStack),
                    card("UNDO", "64-Step Protobuf Ring", "pb_dumps() <-> pb_loads()", ["Captures exact geometry + xforms", "Restores layers & entity records", "Prunes stale selection IDs safely"], DiagramVisual::UndoSnapshotRing),
                    card("SYNC", "ScenePacket Extraction", "(ScenePacket, AABB, Vec<Snap>)", ["Splits 3x3 model vs f64 translation", "Packs selected/hover/hidden flags", "Collects endpoint OSnap candidates"], DiagramVisual::AnchorRebasePrecision),
                ],
            },
        ),
        (
            "07-formats",
            TechnicalSheet {
                kicker: "TUTORIAL 07 · L4 LAIKA-VIEWER-IO".to_owned(),
                heading: "Hostile-Input Gates, laika_proto .pb/.json, .obj/.xyz, and .laika".to_owned(),
                subtitle: "128 MiB ceiling, 500k object cap, finiteness checks, and full-project .laika archives.".to_owned(),
                cards: [
                    card("GATE", "Hostile-Input Firewall", "bytes <= 128 MiB, objs <= 500k", ["Rejects NaN/Inf world transforms", "Bounds-checks negative/OOB OBJ faces", "Caps line loops at 5M lines"], DiagramVisual::WireEnvelopeGuard),
                    card("PROTO", "Cross-Language Kernel IO", "laika_cpp <-> laika_py <-> laika_rs", ["Binary .pb & sorted canonical .json", "Merged world-space .obj export", "Double-precision .xyz point clouds"], DiagramVisual::OctahedralSphere),
                    card("ARCHIVE", "Versioned .laika Envelope", "camera + layers + session_pb_hex", ["Round-trips view, CPlane & styles", "Preserves custom layer assignments", "Parses YAML scene & stage manifests"], DiagramVisual::UndoSnapshotRing),
                ],
            },
        ),
        (
            "08-commands",
            TechnicalSheet {
                kicker: "TUTORIAL 08 · L5 LAIKA-VIEWER-ENGINE".to_owned(),
                heading: "Dotted Lowercase Engine Commands and Dual Shorthand/JSON Parser".to_owned(),
                subtitle: "33 deterministic commands (<area>.<thing>) shared across UI, CLI, scripts, and MCP.".to_owned(),
                cards: [
                    card("SPEC", "Self-Describing Registry", "id + label + params + json_schema()", ["Validated <area>.<thing> grammar", "Auto-snapshots undo on mutates_doc", "Zero modal dialogs in engine calls"], DiagramVisual::DottedCommandBus),
                    card("PARSE", "CAD Shorthand + JSON", "solid.box 120 240 600 == {\"dx\":...}", ["Resolves CPlane/w/@/polar tokens", "Supports key=value overrides", "Fuzzy prefix/label dock completion"], DiagramVisual::UnitScaleAndBounds),
                    card("OPS", "Solids, NURBS & Measure", "BRep + Primitives + ElementFeature", ["Box, Cylinder, Sphere, Cone, Torus", "Circle, Polyline, Extrude, Loft", "Exact SI m^3 volume & distance"], DiagramVisual::SkewRayGizmo),
                ],
            },
        ),
        (
            "09-ui",
            TechnicalSheet {
                kicker: "TUTORIAL 09 · L6 LAIKA-VIEWER-UI-EGUI".to_owned(),
                heading: "Data-Driven egui Workbench and Offscreen Reverse-Z Viewport".to_owned(),
                subtitle: "Serde UiState, ThemeTokens styling, and register_native_texture 3D integration.".to_owned(),
                cards: [
                    card("STATE", "Serializable UiState", "Serialize + Deserialize pure view", ["Panel toggles, dock draft & log", "Zero hidden widget geometry state", "Readable & drivable from CLI/MCP"], DiagramVisual::LayeredStack),
                    card("VIEW", "Offscreen Rgba8 + Depth32F", "Clear(0.0) + Compare::GreaterEqual", ["Registered as egui::TextureId", "Identical on Vulkan, Metal & WebGPU", "Live Gumball drag + slab ray pick"], DiagramVisual::CroppedPickWindow),
                    card("DOCK", "Toolbar, Panels & Dock", "Every button invokes engine::run_by_id", ["Layers visibility & object browser", "SI camera readout & quick primitives", "Interactive completion pills"], DiagramVisual::DottedCommandBus),
                ],
            },
        ),
        (
            "10-mcp",
            TechnicalSheet {
                kicker: "TUTORIAL 10 · L6 LAIKA-VIEWER-MCP".to_owned(),
                heading: "Pure-Rust Model Context Protocol (MCP) JSON-RPC 2.0 Server".to_owned(),
                subtitle: "Zero-Python/JS agent automation auto-generated from COMMANDS and serde UiState.".to_owned(),
                cards: [
                    card("RPC", "JSON-RPC 2.0 Transport", "initialize / tools/* / resources/*", ["Protocol revision 2024-11-05", "Graceful structured parse errors", "Stateless notifications ignored"], DiagramVisual::DottedCommandBus),
                    card("TOOLS", "Zero-Drift Tool Schemas", "COMMANDS[i].json_schema()", ["33 tools always match UI & CLI", "Returns CommandOutput JSON payload", "isError=true on domain Result::Err"], DiagramVisual::WireEnvelopeGuard),
                    card("RES", "Live Document & UI URI", "laika://document/summary & ui/state", ["Exposes objects, layers & camera", "Reads serde UiState directly", "Drives headless & agent workflows"], DiagramVisual::UndoSnapshotRing),
                ],
            },
        ),
        (
            "11-cli",
            TechnicalSheet {
                kicker: "TUTORIAL 11 · APPS/LAIKA-VIEWER & LAIKA-VIEWER-CLI".to_owned(),
                heading: "Native Desktop Window, Headless CLI, and Layer-Boundary Linter".to_owned(),
                subtitle: "Local wgpu desktop workbench plus batch scripting, PNG rendering, and stage verifier.".to_owned(),
                cards: [
                    card("APP", "Native Desktop App", "eframe::run_native + Renderer::Wgpu", ["Opens .laika, .pb, .json, .obj, .xyz", "Boots showcase CAD scene by default", "Wayland + X11 + Metal + DX12"], DiagramVisual::WebAndDesktopParity),
                    card("CLI", "Batch & Render Subcommands", "exec | mcp | schema | render-tutorials", ["Chains --open, --cmd, --save, --render", "Renders headless 1280x720 PNGs", "Dumps full JSON command catalog"], DiagramVisual::CroppedPickWindow),
                    card("AUDIT", "Automated Rule Enforcement", "architecture_tests + verify-stages", ["Verifies L0->L6 Cargo.toml DAG", "Compiles Tutorials 1..=12 one-by-one", "Checks native + clippy + wasm32"], DiagramVisual::LayeredStack),
                ],
            },
        ),
        (
            "12-web",
            TechnicalSheet {
                kicker: "TUTORIAL 12 · ROOT LAIKA_VIEWER WASM & GITHUB PAGES".to_owned(),
                heading: "Zero-JS WebAssembly Viewer, Trunk Bundle, and Chrome WebGPU".to_owned(),
                subtitle: "One Rust codebase compiled to native desktop, CLI/MCP, and browser WebGPU.".to_owned(),
                cards: [
                    card("WASM", "eframe::WebRunner Entry", "#[wasm_bindgen(start)] pub fn run_web()", ["Mounts full-viewport #canvas", "Parses ?cmd=, ?style=, ?ortho= URLs", "Exports execute_command_json()"], DiagramVisual::WebAndDesktopParity),
                    card("HTML", "Zero-JS Trunk Shell", "<link data-trunk rel=\"rust\" .../>", ["Zero handwritten .js/.ts in viewer", "Copies NotoSans & stage YAML decks", "Corner link opens /laika/docs/"], DiagramVisual::LayeredStack),
                    card("CI", "Verified Pages Pipeline", "viewer-check.yml -> viewer-pages.yml", ["wasm32 + xtest + clippy -D warnings", "wasm-opt -O3 + SPA 404.html route", "Verified in Chrome Vulkan WebGPU"], DiagramVisual::DottedCommandBus),
                ],
            },
        ),
    ]
}

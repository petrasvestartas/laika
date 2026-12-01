//! Authoritative 3-card Wood-style `TechnicalSheet` specifications (`explain-01..12.png`)
//! paired with each of the 12 cumulative Laika Viewer tutorials.

use laika_viewer_render::diagram::DiagramVisual;
use laika_viewer_render::{DiagramCard, TechnicalSheet};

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

pub fn tutorial_sheets() -> Vec<(&'static str, TechnicalSheet)> {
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
                    card("REV-Z", "Infinite Reverse-Z", "z_ndc = z_near / (-z_cam)", ["z_near = 0.02 * dist -> 1.0..0.0", "Eliminates distant z-fighting", "Ortho h = d * tan(fov_y / 2)"], DiagramVisual::ReverseZFrustum),
                    card("CPLANE", "Orthonormal CAD Frame", "P_world = O + u*X + v*Y + w*Z", ["Gram-Schmidt 3-point constructor", "Local, w-world, @rel, r<deg polar", "6-tier OSnap within 12 px"], DiagramVisual::UnitScaleAndBounds),
                    card("GIZMO", "Skew-Ray Axis Solver", "s* = (b*e - c*d) / (a*c - b^2)", ["Bijective handle IDs 0..=12", "Grazing guard |u x v|^2 > 1e-8", "Pivot conjugation T(p)*R*T(-p)"], DiagramVisual::SkewRayGizmo),
                ],
            },
        ),
        (
            "03-mesh",
            TechnicalSheet {
                kicker: "TUTORIAL 03 · L1 LAIKA-VIEWER-MESH".to_owned(),
                heading: "Cigolle oct32 Normals, Analytic BRep/NURBS, and Edge Facing".to_owned(),
                subtitle: "Per-face BRep tessellation, exact NURBS normal_at(u,v), and oct16x2 silhouette culling.".to_owned(),
                cards: [
                    card("OCT32", "Octahedral Unit Normals", "Snorm16x2 -> < 0.014 deg error", ["24 B GpuVertex, 112 B InstanceRow", "48 B StrokeSegment (facing_oct)", "Analytic BRep & NURBS normals"], DiagramVisual::OctahedralSphere),
                    card("REBASE", "f64 Camera Rebasing", "t_gpu = f32(T_world - anchor_mm)", ["1 ULP at 10^7 mm is 1.0 mm in f32", "Subtracting f64 anchor restores um", "Re-anchors only every 50 metres"], DiagramVisual::AnchorRebasePrecision),
                    card("KERNEL", "NURBS & BRep Evaluators", "face_meshes_q + normal_at(u,v)", ["Zero normal bleed across 90 deg", "Suppresses periodic cylinder seams", "Packs (n0, n1) oct16 facing pair"], DiagramVisual::NurbsAndBrepPatch),
                ],
            },
        ),
        (
            "04-render",
            TechnicalSheet {
                kicker: "TUTORIAL 04 · L1 LAIKA-VIEWER-RENDER (PASSES)".to_owned(),
                heading: "WGPU 29 Passes, Rhino3D CPlane Grid, and GTAO Arctic Shadows".to_owned(),
                subtitle: "Finite CPlane construction grid, Jimenez GTAO + 3D floor shadows, and hidden-line ribbons.".to_owned(),
                cards: [
                    card("GRID", "Rhino3D CPlane Grid", "123 instanced AA hairlines", ["Zero radial disappearing fade", "100mm minor, 1m major + border", "Near-plane clip + RGB axes"], DiagramVisual::UnitScaleAndBounds),
                    card("ARCTIC", "GTAO & Floor Shadows", "Depth32F -> R8Unorm bilateral", ["6-slice Jimenez GTAO creases", "16-ray 3D CPlane floor contact", "Silhouette-safe 9-tap blur"], DiagramVisual::StudioShadingLobes),
                    card("RIBBON", "Hidden-Line Ribbon Pass", "dot(n0,V)>0 || dot(n1,V)>0", ["Culls back-facing solid edges", "0.04% multiplicative Reverse-Z bias", "176 B 16-byte FrameUniform"], DiagramVisual::ReverseZFrustum),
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
                    card("PICK", "19x19 Scissor ID Window", "Rg32Uint = (entity_slot, sub_id)", ["256-byte row-aligned GPU readback", "Section-plane discard parity", "Handles both solids and thin curves"], DiagramVisual::CroppedPickWindow),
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
                    card("DOC", "Session + EntityIndex", "EntityId(1..N) <-> Session GUID", ["Hierarchical Layer color/visibility", "Object / Edge / Face SelectionState", "Incremental revision counter"], DiagramVisual::LayeredStack),
                    card("UNDO", "64-Step Protobuf Ring", "pb_dumps() <-> pb_loads()", ["Captures exact geometry + xforms", "Restores layers & entity records", "Prunes stale selection IDs safely"], DiagramVisual::UndoSnapshotRing),
                    card("SYNC", "ScenePacket Extraction", "(ScenePacket, AABB, Vec<Snap>)", ["Splits 3x3 model vs f64 translation", "Inherits layer colors cleanly", "Collects endpoint OSnap candidates"], DiagramVisual::AnchorRebasePrecision),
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
                heading: "113 Dotted Engine Commands, Clipping, Surfacing & Session Aliases".to_owned(),
                subtitle: "113 deterministic commands (<area>.<thing>) plus multi-word Session Viewer & Rhino3D grammar.".to_owned(),
                cards: [
                    card("SPEC", "Self-Describing Registry", "113 commands + json_schema()", ["Validated <area>.<thing> grammar", "Atomic run_atomic undo rollback", "Zero modal dialogs in engine calls"], DiagramVisual::DottedCommandBus),
                    card("PARSE", "Session & Rhino Aliases", "Arctic | Layers On | Nurbs Surface Loft", ["Toggles Arctic GTAO & floor shadows", "Resolves CPlane/w/@/polar tokens", "Multi-word phrase prefix matching"], DiagramVisual::UnitScaleAndBounds),
                    card("OPS", "Surfacing, Split & Text", "Sweep1/2 | Network | Clipping Plane | Text", ["Loft, Sweep1/2, Gordon Network", "<= 6 Clipping Planes + section caps", "Exact Gauss-Legendre Area & $TeX$"], DiagramVisual::NurbsAndBrepPatch),
                ],
            },
        ),
        (
            "09-ui",
            TechnicalSheet {
                kicker: "TUTORIAL 09 · L6 UI-EGUI & APPS/LAIKA-VIEWER".to_owned(),
                heading: "Minimal Session Viewer Command Bar, Hidden Layers Tab, and 3D Gumball".to_owned(),
                subtitle: "Full-bleed 3D canvas, 30 px Command: bar, on-demand Layers tree, and 13-handle Gumball.".to_owned(),
                cards: [
                    card("DOCK", "Minimal Command: Bar", "Command: + inline ghost + +/-", ["Zero toolbar or side-button clutter", "Type-anywhere keyboard handoff", "Hidden Layers tab opened via `layer`"], DiagramVisual::LayeredStack),
                    card("PICK", "Async Rg32Uint & Gestures", "19x19 async readback + Window/Lasso", ["Object / Edge / Face / F10 Controls", "50 ms hover + 6-tier OSnap badge", "13-handle 4x MSAA 3D Gumball"], DiagramVisual::CroppedPickWindow),
                    card("LAYERS", "Session Viewer Layer Tree", "current / bulb / lock / swatch", ["Independent parent/child visibility", "Faces/Edges 9-swatch + RGB popup", "Collapsible Graph + N edges table"], DiagramVisual::WebAndDesktopParity),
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
                    card("RPC", "JSON-RPC 2.0 Transport", "initialize / ping / tools / resources", ["Protocol revision 2024-11-05", "Graceful structured parse errors", "Stateless notifications ignored"], DiagramVisual::McpJsonRpcSchema),
                    card("TOOLS", "Zero-Drift Tool Catalog", "COMMANDS[i].json_schema()", ["113 tools always match UI & CLI", "Drives BRep, NURBS & Element ops", "isError=true on domain Result::Err"], DiagramVisual::NurbsAndBrepPatch),
                    card("RES", "Live Document & UI URI", "laika://document/summary & ui/state", ["Exposes objects, layers & camera", "Reads serde UiState directly", "Drives headless & agent workflows"], DiagramVisual::UndoSnapshotRing),
                ],
            },
        ),
        (
            "11-cli",
            TechnicalSheet {
                kicker: "TUTORIAL 11 · APPS/LAIKA-VIEWER-CLI".to_owned(),
                heading: "Headless CLI, Diagram Generator, and 12-Stage Verifier".to_owned(),
                subtitle: "Zero-window CAD batch execution, .pb renderer, gallery, and <= 280-line gate.".to_owned(),
                cards: [
                    card("CLI", "Batch & Render Subcommands", "exec | render-pb | mcp | schema", ["Chains --open, --cmd, --save, --render", "Renders headless PNG & PPM stills", "Dumps full JSON command catalog"], DiagramVisual::CroppedPickWindow),
                    card("SCENES", "Graceful Font & Gallery", "load_diagram_font + 24 PNGs", ["Falls back to system Noto/DejaVu", "12 wgpu scenes + 12 Wood sheets", "Zero X11/Wayland/egui required"], DiagramVisual::NurbsAndBrepPatch),
                    card("AUDIT", "Automated Rule Enforcement", "audit + verify-stages (01..=12)", ["Verifies L0->L6 Cargo.toml DAG", "Enforces <= 280 lines & --8<-- parity", "Standalone Stage 12 trunk build"], DiagramVisual::LayeredStack),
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
                    card("HTML", "Zero-JS Trunk Shell", "<link data-trunk rel=\"rust\" .../>", ["Zero handwritten .js/.ts in viewer", "Zero-hook standalone Trunk.toml", "Corner link opens /laika/docs/"], DiagramVisual::LayeredStack),
                    card("CI", "Verified Pages Pipeline", "viewer-check.yml -> viewer-pages.yml", ["wasm32 + xtest + clippy -D warnings", "wasm-opt -O3 + SPA 404.html route", "Verified in Chrome Vulkan WebGPU"], DiagramVisual::DottedCommandBus),
                ],
            },
        ),
        (
            "13-stage",
            TechnicalSheet {
                kicker: "TUTORIAL 13 · L6 LAIKA-VIEWER-STAGE".to_owned(),
                heading: "OpenType MATH TeX Engine, Force Density, TNA, and 3D-Left / 2D-Right Stage".to_owned(),
                subtitle: "NewCM + swash OpenType MATH typesetter, LCS formula morphing, matrices, and Scene3 bridge.".to_owned(),
                cards: [
                    card("MATH", "OpenType MATH + swash", "NewCMMath-Book + dilate_alpha", ["Exact MATH radical/fraction/delim rules", "256-glyph swash alpha atlas + halos", "16-dir x 2-ring 3D label placement"], DiagramVisual::LayeredStack),
                    card("FD/TNA", "Structural Form-Finding", "C_i^T Q C_i x_i = p_i - C_i^T Q C_f x_f", ["Schek 1974 Force Density solver", "Block TNA form & force diagrams", "Pink/blue/yellow rounded matrices"], DiagramVisual::NurbsAndBrepPatch),
                    card("SPLIT", "3D-Left / 2D-Right Stage", "Lens: p_slide = A * p_world + b", ["WebGPU 3D network on LEFT pane", "LCS-morphed TeX slides on RIGHT", "14 interactive YAML decks bundled"], DiagramVisual::WebAndDesktopParity),
                ],
            },
        ),
    ]
}

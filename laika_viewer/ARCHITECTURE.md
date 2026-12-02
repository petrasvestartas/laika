# Laika Viewer Architecture

Laika Viewer is a pure-Rust 3D CAD, inspection, CLI, and MCP workbench built on `laika_rs` (`laika_proto` / `laika_cpp` / `laika_py`), `wgpu` 29, and `egui`/`eframe` 0.34. One workspace compiles natively (`apps/laika-viewer` & `apps/laika-viewer-cli`) and to WebAssembly (`laika_viewer`).

## Layered Crate DAG (`L0` → `L6` + `apps`)

Lower layers never depend on higher layers (`apps/laika-viewer-cli` enforces this invariant on every `cargo xtest` run), and nothing below `L6` depends on `egui`, `eframe`, `winit`, or `rfd`:

| Layer | Crate | Path | Responsibility |
| --- | --- | --- | --- |
| `L0` | `laika-viewer-model` | `crates/model` | `Result<T>`/`Error`, SI `Metres` ↔ `Millimetres` (`Z` up), `EntityId`/`LayerId`/`CommandId`, `ThemeTokens` |
| `L1` | `laika-viewer-geometry` | `crates/geometry` | SI-metre Infinite Reverse-Z `OrbitCamera`, `CPlane`, CAD coords, `12 px` `OSnap`, 13-handle `Gizmo` |
| `L1` | `laika-viewer-mesh` | `crates/mesh` | `Pod` GPU layouts (`24 B` vertex, `112 B` instance), `oct32` normals, `f64` rebasing, `25°` creases |
| `L1` | `laika-viewer-render` | `crates/render` | `wgpu` 29 Reverse-Z passes, analytical AA WGSL, `19×19` `Rg32Uint` pick, PNG readback, vector technical sheets |
| `L3` | `laika-viewer-doc` | `crates/doc` | `Document` over `laika_rs::Session`, `Layer` tree, `SelectionState`, `64`-step protobuf `undo_stack` |
| `L4` | `laika-viewer-io` | `crates/io` | `128 MiB` & `500k`-object guards, Potree 2.0 octrees, `laika_proto` `.pb`/`.json`, `.ply`/`.obj`/`.xyz`, `.laika` archives |
| `L5` | `laika-viewer-engine` | `crates/engine` | `114` dotted lowercase `<area>.<thing>` commands, dual JSON/shorthand parser, JSON Schema |
| `L6` | `laika-viewer-ui-egui` | `crates/ui-egui` | Serde `UiState`, `ThemeTokens` styling, offscreen Reverse-Z `egui` viewport, Command Dock, desktop & touch 3D Gumball |
| `L6` | `laika-viewer-stage` | `crates/stage` | OpenType `MATH` TeX typesetter (`NewCM` + `swash`), Force Density & Thrust Network Analysis, `Scene3` 3D/2D presentations |
| `L6` | `laika-viewer-mcp` | `crates/mcp` | Pure-Rust JSON-RPC 2.0 MCP server (`initialize`, `tools/*`, `resources/*`) |
| `apps` | `laika-viewer` | `apps/laika-viewer` | Native desktop `eframe` + `wgpu` window |
| `apps` | `laika-viewer-cli` | `apps/laika-viewer-cli` | Headless batch `exec`, stdio `mcp`, `schema`, `render-tutorials`, `verify-stages` |
| `web` | `laika_viewer` | `.` | Zero-JS `#[wasm_bindgen(start)]` WebAssembly bundle served by Trunk & GitHub Pages |

## Non-Negotiable Engineering Invariants

1. **Never Crash:** `unsafe_code`, `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, and `unreachable` are denied across all non-test crates.
2. **Unified Dotted Commands:** Every action in UI buttons, Command Dock, CLI `exec`, and MCP `tools/call` invokes `laika_viewer_engine::run_by_id` (`<area>.<thing>[.<variant>]`).
3. **Sub-Micrometre Precision at Survey Scale:** `OrbitCamera` runs in SI metres with Infinite Reverse-Z (`Depth32Float`, `Clear(0.0)`, `GreaterEqual`), while `AnchorRebase` subtracts `f64` camera-anchor coordinates before `f32` GPU upload.

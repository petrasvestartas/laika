# Build and understand Laika Viewer

Reconstruct the complete **Laika Viewer** from an empty Rust workspace to the full `L0`–`L6` layered CAD application (`laika_rs` kernel integration, `wgpu` 29 Reverse-Z renderer, dotted `<area>.<thing>` command engine, data-driven `egui`/`eframe` desktop & WebAssembly workbench, headless CLI, and pure-Rust MCP server).

Every production Rust, WGSL, TOML, and HTML file is compact (`50–560` lines), panic-free (`#![deny(clippy::unwrap_used, clippy::expect_used, unsafe_code)]`), included **in full once** via a live `--8<--` snippet, and **compiled stage-by-stage (`Stage 01` → `Stage 12`)** by `laika-viewer-cli verify-stages`.

## Toolchain

```sh
rustup toolchain install 1.97.1 && rustup default 1.97.1
rustup target add wasm32-unknown-unknown
cargo install trunk --version 0.21.14 --locked
```

## 12-Stage Cumulative Course

1. **[Tutorial 1 · Layered workspace, SI units, IDs and theme tokens](journey/tutorial-one-model.md)** — `L0` `crates/model`: structured `Result`/`Error`, SI metres ↔ CAD millimetres (`Z` up), `<area>.<thing>` `CommandId`, and `ThemeTokens`.
2. **[Tutorial 2 · Reverse-Z SI camera, CPlane, OSnap and 13-handle Gumball](journey/tutorial-two-geometry.md)** — `L1` `crates/geometry`: `OrbitCamera`, Gram-Schmidt `CPlane`, CAD coordinate parser, `12 px` `OSnap`, and skew-ray `Gizmo`.
3. **[Tutorial 3 · Octahedral normals, f64 rebasing and 25° crease extraction](journey/tutorial-three-mesh.md)** — `L1` `crates/mesh`: Cigolle `oct32` codec, `Pod` GPU layouts, `f64` camera rebasing, and diagonal-free CAD edge extraction.
4. **[Tutorial 4 · WGPU 29 Reverse-Z studio passes, Arctic mode and ribbons](journey/tutorial-four-render.md)** — `L1` `crates/render` passes: `144 B` `FrameUniform`, cofactor normals, Studio/Arctic/X-Ray shading, and antialiased screen-space ribbons.
5. **[Tutorial 5 · Cropped Rg32Uint GPU picking, PNG snapshots and Wood diagrams](journey/tutorial-five-picking.md)** — `L1` `crates/render` picking & diagrams: `19×19` scissor `Rg32Uint` ID readback, headless PNG snapshots, and pure-Rust Wood technical sheets.
6. **[Tutorial 6 · Session-backed Document, Layer tree and lossless Undo ring](journey/tutorial-six-document.md)** — `L3` `crates/doc`: `laika_rs::Session` ownership, hierarchical `Layer`s, `SelectionState`, and a `64`-step protobuf `UndoStack`.
7. **[Tutorial 7 · Hostile-input gates, laika_proto .pb/.json, .obj/.xyz and .laika](journey/tutorial-seven-formats.md)** — `L4` `crates/io`: `128 MiB` & `500k`-object guards, cross-language `laika_proto` codecs, `.obj`/`.xyz`, and `.laika` project archives.
8. **[Tutorial 8 · Dotted lowercase engine commands and dual shorthand/JSON parser](journey/tutorial-eight-commands.md)** — `L5` `crates/engine`: `33` `<area>.<thing>` commands with JSON Schema generation and `CPlane`-aware shorthand parsing.
9. **[Tutorial 9 · Data-driven egui workbench and Reverse-Z offscreen viewport](journey/tutorial-nine-ui.md)** — `L6` `crates/ui-egui`: `serde` `UiState`, `ThemeTokens` styling, and offscreen `Rgba8Unorm + Depth32Float` `egui` viewport.
10. **[Tutorial 10 · Pure-Rust Model Context Protocol (MCP) JSON-RPC 2.0 server](journey/tutorial-ten-mcp.md)** — `L6` `crates/mcp`: zero-Python/JS MCP server auto-generated from `COMMANDS` and `UiState`.
11. **[Tutorial 11 · Native desktop app, headless CLI and stage compiler verifier](journey/tutorial-eleven-cli.md)** — `apps/laika-viewer` + `apps/laika-viewer-cli`: local desktop `wgpu` app, batch CLI, and automated `12`-stage verifier.
12. **[Tutorial 12 · Zero-JS WebAssembly viewer, Trunk bundle and Chrome WebGPU](journey/tutorial-twelve-web.md)** — Root `laika_viewer` WASM target, zero-JS `index.html`, URL parameters, and Chrome WebGPU verification.

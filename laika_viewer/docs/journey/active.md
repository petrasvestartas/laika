# Active 12-stage Craft course

Build **Laika Viewer** across **12 strictly additive, individually compiled tutorials** (`Stage 01` → `Stage 12`, `82` verified files, every file `<= 420` lines) following the Craft layered architecture (`L0` → `L6` + `apps`).

![Zero-JS WebAssembly viewer, native desktop parity, and GitHub Pages pipeline](../screenshots/tutorials/explain-12-web.png)

## Stage-by-stage compilation table

| Stage | Layer | Crate / Target | Files | Tutorial | Verified result |
| --- | --- | --- | --- | --- | --- |
| `01` | `L0` | `crates/model` | `7` | [Workspace, SI units, IDs & tokens](tutorial-one-model.md) | `Result<T>`, SI `Metres` ↔ `mm`, `CommandId`, `ThemeTokens` |
| `02` | `L1` | `crates/geometry` | `7` | [Reverse-Z camera, CPlane, OSnap & Gumball](tutorial-two-geometry.md) | Cursor-pinned zoom, `CPlane`, `12 px` `OSnap`, 13-handle `Gizmo` |
| `03` | `L1` | `crates/mesh` | `8` | [Octahedral normals, rebasing & NURBS/BRep](tutorial-three-mesh.md) | `oct32`/`oct16×2`, `f64` rebasing, analytic `BRep` & `NURBS` |
| `04` | `L1` | `crates/render` | `10` | [WGPU 29 studio passes, Arctic & ribbons](tutorial-four-render.md) | Cofactor lighting, Arctic clay, X-Ray, hidden-line ribbons |
| `05` | `L1` | `crates/render` | `6` | [Cropped GPU picking & Wood diagrams](tutorial-five-picking.md) | `19×19` `Rg32Uint` pick, `tutorial-05-pick.png`, `ab_glyph` sheets |
| `06` | `L3` | `crates/doc` | `7` | [Document, Layer tree & Undo ring](tutorial-six-document.md) | `laika_rs::Session` index, `tutorial-06-section.png`, `64`-step `UndoStack` |
| `07` | `L4` | `crates/io` | `6` | [Hostile-input gates & `.laika` archives](tutorial-seven-formats.md) | `128 MiB` firewall, `.pb`/`.json`, `.obj`/`.xyz`, `.laika` |
| `08` | `L5` | `crates/engine` | `9` | [Dotted `<area>.<thing>` command engine](tutorial-eight-commands.md) | `38` commands, shorthand + JSON parser, `tutorial-08-commands.png` |
| `09` | `L6` | `crates/ui-egui` | `6` | [Data-driven `egui` CAD workbench](tutorial-nine-ui.md) | `serde` `UiState`, `ThemeTokens`, offscreen Reverse-Z viewport |
| `10` | `L6` | `crates/mcp` | `3` | [Pure-Rust MCP JSON-RPC 2.0 server](tutorial-ten-mcp.md) | Zero-drift `38`-tool `tools/list`, `tools/call`, `laika://` resources |
| `11` | `apps` | `apps/laika-viewer*` | `7` | [Desktop app, CLI & stage verifier](tutorial-eleven-cli.md) | Local `wgpu` window, `exec --render`, `verify-stages` |
| `12` | `web` | `laika_viewer` (`.`) | `6` | [Zero-JS WebAssembly & Chrome WebGPU](tutorial-twelve-web.md) | `eframe::WebRunner`, Trunk bundle, Chrome Vulkan WebGPU |

## Verify all 12 stages in one command

```sh
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- verify-stages
```

Every stage `01..=12` passes the `<= 420`-line retypeability check, `100%` `--8<--` ownership audit, `cargo clippy -- -D warnings`, `cargo test`, and `cargo check --target wasm32-unknown-unknown`.

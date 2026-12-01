# Active 13-stage Craft course

Build **Laika Viewer** across **13 strictly additive, individually compiled tutorials** (`Stage 01` → `Stage 13`, `212` verified files, every file `<= 280` lines) following the Craft layered architecture (`L0` → `L6` + `apps`).

![Zero-JS WebAssembly viewer, native desktop parity, and GitHub Pages pipeline](../screenshots/tutorials/explain-12-web.png)

## Stage-by-stage compilation table

| Stage | Layer | Crate / Target | Files | Tutorial | Verified result |
| --- | --- | --- | --- | --- | --- |
| `01` | `L0` | `crates/model` | `7` | [Workspace, SI units, IDs & tokens](tutorial-one-model.md) | `Result<T>`, SI `Metres` ↔ `mm`, `CommandId`, `ThemeTokens` |
| `02` | `L1` | `crates/geometry` | `8` | [Reverse-Z camera, CPlane, OSnap & Gumball](tutorial-two-geometry.md) | Cursor-pinned zoom, `CPlane`, `12 px` `OSnap`, 13-handle `Gizmo` |
| `03` | `L1` | `crates/mesh` | `10` | [Octahedral normals, rebasing & NURBS/BRep](tutorial-three-mesh.md) | `oct32`/`oct16×2`, `f64` rebasing, analytic `BRep` & `NURBS` |
| `04` | `L1` | `crates/render` | `13` | [WGPU 29 passes, Rhino3D grid & Arctic shadows](tutorial-four-render.md) | Finite Rhino3D `CPlane` grid, GTAO + floor shadows, ribbons |
| `05` | `L1` | `crates/render` | `7` | [Cropped GPU picking & Wood diagrams](tutorial-five-picking.md) | `19×19` `Rg32Uint` pick, `tutorial-05-pick.png`, `ab_glyph` sheets |
| `06` | `L3` | `crates/doc` | `8` | [Document, Layer tree & Undo ring](tutorial-six-document.md) | `laika_rs::Session` index, `tutorial-06-section.png`, `64`-step `UndoStack` |
| `07` | `L4` | `crates/io` | `6` | [Hostile-input gates & `.laika` archives](tutorial-seven-formats.md) | `128 MiB` firewall, `.pb`/`.json`, `.obj`/`.xyz`, `.laika` |
| `08` | `L5` | `crates/engine` | `10` | [Dotted `<area>.<thing>` command engine](tutorial-eight-commands.md) | `45` commands + `arctic` aliases, `tutorial-08-commands.png` |
| `09` | `L6` + `app` | `ui-egui` + `laika-viewer` | `10` | [Data-driven `egui` workbench & live 3D window](tutorial-nine-ui.md) | `serde` `UiState`, live `SsaoPass`, desktop `wgpu` window |
| `10` | `L6` | `crates/mcp` | `3` | [Pure-Rust MCP JSON-RPC 2.0 server](tutorial-ten-mcp.md) | Zero-drift `45`-tool `tools/list`, `tools/call`, `laika://` resources |
| `11` | `apps` | `apps/laika-viewer-cli` | `8` | [Headless CLI, gallery & stage verifier](tutorial-eleven-cli.md) | `exec --render`, `render-pb`, `verify-stages` |
| `12` | `L6` | `crates/stage` | `61` | [Stage math presentations, TeX, FD & TNA](tutorial-thirteen-stage.md) | `NewCM` OpenType `MATH`, `compas_fd`/`compas_tna`, `14` decks |
| `13` | `web` | `laika_viewer` (`.`) | `12` | [Zero-JS WebAssembly & Chrome WebGPU](tutorial-twelve-web.md) | Standalone `trunk build`, 3D-Left/2D-Right `StageHost`, Chrome WebGPU |

## Verify all 13 stages in one command

```sh
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- verify-stages
```

Every stage `01..=13` passes the `<= 280`-line retypeability check, `100%` `--8<--` ownership audit, monotonic manifest progression, `cargo clippy -- -D warnings`, `cargo test`, `cargo check --target wasm32-unknown-unknown`, and standalone `trunk build`.

# Active 13-stage Craft course

Build **Laika Viewer** across **13 strictly additive, individually compiled tutorials** (`Stage 01` → `Stage 13`, `214` verified files, every file `<= 280` lines) following the Craft layered architecture (`L0` → `L6` + `apps`).

![Zero-JS WebAssembly viewer, native desktop parity, and GitHub Pages pipeline](../screenshots/tutorials/explain-12-web.png)

## Stage-by-stage compilation table

| Stage | Layer | Crate / Target | Files | Tutorial | Verified result |
| --- | --- | --- | --- | --- | --- |
| `01` | `L0` | `crates/model` | `7` | [Workspace, SI units, IDs & tokens](tutorial-one-model.md) | `Result<T>`, SI `Metres` ↔ `mm`, `CommandId`, `ThemeTokens` |
| `02` | `L1` | `crates/geometry` | `9` | [Reverse-Z camera, CPlane, OSnap & Gumball](tutorial-two-geometry.md) | Cursor-pinned zoom, `CPlane`, `7`-tier drag `OSnap`, 13-handle `Gizmo` |
| `03` | `L1` | `crates/mesh` | `10` | [Octahedral normals, shells & Potree spacing](tutorial-three-mesh.md) | `oct32`/`oct16×2`, `1.5 px` pen, unwelded timber creases & Potree spacing |
| `04` | `L1` | `crates/render` | `17` | [Flat-color default, crisp seams, Potree EDL & GTAO](tutorial-four-render.md) | Flat unlit default, `plane_z` + `band_area` seams, Potree `fs_edl`, GTAO |
| `05` | `L1` | `crates/render` | `8` | [Cropped GPU picking & Wood diagrams](tutorial-five-picking.md) | `19×19` `Rg32Uint` + `AsyncPicker`, `tutorial-05-pick.png`, `16` visuals |
| `06` | `L3` | `crates/doc` | `11` | [Document, Layer tree & Undo ring](tutorial-six-document.md) | Flat `DisplaySettings`, `FLAG_POINT_CLOUD`, `tutorial-06-section.png` |
| `07` | `L4` | `crates/io` | `9` | [Hostile-input gates, Potree 2.0 & `.laika`](tutorial-seven-formats.md) | `128 MiB` firewall, Potree `hierarchy.bin`/`octree.bin`, `.ply`/`.xyz` |
| `08` | `L5` | `crates/engine` | `29` | [114 dotted `<area>.<thing>` engine commands](tutorial-eight-commands.md) | `114` commands + `EDL`/`Lighting`/`Arctic` aliases, `7/7` engine tests |
| `09` | `L6` + `app` | `ui-egui` + `laika-viewer` | `30` | [Minimal `egui` workbench & live 3D window](tutorial-nine-ui.md) | `Command:` + hidden `Layers`, drag-only `OSnap`, touch Gumball, desktop `wgpu` app |
| `10` | `L6` | `crates/mcp` | `3` | [Pure-Rust MCP JSON-RPC 2.0 server](tutorial-ten-mcp.md) | Zero-drift `114`-tool `tools/list`, `tools/call`, `laika://` resources |
| `11` | `apps` | `apps/laika-viewer-cli` | `8` | [Headless CLI, gallery & stage verifier](tutorial-eleven-cli.md) | `exec --render`, `render-pb`, `26`-PNG gallery, `13`-stage `verify-stages` |
| `12` | `L6` | `crates/stage` | `61` | [Stage math presentations, TeX, FD & TNA](tutorial-thirteen-stage.md) | `NewCM` OpenType `MATH`, `compas_fd`/`compas_tna`, `14` split decks |
| `13` | `web` | `laika_viewer` (`.`) | `12` | [Zero-JS WebAssembly & Chrome WebGPU](tutorial-twelve-web.md) | Flat-color WebGPU launch, Potree & `StageHost`, standalone `trunk build` |

## Verify all 13 stages in one command

```sh
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- verify-stages
```

Every stage `01..=13` passes the `<= 280`-line retypeability check, `100%` `--8<--` ownership audit, monotonic manifest progression, `cargo clippy -- -D warnings`, `cargo test`, `cargo check --target wasm32-unknown-unknown`, and standalone `trunk build`.

## Run as Standalone Desktop App or Browser WebGPU App

```sh
# 1. Standalone native desktop GUI (flat unlit CAD colour by default; supports Potree folders, .ply, .xyz, .pb, .yaml, .laika):
cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- assets/scenes/view_floor.yaml
# cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- path/to/potree_dir --edl 0.35 --point-size 5

# 2. Headless standalone CLI (batch scripts, Potree/.pb snapshots, and 26-PNG gallery):
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- exec --open assets/scenes/view_floor.yaml --render target/floor-flat.png

# 3. Zero-JS Browser WebGPU app (drag-and-drop Potree metadata.json + hierarchy.bin + octree.bin, ?scene=, ?stage=, ?lit=1, ?arctic=1):
trunk serve --port 8770
```

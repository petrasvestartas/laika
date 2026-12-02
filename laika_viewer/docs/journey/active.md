# 13-Stage Cumulative Architecture Course

Build **Laika Viewer** across **13 strictly additive, individually compiled chapters** (`Stage 01` → `Stage 13`, `214` workspace files) ordered along the acyclic `L0` → `L6` + `apps` dependency graph.

![Browser #canvas CSS, WebGPU backing buffer, and egui logical DPR coordinate mapping plus 3D rebased TeX overlays](../screenshots/tutorials/explain-12-web.png)

## Stage-by-stage compilation map

| Stage | Layer | Crate / Target | Files | Chapter | Verified capability |
| --- | --- | --- | --- | --- | --- |
| `01` | `L0` | `crates/model` | `7` | [Workspace, SI units, IDs & tokens](tutorial-one-model.md) | `Result<T>`, SI `Metres` ↔ `mm`, `CommandId`, `ThemeTokens` |
| `02` | `L1` | `crates/geometry` | `9` | [Reverse-Z camera, CPlane, OSnap & Gumball](tutorial-two-geometry.md) | Cursor-pinned zoom, `CPlane`, 7-tier `OSnap`, 13-handle `Gizmo` |
| `03` | `L1` | `crates/mesh` | `10` | [Octahedral normals, shells & Potree spacing](tutorial-three-mesh.md) | `oct32`/`oct16×2`, `1.5 px` pen, unwelded creases & Potree spacing |
| `04` | `L1` | `crates/render` | `17` | [Reverse-Z passes, Potree EDL, grid & GTAO](tutorial-four-render.md) | Unlit CAD shading, `plane_z` + `band_area` seams, `fs_edl`, GTAO |
| `05` | `L1` | `crates/render` | `8` | [Cropped GPU picking & technical diagrams](tutorial-five-picking.md) | `19×19` `Rg32Uint` + `AsyncPicker`, `tutorial-05-pick.png`, `16` visuals |
| `06` | `L3` | `crates/doc` | `11` | [Document, Layer tree & Undo stack](tutorial-six-document.md) | `DisplaySettings`, `refresh_packet_instances`, `64`-step `undo_stack` |
| `07` | `L4` | `crates/io` | `9` | [Hostile-input gates, Potree 2.0 & `.laika`](tutorial-seven-formats.md) | `128 MiB` firewall, Potree `hierarchy.bin`/`octree.bin`, `.ply`/`.xyz` |
| `08` | `L5` | `crates/engine` | `29` | [114 dotted `<area>.<thing>` engine commands](tutorial-eight-commands.md) | `114` commands + CAD shorthand aliases, `7/7` engine tests |
| `09` | `L6` + `app` | `ui-egui` + `laika-viewer` | `30` | [Interactive `egui` workbench & 3D gestures](tutorial-nine-ui.md) | `Command:` dock, `Layers` tree, marquee/lasso, touch Gumball, desktop app |
| `10` | `L6` | `crates/mcp` | `3` | [Pure-Rust MCP JSON-RPC 2.0 server](tutorial-ten-mcp.md) | `114`-tool `tools/list`, `isError` recovery, `laika://` resources |
| `11` | `apps` | `apps/laika-viewer-cli` | `8` | [Headless CLI, gallery & stage verifier](tutorial-eleven-cli.md) | `exec --render`, `render-pb`, `26`-PNG gallery, `verify-stages` |
| `12` | `L6` | `crates/stage` | `61` | [Stage presentations, OpenType MATH, FD & TNA](tutorial-thirteen-stage.md) | `NewCM` + `swash` `MATH`, `LCS` morphs, FD & TNA solvers, `14` decks |
| `13` | `web` | `laika_viewer` (`.`) | `12` | [Zero-JS WebAssembly & Chrome WebGPU](tutorial-twelve-web.md) | `#session=`, conditional `?live=1`, `StageHost`, standalone `trunk build` |

## Verify all 13 stages in one command

```sh
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- verify-stages
```

`verify-stages` checks the `280`-line file cap, `100%` `--8<--` single-owner snippet coverage across `214` files, acyclic `L0`–`L6` dependencies, monotonic stage manifests, `cargo clippy -- -D warnings`, `cargo test`, `cargo check --target wasm32-unknown-unknown`, and an isolated `trunk build` in Stage `13`.

## Launch on Desktop, Headless CLI or Browser WebGPU

```sh
# 1. Native desktop GUI (supports .yaml, Potree directories, .ply, .xyz, .pb, .obj, and .laika):
cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- assets/scenes/view_floor.yaml

# 2. Headless CLI batch execution and offscreen PNG rendering:
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- exec --open assets/scenes/view_floor.yaml --render target/floor.png

# 3. Zero-JS browser WebGPU application (?scene=, ?stage=, ?lit=1, ?arctic=1, ?live=1):
trunk serve --port 8770
```

# 13-Stage Cumulative Architecture Course

`laika_viewer` compiles in `13` additive stages (`Stage 01`–`Stage 13`, `233` workspace files) along the acyclic `L0`–`L6` dependency graph.

![Browser canvas, WebGPU backing buffer, DPR layout, and 3D rebased TeX overlays](../screenshots/tutorials/explain-12-web.png)

## Stage-by-stage compilation map

| Stage | Layer | Crate / Target | Files | Chapter | Verified capability |
| --- | --- | --- | --- | --- | --- |
| `01` | `L0` | `crates/model` | `7` | [Workspace, SI units, IDs & tokens](tutorial-one-model.md) | `Result<T>`, `Metres` ↔ `Millimetres`, `CommandId`, `ThemeTokens` |
| `02` | `L1` | `crates/geometry` | `9` | [Reverse-Z camera, CPlane, OSnap & Gumball](tutorial-two-geometry.md) | `OrbitCamera`, Reverse-Z, `CPlane`, 7-tier `OSnap`, 13-handle `Gizmo` |
| `03` | `L1` | `crates/mesh` | `17` | [Octahedral normals, GPU NURBS & Potree spacing](tutorial-three-mesh.md) | `oct32`/`oct16×2`, `NurbsGpuTable`, `fast_geometry_bounds`, `PointCloud` |
| `04` | `L1` | `crates/render` | `21` | [Reverse-Z passes, WGSL NURBS, EDL, grid & GTAO](tutorial-four-render.md) | `NurbsGpuPass`, `128 MiB` chunks, `oct16×2` seams, `fs_edl`, `24`-tap GTAO |
| `05` | `L1` | `crates/render` | `10` | [Cropped sub-frustum GPU picking & sheets](tutorial-five-picking.md) | `19×19` (`4.3 KB`) `crop_clip`, `nurbs_pick.wgsl`, `AsyncPicker`, sheets |
| `06` | `L3` | `crates/doc` | `13` | [Document, `BatchCache` & `Transaction` Undo](tutorial-six-document.md) | `64 MiB` `BatchCache`, `O(1)` `id_index`, `RowSpan`, `Transaction` undo |
| `07` | `L4` | `crates/io` | `10` | [Hostile-input gates, Potree 2.0 & `.laika`](tutorial-seven-formats.md) | `128 MiB` gate, `potree_meta.rs`, `hierarchy.bin`/`octree.bin`, `.ply`/`.xyz` |
| `08` | `L5` | `crates/engine` | `29` | [114 dotted `<area>.<thing>` engine commands](tutorial-eight-commands.md) | `114` commands, NURBS surfacing, quadrature, shorthand aliases |
| `09` | `L6` + `app` | `ui-egui` + `laika-viewer` | `32` | [Interactive `egui` workbench & 3D gestures](tutorial-nine-ui.md) | `Command:` dock, `Layers` tree, marquee/lasso, touch Gumball |
| `10` | `L6` | `crates/mcp` | `3` | [Pure-Rust MCP JSON-RPC 2.0 server](tutorial-ten-mcp.md) | `114`-tool `tools/list`, `isError` recovery, `laika://` resources |
| `11` | `apps` | `apps/laika-viewer-cli` | `8` | [Headless CLI, gallery & stage verifier](tutorial-eleven-cli.md) | `exec --render`, `render-pb`, `26`-PNG gallery, `verify-stages` |
| `12` | `L6` | `crates/stage` | `61` | [Stage presentations, OpenType MATH, FD & TNA](tutorial-thirteen-stage.md) | `NewCM` + `swash` `MATH`, `LCS` morphs, FD & TNA, `14` decks |
| `13` | `web` | `laika_viewer` (`.`) | `13` | [Zero-JS WebAssembly & Chrome WebGPU](tutorial-twelve-web.md) | `src/web_app.rs`, `#session=`, `?live=1`, `StageHost`, `trunk build` |

## Verify all 13 stages

```sh
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- verify-stages
```

`verify-stages` checks the `280`-line file cap, single-owner `--8<--` coverage across `233` files, acyclic `L0`–`L6` dependencies, `cargo clippy -- -D warnings`, `cargo test`, `wasm32` compilation, and Stage `13` `trunk build`.

## Launch

```sh
# Desktop GUI (.yaml, Potree dir, .ply, .xyz, .pb, .obj, .laika):
cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- assets/scenes/view_floor.yaml

# Headless CLI batch execution and PNG render:
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- exec --open assets/scenes/view_floor.yaml --render target/floor.png

# Browser WebGPU (?scene=, ?stage=, ?lit=1, ?arctic=1, ?live=1):
trunk serve --port 8770
```

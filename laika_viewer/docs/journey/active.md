# 13-Stage Cumulative Architecture Course

`laika_viewer` compiles in `13` additive stages (`Stage 01`–`Stage 13`, `336` workspace files) along the acyclic `L0`–`L6` dependency graph.

![Laika Viewer L0-L6 modular architecture, FrameComposer WebGPU passes, Document state, and end-user / FastMCP surfaces](../screenshots/tutorials/explain-00-architecture.png)

## Stage-by-stage compilation map

| Stage | Layer | Crate / Target | Files | Chapter | Verified capability |
| --- | --- | --- | --- | --- | --- |
| `01` | `L0` | `crates/model` | `9` | [Workspace, SI units, IDs & tokens](tutorial-one-model.md) | `Result<T>`, `Metres` ↔ `Millimetres`, `CommandId`, `ThemeTokens` |
| `02` | `L1` | `crates/geometry` | `10` | [Reverse-Z camera, CPlane, OSnap & Gumball](tutorial-two-geometry.md) | `OrbitCamera`, Reverse-Z, `CPlane`, 7-tier `OSnap`, 13-handle `Gizmo` |
| `03` | `L1` | `crates/mesh` | `21` | [Octahedral normals, GPU NURBS & Potree spacing](tutorial-three-mesh.md) | `oct32`/`oct16×2`, `NurbsGpuTable`, `fast_geometry_bounds`, `PointCloud`, clustered `MeshPool` |
| `04` | `L1` | `crates/render` | `66` | [Reverse-Z passes, WGSL NURBS, EDL, grid & GTAO](tutorial-four-render.md) | `FrameComposer`, Hi-Z `OcclusionPass`, `NurbsGpuPass`, `oct16×2` seams, `fs_edl`, compute points + GPU LOD, `Realistic` PBR + IBL, `24`-tap GTAO, dirty-row uploads, overlay culling, GPU scene v2 cluster culling + vertex pulling |
| `05` | `L1` | `crates/render` | `23` | [Cropped sub-frustum GPU picking & sheets](tutorial-five-picking.md) | `19×19` `crop_clip` `Rg32Uint`, `nurbs_pick.wgsl`, `AsyncPicker`, sheets |
| `06` | `L3` | `crates/doc` | `30` | [Document, `BatchCache`, ray pick & `Transaction` Undo](tutorial-six-document.md) | `256 MiB` shape-keyed `BatchCache`, world rows, dirty-row refresh, instances, `O(1)` `id_index`, `RowSpan` `ray_pick_packet`, undo |
| `07` | `L4` | `crates/io` | `12` | [Untrusted-input gates, Potree 2.0 & `.laika`](tutorial-seven-formats.md) | `512 MiB` gate, `FormatDriver`, `potree_meta.rs`, `octree.bin`, `.ply`/`.xyz` |
| `08` | `L5` | `crates/engine` | `36` | [118 dotted `<area>.<thing>` engine commands](tutorial-eight-commands.md) | `19`-domain `118` commands, NURBS surfacing, quadrature, `save_canonical_laika` |
| `09` | `L6` + `app` | `ui-egui` + `laika-viewer` | `36` | [Interactive `egui` workbench & 3D gestures](tutorial-nine-ui.md) | `Command:` dock, `LayerRollup` tree, `GizmoDragSession`, touch Gumball |
| `10` | `L6` | `crates/mcp` | `3` | [Pure-Rust MCP & Python `FastMCP` server](tutorial-ten-mcp.md) | `118` commands + `command.run`, `laika://` & `scene://`, `131`-tool `FastMCP` |
| `11` | `apps` | `apps/laika-viewer-cli` | `9` | [Headless CLI, gallery & stage verifier](tutorial-eleven-cli.md) | `exec`, `inspect`, `convert`, `render-pb`, `26`-PNG gallery, `verify-stages` |
| `12` | `L6` | `crates/stage` | `63` | [Stage presentations, OpenType MATH, FD & TNA](tutorial-thirteen-stage.md) | `NewCM` + `swash` `MATH`, `LCS` morphs, FD & TNA, `14` YAML decks |
| `13` | `web` | `laika_viewer` (`.`) | `18` | [Rust `Viewer` API, Cargo features & WebGPU](tutorial-twelve-web.md) | `Viewer`, `[features]`, `src/web_app.rs`, `src/web_api.rs`, `StageHost` |

## End-User Interfaces, Modular `[features]`, and Agent Skills

- **End-User Interfaces:** Rust `laika_viewer::Viewer` (`laika_viewer::prelude::*`) for in-process CAD modeling, ray/GPU picking, and PNG/`.laika` output; native desktop `laika-viewer`; headless `laika-viewer-cli` (`exec`, `inspect`, `convert`, `render-pb`, `mcp`); browser WebGPU + `window.wasmBindings` (`src/web_api.rs`); and declarative Stage YAML decks (`examples/stage/`).
- **Modular Architecture (`L0` → `L6` & Cargo `[features]`):** Acyclic crate layers gated by root `[features]` — `headless`, `ui`, `stage`, `mcp`, `potree`, `arctic`, and `nurbs-gpu` — so embedders compile only required subsystems.
- **Agent Skills & FastMCP (`laika_mcp/` & `.agents/skills` / `.claude/skills`):** `python3 -m laika_mcp.server` (`laika_mcp.ViewerCliClient`, `131` tools + `7` resources) and repository skills `/laika_viewer`, `/laika_viewer_stages`, `/laika_viewer_extend`, `/laika_viewer_mcp`, and `/laika_viewer_math` (`/laika_viewer_math_scene`, `/laika_viewer_math_steps`, `/laika_viewer_math_motion`, `/laika_viewer_math_publish`).

## Verify all 13 stages

```sh
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- verify-stages
```

`verify-stages` checks the `280`-line file cap, single-owner `--8<--` coverage across `336` files, acyclic `L0`–`L6` dependencies, `cargo clippy -- -D warnings`, `cargo test`, `wasm32` compilation, and Stage `13` `trunk build`.

## Launch

```sh
# Desktop GUI (.yaml, Potree dir, .ply, .xyz, .pb, .obj, .laika):
cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- assets/scenes/view_floor.yaml

# Headless CLI batch execution, inspection, conversion, and PNG render:
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- exec --open assets/scenes/view_floor.yaml --render target/floor.png

# Browser WebGPU (?scene=, ?stage=, ?lit=1, ?arctic=1, ?live=1):
trunk serve --port 8770
```

# Build and understand Laika Viewer

`laika_viewer` builds an `L0`–`L6` 3D CAD, Potree 2.0 point-cloud, MCP JSON-RPC, and mathematical presentation viewer from an empty Rust directory. Thirteen cumulative chapters own all `340` workspace files, each included once via `--8<--` and compiled in isolation by `laika-viewer-cli verify-stages`.

![Laika Viewer L0-L6 modular architecture, FrameComposer WebGPU passes, Document state, and end-user / FastMCP surfaces](screenshots/tutorials/explain-00-architecture.png)

## Toolchain and Sibling Kernel Checkout

```sh
rustup toolchain install stable --component rustfmt clippy
rustup target add wasm32-unknown-unknown
cargo install trunk --version 0.21.14 --locked

mkdir -p laika-course/laika_viewer/src && cd laika-course
git clone --depth 1 https://github.com/petrasvestartas/laika_rs.git
git clone --depth 1 --filter=blob:none --sparse https://github.com/petrasvestartas/laika.git _r && git -C _r sparse-checkout set laika_viewer/assets laika_viewer/examples && cp -r _r/laika_viewer/assets _r/laika_viewer/examples laika_viewer/ && rm -rf _r && cd laika_viewer
```

## End-User Interfaces

- **Rust `laika_viewer::Viewer` (`laika_viewer::prelude::*`):** Embeddable CAD facade (`Viewer::new`, `Viewer::open`, `from_bytes`, `add_box`, `add_brep`, `add_nurbs_surface`, `add_text`, `run`, `run_id`, `pick_screen`, `pick_gpu`, `save_png`, `to_laika_bytes`, `to_obj`).
- **Native Desktop (`laika-viewer`):** Interactive `egui` + `wgpu` workbench with the `30 px` `Command:` dock, virtualized `Layers` tree, `OSnap` dragging, marquee/lasso selection, and 13-handle 3D Gumball.
- **Headless CLI (`laika-viewer-cli`):** Batch `exec`, scene `inspect`, format `convert`, studio `.pb` `render-pb`, stdio JSON-RPC `mcp` (`serve --stdio`), `schema`, `render-tutorials`, and `verify-stages`.
- **Browser WebGPU & JS (`window.wasmBindings` / `src/web_api.rs`):** Trunk WebAssembly bundle on `<canvas id="canvas">` supporting `?scene=`, `?stage=`, `?live=`, `#session=`, and `#[wasm_bindgen]` bridges (`execute_command_json`, `load_scene_bytes`, `export_scene_laika`, `scene_summary_json`, `pick_viewport_json`, `ui_state_json`, `reload_scene`).
- **Stage YAML Decks (`examples/stage/`):** 3D-Left / 2D-Right interactive mathematical lectures combining OpenType `MATH` TeX, `LCS` formula morphs, Schek Force Density, and Block Thrust Network Analysis.

## Modular Architecture (`L0` → `L6` & Cargo `[features]`)

Lower layers never depend on higher layers, nothing below `L6` links `egui`, `eframe`, `winit`, or `rfd`, and every library crate compiles for `wasm32-unknown-unknown`:

- **Layer DAG:** `L0` `crates/model` → `L1` `crates/geometry`, `crates/mesh`, `crates/render` (`FrameComposer`) → `L3` `crates/doc` (`Document`) → `L4` `crates/io` (`512 MiB` gates) → `L5` `crates/engine` (`118` commands) → `L6` `crates/ui-egui`, `crates/stage`, `crates/mcp` → `apps/laika-viewer`, `apps/laika-viewer-cli`, and root `laika_viewer`.
- **Root Cargo `[features]`:** `headless` (`L0`–`L5` + `Viewer`), `ui` (`egui`/`eframe` + `laika-viewer-ui-egui`), `stage` (`ui` + `laika-viewer-stage`), `mcp` (`laika-viewer-mcp`), `potree` (Potree 2.0 octrees), `arctic` (GTAO + contact shadows), and `nurbs-gpu` (WGSL rational NURBS curve/surface passes).

## Agent Skills & FastMCP (`laika_mcp/` & `.agents/skills` / `.claude/skills`)

- **MCP Servers:** `laika-viewer-cli mcp` exposes all `118` CAD commands plus `command.run` and `laika://` / `scene://` resources over stdio; Python `python3 -m laika_mcp.server` (`laika_mcp.ViewerCliClient`) wraps that binary into a `131`-tool `FastMCP` server adding `cli_exec(...)`, `render_pb(...)`, `stage_*`, `course_*`, and `skills_list()`.
- **Repository Skills:** `/laika_viewer` (API, CLI, WebAssembly, and `118`-command reference), `/laika_viewer_stages` (`13`-stage DAG, `[features]`, and `280`-line audit gates), `/laika_viewer_extend` (adding commands, formats, GPU passes, UI panels, or Stage macros), `/laika_viewer_mcp` (`.mcp.json`, `FastMCP`, and 3-way `.laika` parity), and `/laika_viewer_math` (`/laika_viewer_math_scene`, `/laika_viewer_math_steps`, `/laika_viewer_math_motion`, `/laika_viewer_math_publish`).

## 13-Chapter Engineering Course

1. **[Tutorial 1 · Layered workspace, SI units, IDs and theme tokens](journey/tutorial-one-model.md)** — `L0` `crates/model` (`9` files): `Result`/`Error`, SI `Metres` ↔ `Millimetres` (`+Z` up), `EntityId`, `CommandId`, `ThemeTokens`.
2. **[Tutorial 2 · Reverse-Z SI camera, CPlane, OSnap and 13-handle Gumball](journey/tutorial-two-geometry.md)** — `L1` `crates/geometry` (`10` files): `OrbitCamera`, Infinite Reverse-Z projection, `CPlane`, coordinate parser, 7-tier `OSnap`, skew-ray `Gizmo`.
3. **[Tutorial 3 · Octahedral normals, f64 rebasing and analytic NURBS/BRep extraction](journey/tutorial-three-mesh.md)** — `L1` `crates/mesh` (`21` files): `oct32`/`oct16×2` codecs, `NurbsGpuTable` (`order ≤ 8`), `AnchorRebase`, `BRep`/`Mesh` creases, `fast_geometry_bounds`, `PointCloud` spacing, shuffled Morton batches.
4. **[Tutorial 4 · WebGPU Reverse-Z studio passes, analytical edge anti-aliasing, Potree EDL splats, CPlane grid and Arctic GTAO](journey/tutorial-four-render.md)** — `L1` `crates/render` (`66` files): GPU frustum and Hi-Z occlusion culling, GPU scene v2 (shared mesh pool, row and cluster culling, vertex pulling), overlay culling against an ink pyramid, compute point rasterization with GPU LOD, `FrameComposer`, `304 B` `FrameUniform`, WGSL `nurbs_surf`/`nurbs_curve`, paged `TriangleStrip` splats, `R16Float` caps, `CPlane` grid, `R8Unorm` GTAO, `Realistic` PBR + IBL + cached key shadow.
5. **[Tutorial 5 · Cropped Rg32Uint GPU picking, async readback, offscreen PNG snapshots and vector technical sheets](journey/tutorial-five-picking.md)** — `L1` `crates/render` (`23` files): `19×19` `crop_clip` `Rg32Uint` + `nurbs_pick.wgsl`, `AsyncPicker`, headless PNG readback, vector technical sheets, compute point parity tests.
6. **[Tutorial 6 · CAD Document, Control Cages, Clipping Planes, Ray Picking, and Undo](journey/tutorial-six-document.md)** — `L3` `crates/doc` (`30` files): `256 MiB` shape-keyed `BatchCache`, cached world rows, session instances, `O(1)` `id_index`/`guid_index`, `RowSpan` `ray_pick_packet`, `Transaction`-backed `undo_stack`, `ClipMode`, `ControlNet`.
7. **[Tutorial 7 · Untrusted-Input Gates, Format Drivers, Potree 2.0 Octrees, PLY/OBJ/XYZ, and .laika Archives](journey/tutorial-seven-formats.md)** — `L4` `crates/io` (`12` files): `512 MiB` & `500k`-object guards, `FormatDriver`, `potree_meta.rs`, `hierarchy.bin` + `octree.bin`, `.ply`/`.xyz`/`.obj`, `.laika`.
8. **[Tutorial 8 · 118 CAD Engine Commands, NURBS Surfacing, Topological Editing, and Quadrature](journey/tutorial-eight-commands.md)** — `L5` `crates/engine` (`36` files): `19`-domain `118`-command registry, `Loft`/`Sweep1`/`Sweep2`/`Network`, Gauss–Legendre quadrature, `save_canonical_laika`.
9. **[Tutorial 9 · Interactive egui workbench, Command Dock, Layers tree and 3D gestures](journey/tutorial-nine-ui.md)** — `L6` `crates/ui-egui` + `apps/laika-viewer` (`38` files): `Command:` dock, virtualized `LayerRollup` tree, `FrameComposer` viewport, `OSnap` drags, marquee/lasso, desktop & touch Gumball.
10. **[Tutorial 10 · Pure-Rust Model Context Protocol (MCP) & FastMCP server](journey/tutorial-ten-mcp.md)** — `L6` `crates/mcp` (`3` files) + `laika_mcp/`: synchronous JSON-RPC 2.0 `McpServer`, `.mcp.json` setup, `131`-tool Python `FastMCP` parity.
11. **[Tutorial 11 · Headless CLI, 26-figure gallery and 13-stage compiler verifier](journey/tutorial-eleven-cli.md)** — `apps/laika-viewer-cli` (`9` files): `exec`, `inspect`, `convert`, `render-pb`, `mcp`, `schema`, `render-tutorials`, `audit.rs`, `verify-stages`.
12. **[Tutorial 12 · Stage mathematical presentations, OpenType MATH TeX, FD and TNA](journey/tutorial-thirteen-stage.md)** — `L6` `crates/stage` (`63` files): `NewCM` + `swash` OpenType `MATH`, `LCS` morphs, Schek Force Density, Block TNA, `Scene3` YAML decks.
13. **[Tutorial 13 · Rust Viewer API, modular features, WebAssembly bundle and Chrome WebGPU](journey/tutorial-twelve-web.md)** — Root `laika_viewer` (`19` files): `Viewer` & `prelude`, Cargo `[features]`, `Trunk.toml`, `src/web_app.rs`, `src/web_api.rs`, `StageHost`.

## Desktop, CLI and Browser WebGPU Workflows

| Workflow | Desktop (`laika-viewer` / `laika-viewer-cli`) | Browser WebGPU (`trunk serve` / static host) |
| --- | --- | --- |
| **Unlit CAD view** | `cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- assets/scenes/view_floor.yaml` | `trunk serve --port 8770` → `http://127.0.0.1:8770/?data=off` |
| **Lighting & Arctic GTAO** | Soft shading by default; `--unlit` / `--arctic`, key `A`, or `View Default` / `View Flat` / `View Arctic` | `?lit=0` / `?arctic=1`, key `A`, or the same commands |
| **Potree 2.0 octree** | `laika-viewer path/to/potree_dir --edl 0.35 --point-size 5` or folder drop | `?scene=...`, `open <url>/metadata.json`, or drop all 3 files |
| **CAD & scan files** | CLI path, `open <path>` / `import <path>`, `inspect`, `convert`, or file drop | `?scene=`, `open` / `import` picker, `#session=<base64>`, `load_scene_bytes`, or file drop |
| **PNG & `.laika` export** | `view.screenshot out.png`, `--capture out.png`, `save scene.laika`, or `exec --render` | `view.screenshot` (`laika-viewport.png`), `save` (`scene.laika`), or `export_scene_laika` |

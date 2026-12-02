# Build and understand Laika Viewer

Reconstruct the complete **Laika Viewer** from an empty Rust folder to the full `L0`–`L6` layered CAD, Potree point-cloud & mathematical presentation application (`laika_rs` `BRep` & rational `NURBS` boundary-only extraction, flat unlit CAD color by default, `session_viewer` Potree world-spacing splat + Reverse-Z Eye-Dome Lighting shader, Potree 2.0 `metadata.json`/`hierarchy.bin`/`octree.bin` + `.ply` + RGB `.xyz` loaders, finite McNeel Rhino3D `CPlane` construction grid, half-res `Arctic` GTAO + floor shadows + exterior silhouettes, `<= 6` arbitrary `Clipping Plane`s, `4x MSAA` 13-handle 3D Gumball, `114` dotted `<area>.<thing>` engine commands + Session Viewer aliases, minimal `Command:` dock + on-demand `Layers` tab, OpenType `MATH` TeX + `compas_fd` / `compas_tna` 3D-Left / 2D-Right Stage presentations, headless CLI, and pure-Rust MCP server).

Every single one of the **`214` workspace files** is compact (`<= 280` lines), panic-free (`#![deny(clippy::unwrap_used, clippy::expect_used, unsafe_code)]`), included **in full once** via its own `### Step` `--8<--` snippet, and **compiled stage-by-stage (`Stage 01` → `Stage 13`, including a standalone zero-hook `trunk build`)** by `laika-viewer-cli verify-stages`.

## Toolchain & Sibling Kernel Checkout

```sh
rustup toolchain install stable --component rustfmt clippy
rustup target add wasm32-unknown-unknown
cargo install trunk --version 0.21.14 --locked

# Bootstrap sibling `laika_rs` plus binary font/scene/deck assets into an empty `laika_viewer/` workspace:
mkdir -p laika-course/laika_viewer/src && cd laika-course
git clone --depth 1 https://github.com/petrasvestartas/laika_rs.git
git clone --depth 1 --filter=blob:none --sparse https://github.com/petrasvestartas/laika.git _r && git -C _r sparse-checkout set laika_viewer/assets laika_viewer/examples && cp -r _r/laika_viewer/assets _r/laika_viewer/examples laika_viewer/ && rm -rf _r && cd laika_viewer
```

## 13-Stage Cumulative Course

1. **[Tutorial 1 · Layered workspace, SI units, IDs and theme tokens](journey/tutorial-one-model.md)** — `L0` `crates/model` (`7` files): empty-folder workspace bootstrap, `Result`/`Error`, SI metres ↔ CAD millimetres (`Z` up), `<area>.<thing>` `CommandId`, and `ThemeTokens`.
2. **[Tutorial 2 · Reverse-Z SI camera, CPlane, OSnap and 13-handle Gumball](journey/tutorial-two-geometry.md)** — `L1` `crates/geometry` (`9` files): `OrbitCamera` (`z_near = 0.02 * d`), Reverse-Z `projection`, Gram-Schmidt `CPlane`, CAD coordinate parser, manipulation-only `7`-tier `OSnap`, and skew-ray `Gizmo`.
3. **[Tutorial 3 · Octahedral normals, boundary-only NURBS/BRep and Potree spacing](journey/tutorial-three-mesh.md)** — `L1` `crates/mesh` (`10` files): Cigolle `oct32` & `oct16×2` codecs, `f64` camera rebasing, uniform `1.5 px` CAD pen, unwelded timber polyhedron creases + boundary-only open BRep/NURBS/vault shells, and `session_viewer` Potree `PointCloud` world spacing.
4. **[Tutorial 4 · Flat-color default, crisp board-to-board seams, Potree EDL and Arctic GTAO](journey/tutorial-four-render.md)** — `L1` `crates/render` passes (`17` files): `304 B` `FrameUniform` (`±dpr` HiDPI scaling), flat unlit CAD color by default, `band_area` pixel-square AA + screen-affine `plane_z` board-to-board edge visibility, pixel-snapped Potree splat + sky-safe Reverse-Z `fs_edl`, finite Rhino3D `CPlane` grid, half-res `R8Unorm` GTAO + floor shadows, and `12 px` SDF arrowheads.
5. **[Tutorial 5 · Cropped Rg32Uint GPU picking, PNG snapshots and Wood diagrams](journey/tutorial-five-picking.md)** — `L1` `crates/render` picking & diagrams (`8` files): `19×19` scissor `Rg32Uint` + `AsyncPicker` (with exact Potree circular disc picking), **first headless GPU Arctic PNG** (`target/tutorial-05-pick.png`), and pure-Rust Wood technical sheets.
6. **[Tutorial 6 · Session-backed Document, Layer tree and lossless Undo ring](journey/tutorial-six-document.md)** — `L3` `crates/doc` (`11` files): `laika_rs::Session` ownership, flat-color `DisplaySettings`, `FLAG_POINT_CLOUD`, `geom_revision` vs `O(records)` `refresh_packet_instances` fast multi-element drags, and `64`-step protobuf `UndoStack` (`target/tutorial-06-section.png`).
7. **[Tutorial 7 · Hostile-input gates, Potree 2.0 octrees, .ply/.xyz/.obj and .laika](journey/tutorial-seven-formats.md)** — `L4` `crates/io` (`9` files): `128 MiB` & `500k`-object guards, Potree 2.0 `metadata.json` + `22`-byte `hierarchy.bin` + `octree.bin` octree decoder, ASCII/binary `.ply`, RGB+normal `.xyz`, connected `view_floor.pb`, and `.laika` archives.
8. **[Tutorial 8 · 114 dotted engine commands, EDL, clipping and Session aliases](journey/tutorial-eight-commands.md)** — `L5` `crates/engine` (`29` files): `114` `<area>.<thing>` commands + Session Viewer / Rhino3D aliases (`EDL`, `Lighting`, `Arctic`, `Layers On`, `Clipping Plane`, `Sweep2`, `Text`, ...).
9. **[Tutorial 9 · Minimal Session Viewer egui interface, Command Dock and Layers tab](journey/tutorial-nine-ui.md)** — `L6` `crates/ui-egui` + `apps/laika-viewer` (`30` files): minimal `32 px` `Command:` dock + hidden-until-requested `Layers` panel, dirty-frame caching (`0` idle GPU passes), drag-only `OSnap`, desktop & mobile touch 13-handle 3D Gumball, and **live interactive desktop CAD window**.
10. **[Tutorial 10 · Pure-Rust Model Context Protocol (MCP) JSON-RPC 2.0 server](journey/tutorial-ten-mcp.md)** — `L6` `crates/mcp` (`3` files): zero-Python/JS MCP server auto-generated from all `114` `COMMANDS` and `UiState`.
11. **[Tutorial 11 · Headless CLI, 26-PNG gallery and 13-stage compiler verifier](journey/tutorial-eleven-cli.md)** — `apps/laika-viewer-cli` (`8` files): batch `exec --render` & `render-pb` CLI, pure-Rust `26`-image tutorial gallery, `<= 280`-line audit, and automated `13`-stage student verifier.
12. **[Tutorial 12 · Stage math presentations, OpenType MATH TeX, FD and TNA](journey/tutorial-thirteen-stage.md)** — `L6` `crates/stage` (`61` files): `NewCM` + `swash` OpenType `MATH` typesetter, LCS formula morphing, rounded matrices, `compas_fd` & `compas_tna` solvers, unclipped node-rim arrowheads, and 3D-Left / 2D-Right presentations across all `14` decks.
13. **[Tutorial 13 · Zero-JS WebAssembly viewer, standalone Trunk bundle and Chrome WebGPU](journey/tutorial-twelve-web.md)** — Root `laika_viewer` WASM target (`12` files): flat-color WebGPU launch, standalone zero-hook `Trunk.toml`, Potree & `view_floor` scene loading, `#session=`, `?live=1`, `?stage=`, 3D `$TeX$` overlays, and Chrome WebGPU verification.

## Running Both on Web and as a Standalone Desktop App

Every feature built in Tutorials `1..13` executes through the same `L0..L6` Rust crates (`LaikaWorkbench` + `laika-viewer-render` + `laika-viewer-io` + `laika-viewer-engine`) across **native standalone desktop**, **headless CLI**, and **browser WebGPU**:

| Workflow | Standalone Desktop (`laika-viewer` / `laika-viewer-cli`) | Browser WebGPU (`trunk serve` / GitHub Pages) |
| --- | --- | --- |
| **Default flat unlit CAD view** | `cargo run -p laika-viewer -- assets/scenes/view_floor.yaml` (`lighting: false`, `ShadedEdges`) | `trunk serve --port 8770` → `http://127.0.0.1:8770/?data=off` (`lighting: false`, `ShadedEdges`) |
| **Toggle Lighting or Arctic GTAO** | `--lit` / `--arctic` flags, press `A`, or type `view.lighting` / `view.arctic` | `?lit=1` / `?arctic=1`, press `A`, or type `view.lighting` / `view.arctic` |
| **Potree 2.0 (`metadata.json` + `hierarchy.bin` + `octree.bin`)** | `cargo run -p laika-viewer -- path/to/potree_dir --edl 0.35 --point-size 5`, `open path/to/potree_dir`, or drag folder onto window | `?scene=...`, `open <url>/metadata.json` (auto-fetches siblings), or **drag-and-drop / multi-select `metadata.json` + `hierarchy.bin` + `octree.bin` together** |
| **`.ply` / RGB `.xyz` / `.pb` / `.json` / `.obj` / `.laika`** | CLI path argument, `open <path>` / `import <path>`, or drag-and-drop | `?scene=`, `open` / `import` multi-file picker, `#session=<base64>`, or drag-and-drop |
| **PNG screenshot & `.laika` save** | `view.screenshot out.png`, `--capture out.png`, `save scene.laika`, or `laika-viewer-cli exec --render out.png` | `view.screenshot` (`laika-viewport.png` download) and `save` (`scene.laika` download) |

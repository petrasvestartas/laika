# Build and understand Laika Viewer

Reconstruct **Laika Viewer** from an empty Rust directory into a complete `L0`–`L6` 3D CAD, Potree 2.0 point-cloud, headless CLI/MCP, and interactive mathematical presentation system. Across `13` cumulative chapters (`214` source files, every file included in full once via its own `### Step` `--8<--` listing and compiled in isolation by `laika-viewer-cli verify-stages`), you build every subsystem from first principles—from SI/millimetre Reverse-Z cameras, Cigolle octahedral normals, and WebGPU studio shaders up to OpenType `MATH` typesetting, Force Density and Thrust Network Analysis solvers, and a zero-JavaScript WebAssembly bundle.

## Toolchain and Sibling Kernel Checkout

```sh
rustup toolchain install stable --component rustfmt clippy
rustup target add wasm32-unknown-unknown
cargo install trunk --version 0.21.14 --locked

# Bootstrap sibling `laika_rs` plus font, scene, and presentation assets into `laika_viewer/`:
mkdir -p laika-course/laika_viewer/src && cd laika-course
git clone --depth 1 https://github.com/petrasvestartas/laika_rs.git
git clone --depth 1 --filter=blob:none --sparse https://github.com/petrasvestartas/laika.git _r && git -C _r sparse-checkout set laika_viewer/assets laika_viewer/examples && cp -r _r/laika_viewer/assets _r/laika_viewer/examples laika_viewer/ && rm -rf _r && cd laika_viewer
```

## 13-Chapter Engineering Course

1. **[Tutorial 1 · Layered workspace, SI units, IDs and theme tokens](journey/tutorial-one-model.md)** — `L0` `crates/model` (`7` files): acyclic layer contract, `Result`/`Error`, SI metres ↔ CAD millimetres (`Z` up), `<area>.<thing>` `CommandId`, and `ThemeTokens`.
2. **[Tutorial 2 · Reverse-Z SI camera, CPlane, OSnap and 13-handle Gumball](journey/tutorial-two-geometry.md)** — `L1` `crates/geometry` (`9` files): `OrbitCamera` (`z_near = 0.02 * d`), Infinite Reverse-Z projection, Gram–Schmidt `CPlane`, CAD coordinate parser, 7-tier `OSnap`, and skew-ray `Gizmo` drag math.
3. **[Tutorial 3 · Octahedral normals, boundary-only NURBS/BRep and Potree spacing](journey/tutorial-three-mesh.md)** — `L1` `crates/mesh` (`10` files): Cigolle `oct32` & `oct16×2` codecs, `f64` camera rebasing, `1.5 px` CAD pen strokes, unwelded polyhedron creases, boundary-only open shells, and `PointCloud` world spacing.
4. **[Tutorial 4 · Reverse-Z WebGPU passes, Potree EDL, CPlane grid and Arctic GTAO](journey/tutorial-four-render.md)** — `L1` `crates/render` passes (`17` files): `304 B` `FrameUniform`, unlit CAD colour, `band_area` + `plane_z` seam visibility, pixel-snapped Potree splats + Reverse-Z `fs_edl`, finite `CPlane` grid, half-res `R8Unorm` GTAO + floor shadows, and `12 px` SDF arrowheads.
5. **[Tutorial 5 · Cropped Rg32Uint GPU picking, PNG snapshots and technical diagrams](journey/tutorial-five-picking.md)** — `L1` `crates/render` picking & diagrams (`8` files): `19×19` scissored `Rg32Uint` + `AsyncPicker`, headless offscreen PNG readback (`target/tutorial-05-pick.png`), and pure-Rust vector technical sheets.
6. **[Tutorial 6 · CAD Document, Control Cages, Clipping Planes, and Lossless Undo](journey/tutorial-six-document.md)** — `L3` `crates/doc` (`11` files): `laika_rs::Session` ownership, `DisplaySettings`, NURBS control-cage sub-selection, `O(records)` `refresh_packet_instances` transform updates, and `64`-step protobuf `undo_stack`.
7. **[Tutorial 7 · Hostile-Input Gates, Potree 2.0 Octrees, PLY/OBJ/XYZ, and .laika Archives](journey/tutorial-seven-formats.md)** — `L4` `crates/io` (`9` files): `128 MiB` & `500k`-object guards, Potree 2.0 `metadata.json` + `22`-byte `hierarchy.bin` + `octree.bin` decoder, `.ply`/`.xyz`/`.obj` importers, and `.laika` archives.
8. **[Tutorial 8 · 114 CAD Engine Commands, NURBS Surfacing, Topological Editing, and Quadrature](journey/tutorial-eight-commands.md)** — `L5` `crates/engine` (`29` files): `114` `<area>.<thing>` commands, `Loft`/`Sweep1`/`Sweep2`/`Network` surfacing, Gauss–Legendre area/volume quadrature, and multi-word CAD shorthand (`EDL`, `Lighting`, `Arctic`, `Layers On`, `Clipping Plane`).
9. **[Tutorial 9 · Interactive egui workbench, Command Dock, Layers tree and 3D gestures](journey/tutorial-nine-ui.md)** — `L6` `crates/ui-egui` + `apps/laika-viewer` (`30` files): `30 px` `Command:` dock, on-demand `Layers` tree, Kay–Kajiya / Möller–Trumbore picking, horizon-safe `OSnap` drags, marquee/lasso selection, desktop & touch 3D Gumball, and standalone desktop window.
10. **[Tutorial 10 · Pure-Rust Model Context Protocol (MCP) JSON-RPC 2.0 server](journey/tutorial-ten-mcp.md)** — `L6` `crates/mcp` (`3` files): synchronous JSON-RPC 2.0 MCP server synthesized directly from `COMMANDS` with two-tier `isError` recovery and `laika://` state resources.
11. **[Tutorial 11 · Headless CLI, 26-figure gallery and 13-stage compiler verifier](journey/tutorial-eleven-cli.md)** — `apps/laika-viewer-cli` (`8` files): headless `exec --render` and `.pb.gz` `render-pb` pipelines, `26`-PNG tutorial gallery, static architecture audit, and isolated `13`-stage compiler verifier.
12. **[Tutorial 12 · Stage mathematical presentations, OpenType MATH TeX, FD and TNA](journey/tutorial-thirteen-stage.md)** — `L6` `crates/stage` (`61` files): `NewCM` + `swash` OpenType `MATH` typesetter, Euclidean halos, 3-pass `LCS` morphing, rounded sign matrices, Schek Force Density & Block TNA solvers, and 3D-Left / 2D-Right `Scene3` decks.
13. **[Tutorial 13 · Zero-JS WebAssembly viewer, Trunk bundle and Chrome WebGPU](journey/tutorial-twelve-web.md)** — Root `laika_viewer` WASM target (`12` files): zero-hook `Trunk.toml`, traversal-safe scene routing, `#session=`, conditional `?live=1` polling, 3D `$TeX$` overlays, `StageHost`, and browser WebGPU launch.

## Desktop, CLI and Browser WebGPU Workflows

Every workflow executes through the same `L0`–`L6` Rust crates across native desktop, headless CLI, and browser WebGPU:

| Workflow | Standalone Desktop (`laika-viewer` / `laika-viewer-cli`) | Browser WebGPU (`trunk serve` / static host) |
| --- | --- | --- |
| **Default unlit CAD view** | `cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- assets/scenes/view_floor.yaml` | `trunk serve --port 8770` → `http://127.0.0.1:8770/?data=off` |
| **Toggle Lighting or Arctic GTAO** | `--lit` / `--arctic` flags, press `A`, or `view.lighting` / `view.arctic` | `?lit=1` / `?arctic=1`, press `A`, or `view.lighting` / `view.arctic` |
| **Potree 2.0 (`metadata.json` + `hierarchy.bin` + `octree.bin`)** | `cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- path/to/potree_dir --edl 0.35 --point-size 5` or drag folder | `?scene=...`, `open <url>/metadata.json` (prefetches siblings), or drag-and-drop all 3 files |
| **`.ply` / `.xyz` / `.pb` / `.json` / `.obj` / `.laika`** | CLI path argument, `open <path>` / `import <path>`, or drag-and-drop | `?scene=`, `open` / `import` multi-file picker, `#session=<base64>`, or drag-and-drop |
| **PNG screenshot & `.laika` archive** | `view.screenshot out.png`, `--capture out.png`, `save scene.laika`, or `laika-viewer-cli exec --render out.png` | `view.screenshot` (`laika-viewport.png` download) and `save` (`scene.laika` download) |

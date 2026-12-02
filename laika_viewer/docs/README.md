# Build and understand Laika Viewer

`laika_viewer` builds an `L0`–`L6` 3D CAD, Potree 2.0 point-cloud, MCP JSON-RPC, and math presentation viewer from an empty Rust directory. Thirteen cumulative chapters own all `233` workspace files, each included once via `--8<--` and compiled in isolation by `laika-viewer-cli verify-stages`.

## Toolchain and Sibling Kernel Checkout

```sh
rustup toolchain install stable --component rustfmt clippy
rustup target add wasm32-unknown-unknown
cargo install trunk --version 0.21.14 --locked

mkdir -p laika-course/laika_viewer/src && cd laika-course
git clone --depth 1 https://github.com/petrasvestartas/laika_rs.git
git clone --depth 1 --filter=blob:none --sparse https://github.com/petrasvestartas/laika.git _r && git -C _r sparse-checkout set laika_viewer/assets laika_viewer/examples && cp -r _r/laika_viewer/assets _r/laika_viewer/examples laika_viewer/ && rm -rf _r && cd laika_viewer
```

## 13-Chapter Engineering Course

1. **[Tutorial 1 · Layered workspace, SI units, IDs and theme tokens](journey/tutorial-one-model.md)** — `L0` `crates/model` (`7` files): `Result`/`Error`, SI `Metres` ↔ `Millimetres` (`+Z` up), `EntityId`, `CommandId`, `ThemeTokens`.
2. **[Tutorial 2 · Reverse-Z SI camera, CPlane, OSnap and 13-handle Gumball](journey/tutorial-two-geometry.md)** — `L1` `crates/geometry` (`9` files): `OrbitCamera`, Infinite Reverse-Z projection, `CPlane`, coordinate parser, 7-tier `OSnap`, skew-ray `Gizmo`.
3. **[Tutorial 3 · Octahedral normals, f64 rebasing and analytic NURBS/BRep extraction](journey/tutorial-three-mesh.md)** — `L1` `crates/mesh` (`17` files): `oct32`/`oct16×2` codecs, `NurbsGpuTable` (`order ≤ 8`, `0` CPU vertices), `AnchorRebase`, `BRep`/`Mesh` creases, `fast_geometry_bounds`, `PointCloud` spacing.
4. **[Tutorial 4 · WebGPU Reverse-Z studio passes, analytical edge anti-aliasing, Potree EDL splats, CPlane grid and Arctic GTAO](journey/tutorial-four-render.md)** — `L1` `crates/render` (`21` files): `304 B` `FrameUniform`, WGSL `nurbs_surf`/`nurbs_curve`, `128 MiB` paged `TriangleStrip` splats, `R16Float` caps, `CPlane` grid, `R8Unorm` GTAO.
5. **[Tutorial 5 · Scissored Rg32Uint GPU picking, async readback, offscreen PNG snapshots and vector technical sheets](journey/tutorial-five-picking.md)** — `L1` `crates/render` (`10` files): `19×19` (`4.3 KB`) `crop_clip` `Rg32Uint` + `nurbs_pick.wgsl`, `AsyncPicker`, headless PNG readback, vector technical sheets.
6. **[Tutorial 6 · CAD Document, Control Cages, Clipping Planes, and Lossless Undo](journey/tutorial-six-document.md)** — `L3` `crates/doc` (`13` files): `64 MiB` `BatchCache`, `O(1)` `id_index`/`guid_index`, `RowSpan`, `Transaction`-backed `undo_stack`, `ClipMode`, `ControlNet`.
7. **[Tutorial 7 · Hostile-Input Gates, Potree 2.0 Octrees, PLY/OBJ/XYZ, and .laika Archives](journey/tutorial-seven-formats.md)** — `L4` `crates/io` (`10` files): `128 MiB` & `500k`-object guards, `potree_meta.rs`, `hierarchy.bin` + `octree.bin`, `.ply`/`.xyz`/`.obj`, `.laika`.
8. **[Tutorial 8 · 114 CAD Engine Commands, NURBS Surfacing, Topological Editing, and Quadrature](journey/tutorial-eight-commands.md)** — `L5` `crates/engine` (`29` files): `114` `<area>.<thing>` commands, `Loft`/`Sweep1`/`Sweep2`/`Network`, Gauss–Legendre quadrature, shorthand aliases.
9. **[Tutorial 9 · Interactive egui workbench, Command Dock, Layers tree and 3D gestures](journey/tutorial-nine-ui.md)** — `L6` `crates/ui-egui` + `apps/laika-viewer` (`32` files): `Command:` dock, `Layers` tree, ray picking, `OSnap` drags, marquee/lasso, desktop & touch Gumball.
10. **[Tutorial 10 · Pure-Rust Model Context Protocol (MCP) JSON-RPC 2.0 server](journey/tutorial-ten-mcp.md)** — `L6` `crates/mcp` (`3` files): synchronous JSON-RPC 2.0 server from `COMMANDS`, `isError` recovery, `laika://` resources.
11. **[Tutorial 11 · Headless CLI, 26-figure gallery and 13-stage compiler verifier](journey/tutorial-eleven-cli.md)** — `apps/laika-viewer-cli` (`8` files): `exec --render`, `render-pb`, `26`-PNG gallery, static audit, `verify-stages`.
12. **[Tutorial 12 · Stage mathematical presentations, OpenType MATH TeX, FD and TNA](journey/tutorial-thirteen-stage.md)** — `L6` `crates/stage` (`61` files): `NewCM` + `swash` OpenType `MATH`, `LCS` morphs, Schek Force Density, Block TNA, `Scene3` decks.
13. **[Tutorial 13 · Zero-JS WebAssembly viewer, Trunk bundle and Chrome WebGPU](journey/tutorial-twelve-web.md)** — Root `laika_viewer` (`13` files): `Trunk.toml`, `src/web_app.rs`, scene routing, `#session=`, `?live=1`, 3D `TeX` overlays, `StageHost`.

## Desktop, CLI and Browser WebGPU Workflows

| Workflow | Desktop (`laika-viewer` / `laika-viewer-cli`) | Browser WebGPU (`trunk serve` / static host) |
| --- | --- | --- |
| **Unlit CAD view** | `cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- assets/scenes/view_floor.yaml` | `trunk serve --port 8770` → `http://127.0.0.1:8770/?data=off` |
| **Lighting & Arctic GTAO** | `--lit` / `--arctic`, key `A`, or `view.lighting` / `view.arctic` | `?lit=1` / `?arctic=1`, key `A`, or `view.lighting` / `view.arctic` |
| **Potree 2.0 octree** | `laika-viewer path/to/potree_dir --edl 0.35 --point-size 5` or folder drop | `?scene=...`, `open <url>/metadata.json`, or drop all 3 files |
| **CAD & scan files** | CLI path, `open <path>` / `import <path>`, or file drop | `?scene=`, `open` / `import` picker, `#session=<base64>`, or file drop |
| **PNG & `.laika` export** | `view.screenshot out.png`, `--capture out.png`, `save scene.laika`, or `exec --render` | `view.screenshot` (`laika-viewport.png`) and `save` (`scene.laika`) |

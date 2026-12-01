# Build and understand Laika Viewer

Reconstruct the complete **Laika Viewer** from an empty Rust folder to the full `L0`–`L6` layered CAD & mathematical presentation application (`laika_rs` `BRep` & rational `NURBS` kernel integration, `wgpu` 29 Reverse-Z renderer, finite McNeel Rhino3D `CPlane` construction grid, Session Viewer `Arctic` GTAO + floor shadows + silhouette outlines, `<= 6` arbitrary `Clipping Plane`s, `4x MSAA` 13-handle 3D Gumball, `113` dotted `<area>.<thing>` engine commands + Session Viewer aliases, minimal `Command:` dock + on-demand `Layers` tab, OpenType `MATH` TeX + `compas_fd` / `compas_tna` 3D-Left / 2D-Right Stage presentations, headless CLI, and pure-Rust MCP server).

Every single one of the **`212` workspace files** is compact (`<= 280` lines), panic-free (`#![deny(clippy::unwrap_used, clippy::expect_used, unsafe_code)]`), included **in full once** via its own `### Step` `--8<--` snippet, and **compiled stage-by-stage (`Stage 01` → `Stage 13`, including a standalone zero-hook `trunk build`)** by `laika-viewer-cli verify-stages`.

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
2. **[Tutorial 2 · Reverse-Z SI camera, CPlane, OSnap and 13-handle Gumball](journey/tutorial-two-geometry.md)** — `L1` `crates/geometry` (`9` files): `OrbitCamera` (`z_near = 0.02 * d`), Reverse-Z `projection`, Gram-Schmidt `CPlane`, CAD coordinate parser, manipulation-only `12 px` `OSnap`, and skew-ray `Gizmo`.
3. **[Tutorial 3 · Octahedral normals, f64 rebasing and analytic NURBS/BRep extraction](journey/tutorial-three-mesh.md)** — `L1` `crates/mesh` (`10` files): Cigolle `oct32` & `oct16×2` codecs, `Pod` GPU layouts (`FLAG_NODE_COLOR`), `f64` camera rebasing, `BRep::face_meshes_q_bounded` + `normal_at`, and knot-span `NurbsSurface`/`NurbsCurve` evaluators.
4. **[Tutorial 4 · WGPU 29 Reverse-Z passes, Rhino3D CPlane grid and GTAO Arctic shadows](journey/tutorial-four-render.md)** — `L1` `crates/render` passes (`17` files): `304 B` `FrameUniform`, finite McNeel Rhino3D `CPlane` grid (`grid.wgsl`), half-res `R8Unorm` Jimenez GTAO + 3D floor contact shadows + bilateral upsample (`ssao.wgsl` + `SsaoPass`), `<= 6` solid section caps, and Session Viewer `12 px` SDF vector arrowheads (`ribbon.wgsl`).
5. **[Tutorial 5 · Cropped Rg32Uint GPU picking, PNG snapshots and Wood diagrams](journey/tutorial-five-picking.md)** — `L1` `crates/render` picking & diagrams (`8` files): `19×19` scissor `Rg32Uint` synchronous + `AsyncPicker` readback, **first headless GPU Arctic PNG** (`target/tutorial-05-pick.png`), and pure-Rust Wood technical sheets with anti-aliased `Canvas::draw_arrow`.
6. **[Tutorial 6 · Session-backed Document, Layer tree and lossless Undo ring](journey/tutorial-six-document.md)** — `L3` `crates/doc` (`11` files): `laika_rs::Session` ownership, `geom_revision` vs `O(records)` `refresh_packet_instances` fast multi-element transforms, clean group `Layer`s (`quarter_0..3`, `oculus`), and `64`-step protobuf `UndoStack` (`target/tutorial-06-section.png`).
7. **[Tutorial 7 · Hostile-input gates, laika_proto .pb/.json, .obj/.xyz and .laika](journey/tutorial-seven-formats.md)** — `L4` `crates/io` (`7` files): `128 MiB` & `500k`-object guards, cross-language `laika_proto` `.pb`/`.pb.gz` codecs (including the connected `654`-object Wood C++ `view_floor.pb`), `.obj`/`.xyz`, and `.laika` project archives.
8. **[Tutorial 8 · Dotted lowercase engine commands and dual shorthand/JSON parser](journey/tutorial-eight-commands.md)** — `L5` `crates/engine` (`29` files): `113` `<area>.<thing>` commands + Session Viewer / Rhino3D aliases (`Arctic`, `Layers On`, `Clipping Plane`, `Sweep2`, `Text`, ...) (`target/tutorial-08-commands.png`).
9. **[Tutorial 9 · Minimal Session Viewer egui interface, Command Dock, and Layers panel](journey/tutorial-nine-ui.md)** — `L6` `crates/ui-egui` + `apps/laika-viewer` (`30` files): minimal `Command:` dock + hidden-until-requested `Layers` panel, dirty-frame `frame_signature` caching (`0` idle GPU passes), manipulation-only `OSnap`, and **live interactive desktop CAD window**!
10. **[Tutorial 10 · Pure-Rust Model Context Protocol (MCP) JSON-RPC 2.0 server](journey/tutorial-ten-mcp.md)** — `L6` `crates/mcp` (`3` files): zero-Python/JS MCP server auto-generated from all `113` `COMMANDS` and `UiState`.
11. **[Tutorial 11 · Headless CLI, diagram generator and 13-stage compiler verifier](journey/tutorial-eleven-cli.md)** — `apps/laika-viewer-cli` (`8` files): batch `exec --render` & `render-pb` CLI, pure-Rust `26`-image tutorial gallery, `<= 280`-line audit, and automated `13`-stage student verifier.
12. **[Tutorial 12 · Interactive Stage presentations, OpenType MATH TeX typesetter and BRG form-finding decks](journey/tutorial-thirteen-stage.md)** — `L6` `crates/stage` (`61` files): `NewCM` + `swash` OpenType `MATH` typesetter, LCS formula morphing, rounded matrices, `compas_fd` & `compas_tna` solvers, unclipped node-rim arrowheads, and 3D-Left / 2D-Right presentations across all `14` decks.
13. **[Tutorial 13 · Zero-JS WebAssembly viewer, standalone Trunk bundle and Chrome WebGPU](journey/tutorial-twelve-web.md)** — Root `laika_viewer` WASM target (`12` files): standalone zero-hook `Trunk.toml`, connected `view_floor` scene, `#session=`, `?live=1`, `?stage=`, 3D `$TeX$` overlays, and Chrome WebGPU verification.

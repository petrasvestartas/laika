# Build and understand Laika Viewer

Reconstruct the complete **Laika Viewer** from an empty Rust folder to the full `L0`–`L6` layered CAD application (`laika_rs` `BRep` & rational `NURBS` kernel integration, `wgpu` 29 Reverse-Z renderer, `38` dotted `<area>.<thing>` engine commands, data-driven `egui`/`eframe` desktop & WebAssembly workbench, headless CLI, and pure-Rust MCP server).

Every single one of the **`94` workspace files** is compact (`<= 280` lines), panic-free (`#![deny(clippy::unwrap_used, clippy::expect_used, unsafe_code)]`), included **in full once** via its own `### Step` `--8<--` snippet, and **compiled stage-by-stage (`Stage 01` → `Stage 12`, including a standalone zero-hook `trunk build`)** by `laika-viewer-cli verify-stages`.

## Toolchain & Sibling Kernel Checkout

```sh
rustup toolchain install 1.97.1 --component rustfmt clippy && rustup default 1.97.1
rustup target add wasm32-unknown-unknown
cargo install trunk --version 0.21.14 --locked

# Place `laika_rs` next to your new `laika_viewer/` workspace:
mkdir -p laika-course && cd laika-course
git clone --depth 1 https://github.com/petrasvestartas/laika_rs.git
mkdir -p laika_viewer/src && cd laika_viewer
```

## 12-Stage Cumulative Course

1. **[Tutorial 1 · Layered workspace, SI units, IDs and theme tokens](journey/tutorial-one-model.md)** — `L0` `crates/model` (`7` files): empty-folder workspace bootstrap, `Result`/`Error`, SI metres ↔ CAD millimetres (`Z` up), `<area>.<thing>` `CommandId`, and `ThemeTokens`.
2. **[Tutorial 2 · Reverse-Z SI camera, CPlane, OSnap and 13-handle Gumball](journey/tutorial-two-geometry.md)** — `L1` `crates/geometry` (`8` files): `OrbitCamera` (`z_near = 0.02 * d`), Reverse-Z `projection`, Gram-Schmidt `CPlane`, CAD coordinate parser, `12 px` `OSnap`, and skew-ray `Gizmo`.
3. **[Tutorial 3 · Octahedral normals, f64 rebasing and analytic NURBS/BRep extraction](journey/tutorial-three-mesh.md)** — `L1` `crates/mesh` (`10` files): Cigolle `oct32` & `oct16×2` codecs, `Pod` GPU layouts, `f64` camera rebasing, `BRep::face_meshes_q_bounded` + `normal_at`, and knot-span `NurbsSurface`/`NurbsCurve` evaluators.
4. **[Tutorial 4 · WGPU 29 Reverse-Z studio passes, Arctic mode and hidden-line ribbons](journey/tutorial-four-render.md)** — `L1` `crates/render` passes (`11` files): `144 B` `FrameUniform`, `ScenePacket`, cofactor normals, Studio/Arctic/X-Ray shading, and backface-culled screen-space ribbons.
5. **[Tutorial 5 · Cropped Rg32Uint GPU picking, PNG snapshots and Wood diagrams](journey/tutorial-five-picking.md)** — `L1` `crates/render` picking & diagrams (`7` files): `19×19` scissor `Rg32Uint` ID readback, **first headless GPU PNG** (`target/tutorial-05-pick.png`), and pure-Rust Wood technical sheets.
6. **[Tutorial 6 · Session-backed Document, Layer tree and lossless Undo ring](journey/tutorial-six-document.md)** — `L3` `crates/doc` (`8` files): `laika_rs::Session` ownership, hierarchical `Layer`s, `SelectionState`, `64`-step protobuf `UndoStack`, and section-clipped `ScenePacket` sync (`target/tutorial-06-section.png`).
7. **[Tutorial 7 · Hostile-input gates, laika_proto .pb/.json, .obj/.xyz and .laika](journey/tutorial-seven-formats.md)** — `L4` `crates/io` (`6` files): `128 MiB` & `500k`-object guards, cross-language `laika_proto` codecs, `.obj`/`.xyz`, and `.laika` project archives.
8. **[Tutorial 8 · Dotted lowercase engine commands and dual shorthand/JSON parser](journey/tutorial-eight-commands.md)** — `L5` `crates/engine` (`10` files): `38` `<area>.<thing>` BRep/NURBS/Element/view/measure commands with JSON Schema generation and `CPlane`-aware shorthand parsing (`target/tutorial-08-commands.png`).
9. **[Tutorial 9 · Data-driven egui workbench and live desktop 3D window](journey/tutorial-nine-ui.md)** — `L6` `crates/ui-egui` + `apps/laika-viewer` (`10` files): `serde` `UiState`, `ThemeTokens` styling, offscreen Reverse-Z viewport, and **live interactive desktop CAD window**!
10. **[Tutorial 10 · Pure-Rust Model Context Protocol (MCP) JSON-RPC 2.0 server](journey/tutorial-ten-mcp.md)** — `L6` `crates/mcp` (`3` files): zero-Python/JS MCP server auto-generated from all `38` `COMMANDS` and `UiState`.
11. **[Tutorial 11 · Headless CLI, diagram generator and 12-stage compiler verifier](journey/tutorial-eleven-cli.md)** — `apps/laika-viewer-cli` (`8` files): batch `exec --render` & `render-pb` CLI, pure-Rust tutorial gallery, `<= 280`-line audit, and automated `12`-stage student verifier.
12. **[Tutorial 12 · Zero-JS WebAssembly viewer, standalone Trunk bundle and Chrome WebGPU](journey/tutorial-twelve-web.md)** — Root `laika_viewer` WASM target (`6` files): standalone zero-hook `Trunk.toml`, zero-JS `index.html`, URL parameters, and Chrome WebGPU verification.

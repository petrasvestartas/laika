# What this is built on

Two kinds of references belong here: the pinned crates the layered `laika_viewer` Craft workspace links against (verifiable in `laika_viewer/Cargo.toml` and `laika_viewer/Cargo.lock`), and the primary specifications and rendering/CAD algorithms implemented across [Tutorials 1–12](README.md).

## Workspace crates and pinned versions

Every dependency is declared once in `[workspace.dependencies]` in `laika_viewer/Cargo.toml` and locked in `laika_viewer/Cargo.lock` (Rust `2024` edition, `resolver = "2"`):

| Crate / package | Version | Layer & owning tutorial |
|---|---|---|
| `laika-viewer-model` | workspace (`L0`) | Pure `Error`/`Result`, SI `Metres` & `Millimetres` finiteness guards, `EntityId`/`LayerId`/`CommandId`, and `ThemeTokens` ([Tutorial 1](journey/tutorial-one-model.md)). |
| `laika-viewer-geometry` | workspace (`L1`) | SI-metre `OrbitCamera`, Infinite Reverse-Z projection, `CPlane`, 6-tier `OSnap`, and 13-handle `Gizmo` skew-ray solver ([Tutorial 2](journey/tutorial-two-geometry.md)). |
| `laika-viewer-mesh` | workspace (`L1`) | Cigolle `oct32` normals, `24 B` `GpuVertex`, `112 B` `InstanceRow`, `AnchorRebase`, and bounded tessellation of all 11 `laika_rs::Geometry` variants ([Tutorial 3](journey/tutorial-three-mesh.md)). |
| `wgpu` & `naga` | `29.0` / `=29.0.4` | WebGPU in the browser and Vulkan / Metal / DX12 natively, plus offline `naga` WGSL validation in `cargo xtest` ([Tutorial 4](journey/tutorial-four-render.md), [Tutorial 5](journey/tutorial-five-picking.md)). |
| `ab_glyph` & `png` | `0.2`, `0.17` | Pure-Rust glyph layout and RGBA8 PNG encoding for Wood-style 3-panel technical diagrams and offscreen viewport snapshots ([Tutorial 5](journey/tutorial-five-picking.md)). |
| `laika_rs` | path (`../../laika_rs`) | Shared Laika CAD/structural geometry kernel (`Point`, `Line`, `Polyline`, `Mesh`, `BRep`, `NurbsCurve`, `NurbsSurface`, `PointCloud`, `Element`, `Session`) ([Tutorial 3](journey/tutorial-three-mesh.md), [Tutorial 6](journey/tutorial-six-document.md)). |
| `serde`, `serde_json`, `serde_yaml_ng` | `1.0`, `1.0`, `0.10` | `.laika` project envelopes, YAML scene manifests, `UiState` serialization, and JSON-RPC 2.0 MCP messages ([Tutorial 7](journey/tutorial-seven-formats.md), [Tutorial 9](journey/tutorial-nine-ui.md), [Tutorial 10](journey/tutorial-ten-mcp.md)). |
| `egui`, `egui-wgpu`, `eframe` | `=0.34.3` | Confined strictly to `L6` `laika-viewer-ui-egui` + apps: offscreen Reverse-Z viewport texture bridge, Layer/Object/Property docks, and command bar ([Tutorial 9](journey/tutorial-nine-ui.md), [Tutorial 11](journey/tutorial-eleven-cli.md), [Tutorial 12](journey/tutorial-twelve-web.md)). |
| `wasm-bindgen`, `wasm-bindgen-futures`, `web-sys` | `0.2`, `0.4`, `0.3` | Browser `#canvas` boot (`run_web`), `?cmd=` URL automation, and `execute_command_json` / `ui_state_json` exports ([Tutorial 12](journey/tutorial-twelve-web.md)). |

## Authoritative external specifications and papers

- **WebGPU Specification** (`https://www.w3.org/TR/webgpu/`) — adapter/device limits, `256 B` `bytes_per_row` copy pitch, and `Rg32Uint` / `Depth32Float` render attachments ([Tutorial 4](journey/tutorial-four-render.md), [Tutorial 5](journey/tutorial-five-picking.md)).
- **WGSL Specification** (`https://www.w3.org/TR/WGSL/`) — `16 B` uniform alignment, storage buffers, and uniform-control-flow derivative rules (`fwidth`) ([Tutorial 4](journey/tutorial-four-render.md)).
- **Nathan Reed (2015), *Depth Precision Visualized*** — Infinite Reverse-Z projection (`z_ndc = z_near / -z_cam`, `Clear(0.0)`, `CompareFunction::GreaterEqual`) cancelling `1/z` perspective nonlinearity against IEEE-754 `f32` mantissa spacing ([Tutorial 2](journey/tutorial-two-geometry.md)).
- **Cigolle et al. (2014), *A Survey of Efficient Representations for Independent Unit Vectors*, JCGT 3(2)** — folded octahedral `snorm16×2` (`oct32`) normal encoding with `< 0.014°` angular error ([Tutorial 3](journey/tutorial-three-mesh.md)).
- **Model Context Protocol (MCP) JSON-RPC 2.0 Specification** — `initialize`, `tools/list`, `tools/call`, `resources/list`, and `resources/read` over newline-delimited stdio ([Tutorial 10](journey/tutorial-ten-mcp.md)).

## Rendering and CAD techniques in this codebase

| Technique | Problem solved | Tutorial | Module(s) |
|---|---|---|---|
| **Infinite Reverse-Z (`[1, 0]`)** | Eliminates coplanar Z-fighting across architectural millimetre scenes. | [Tutorial 2](journey/tutorial-two-geometry.md), [Tutorial 4](journey/tutorial-four-render.md) | `crates/geometry/src/camera.rs`, `crates/render/src/scene_gpu.rs` |
| **Camera-anchored `f64 → f32` rebasing** | Preserves sub-millimetre precision at `10 km` world coordinates without re-uploading vertex buffers on orbit. | [Tutorial 3](journey/tutorial-three-mesh.md) | `crates/mesh/src/rebase.rs` |
| **Cigolle `oct32` unit normals + cofactor shading** | Packs normals into `4 B` (`24 B` `GpuVertex`) and shades non-uniformly scaled instances via `adj(M)`. | [Tutorial 3](journey/tutorial-three-mesh.md), [Tutorial 4](journey/tutorial-four-render.md) | `crates/mesh/src/octahedral.rs`, `crates/render/src/shaders/mesh.wgsl` |
| **`25°` sharp creases & coplanar suppression** | Suppresses internal triangulation diagonals on planar timber faces while keeping crisp architectural edges. | [Tutorial 3](journey/tutorial-three-mesh.md) | `crates/mesh/src/extract.rs` |
| **Screen-space instanced ribbons & arrowheads** | Extrudes antialiased pixel-width curves, creases, and `11 px` vector arrows with `+2e-5 * w` Reverse-Z bias. | [Tutorial 4](journey/tutorial-four-render.md) | `crates/render/src/shaders/ribbon.wgsl` |
| **Cropped `19×19` `Rg32Uint` GPU ID picking** | Reads back `(entity_slot, sub_id)` in `< 5 KiB` around the cursor and agrees pixel-for-pixel with section clipping. | [Tutorial 5](journey/tutorial-five-picking.md) | `crates/render/src/pick.rs`, `crates/render/src/shaders/pick.wgsl` |
| **64-step protobuf `UndoStack`** | Restores exact `laika_rs::Session` geometry + `EntityRecord` metadata across `doc.undo` / `doc.redo`. | [Tutorial 6](journey/tutorial-six-document.md) | `crates/doc/src/document.rs` |
| **Dotted `<area>.<thing>` command registry** | Drives UI dock, CLI `exec`, `.laika` tests, browser `execute_command_json`, and MCP tools from one `33`-command table. | [Tutorial 8](journey/tutorial-eight-commands.md), [Tutorial 10](journey/tutorial-ten-mcp.md) | `crates/engine/src/registry.rs`, `crates/mcp/src/server.rs` |

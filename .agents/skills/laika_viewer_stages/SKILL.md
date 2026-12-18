---
name: laika_viewer_stages
description: Architecture & verification guide for the 13 cumulative Laika Viewer stages (Stage 01 .. Stage 13), L0..L6 modular crate DAG, Cargo [features] (headless, ui, stage, mcp, potree, arctic, nurbs-gpu), <= 280-line retypeability & 1 Step = 1 File --8<-- rules, and course_* FastMCP / CLI verification tools. Use when touching viewer crates, Cargo manifests, or tutorial markdown under laika_viewer/.
argument-hint: [stage number or slug]
---

# Laika Viewer 13-Stage Cumulative Architecture (`laika_viewer/`)

Laika Viewer is structured as **one production workspace taught across 13 strictly cumulative stages** (`01-model` → `13-web-stage-complete`). Later stages append crates and registrations without rewriting earlier stages.

## 1. Strict `L0` → `L6` Layered Crate DAG

Lower layers NEVER depend on higher layers, nothing below `L6` depends on `egui`, `eframe`, `winit`, or `rfd`, and every library crate compiles cleanly for `wasm32-unknown-unknown`:

| Layer | Crate | Path | Core Responsibility |
| --- | --- | --- | --- |
| `L0` | `laika-viewer-model` | `crates/model` | `Result<T>`/`Error` (8 recoverable kinds), SI `Metres` ↔ `Millimetres` (`Z` up), `EntityId`/`LayerId`/`CommandId`, `ThemeTokens` |
| `L1` | `laika-viewer-geometry` | `crates/geometry` | SI-metre Infinite Reverse-Z `OrbitCamera`, `CPlane`, CAD coords, `12 px` `OSnap`, 13-handle `Gizmo` |
| `L1` | `laika-viewer-mesh` | `crates/mesh` | `Pod` GPU layouts (`24 B` vertex, `112 B` instance), `oct32` normals, `f64` `AnchorRebase`, `25°` creases, NURBS/BRep tessellation |
| `L1` | `laika-viewer-render` | `crates/render` | `wgpu` 29 Reverse-Z passes, analytical AA WGSL, `19×19` `Rg32Uint` pick, PNG/PPM readback, Arctic GTAO, `Realistic` PBR + studio IBL + cached key-light shadow map, `SectionPass`, vector sheets |
| `L3` | `laika-viewer-doc` | `crates/doc` | `Document` over `laika_rs::Session`, `Layer` tree, `SelectionState`, control cages, `64`-step protobuf `undo_stack` |
| `L4` | `laika-viewer-io` | `crates/io` | `128 MiB` & `500k`-object guards, Potree 2.0 octrees, `laika_proto` `.pb`/`.pb.gz`/`.json`, `.ply`/`.obj`/`.xyz`, `.laika` archives |
| `L5` | `laika-viewer-engine` | `crates/engine` | `114` dotted `<area>.<thing>` commands + `command.run`, Rhino/Session phrase aliases, shorthand + JSON parser, JSON Schema |
| `L6` | `laika-viewer-ui-egui` | `crates/ui-egui` | `serde` `UiState`, `ThemeTokens` styling, offscreen Reverse-Z viewport, Command Dock, Layers tree, desktop & touch 3D Gumball |
| `L6` | `laika-viewer-stage` | `crates/stage` | OpenType `MATH` TeX typesetter (`NewCM` + `swash`), Force Density & Thrust Network Analysis, `Presentation` 3D/2D decks |
| `L6` | `laika-viewer-mcp` | `crates/mcp` | Pure-Rust JSON-RPC 2.0 MCP server (`initialize`, `tools/list`, `tools/call`, `resources/list`, `resources/read`) |
| `apps` | `laika-viewer` | `apps/laika-viewer` | Native desktop `eframe` + `wgpu` CAD workbench |
| `apps` | `laika-viewer-cli` | `apps/laika-viewer-cli` | Headless batch `exec`, `render-pb`, `mcp`, `schema`, `render-tutorials`, `verify-stages` |
| `web` | `laika_viewer` | `.` | Root `rlib` (`Viewer` end-user API) + zero-JS `#[wasm_bindgen(start)]` WebAssembly bundle served by Trunk |

## 2. All 13 Cumulative Stages (`01-model` → `13-web-stage-complete`)

| Stage | Slug | Layer | Added Workspace Path(s) | Tutorial Markdown (`laika_viewer/docs/journey/`) |
| ---: | --- | --- | --- | --- |
| `01` | `01-model` | `L0` | `.cargo/config.toml`, `crates/model` | `tutorial-one-model.md` |
| `02` | `02-geometry` | `L1` | `crates/geometry` | `tutorial-two-geometry.md` |
| `03` | `03-mesh` | `L1` | `crates/mesh` | `tutorial-three-mesh.md` |
| `04` | `04-render-passes` | `L1` | `crates/render` (Reverse-Z passes & shaders) | `tutorial-four-render.md` |
| `05` | `05-render-picking` | `L1` | `crates/render` (GPU picking, snapshots, sheets) | `tutorial-five-picking.md` |
| `06` | `06-document` | `L3` | `crates/doc` | `tutorial-six-document.md` |
| `07` | `07-formats` | `L4` | `crates/io` | `tutorial-seven-formats.md` |
| `08` | `08-commands` | `L5` | `crates/engine` | `tutorial-eight-commands.md` |
| `09` | `09-ui-egui` | `L6` | `crates/ui-egui`, `apps/laika-viewer` | `tutorial-nine-ui.md` |
| `10` | `10-mcp` | `L6` | `crates/mcp` | `tutorial-ten-mcp.md` |
| `11` | `11-cli` | `apps` | `apps/laika-viewer-cli` | `tutorial-eleven-cli.md` |
| `12` | `12-stage` | `L6` | `crates/stage` | `tutorial-thirteen-stage.md` |
| `13` | `13-web-stage-complete` | `web` | `.` (`Cargo.toml`, `Trunk.toml`, `index.html`, `src/*`) | `tutorial-twelve-web.md` |

## 3. Cargo `[features]` & Modular Profiles

Root `laika_viewer` Cargo features allow embedding only the subsystems an application needs:
- `headless` — `L0..L5` (`model`, `geometry`, `mesh`, `render`, `doc`, `io`, `engine`) + `Viewer` offscreen PNG/PPM rendering without `egui` or windowing.
- `ui` — enables `laika-viewer-ui-egui` (`LaikaWorkbench`, Command Dock, Layers panel, 3D Gumball).
- `stage` — enables `laika-viewer-stage` (OpenType `MATH` TeX, Force Density / TNA presentation decks).
- `mcp` — enables `laika-viewer-mcp` (`McpServer` JSON-RPC 2.0 dispatcher).
- `potree` — Potree 2.0 octree hierarchy/point-cloud loader and Eye-Dome Lighting splats.
- `arctic` — Ground-Truth Ambient Occlusion (`SsaoPass`), ground contact shadows, and silhouette outlines.
- `nurbs-gpu` — direct GPU rational NURBS curve and surface evaluation passes (`nurbs_pass.rs`, `nurbs_surf.wgsl`, `nurbs_curve.wgsl`).

## 4. Non-Negotiable Retypeability & Snippet Invariants (`audit.rs`)

Every edit inside `laika_viewer/` is statically gated by `apps/laika-viewer-cli/src/audit.rs`:

1. **`<= 280` Lines Per File (`MAX_FILE_LINES = 280`):** Every `.rs`, `.wgsl`, `.toml`, and `.html` file in `laika_viewer/{src,crates,apps}` plus root manifests (`Cargo.toml`, `Trunk.toml`, `index.html`, `.cargo/config.toml`, `AGENTS.md`, `ATTRIBUTION.md`) MUST be at most `280` lines. Split growing modules cleanly by responsibility before approaching `280` lines.
2. **100% Single-Owner `--8<--` Parity:** Every production file MUST appear as a full-file `--8<-- "laika_viewer/<rel_path>"` include (no `:start:end` range) in **exactly one** tutorial across Tutorials 1..13 — zero unowned files, zero duplicate owners.
3. **`1 Step = 1 File` in `## Build`:** Inside each tutorial's `## Build` section, the count of `### Step N · ...` headings MUST equal the count of full-file `--8<-- "laika_viewer/..."` includes in `## Build`. (Line-range excerpts `--8<-- "laika_viewer/foo.rs:10:25"` are permitted outside full-file ownership.)
4. **Zero Crash Lints:** `[workspace.lints]` denies `unsafe_code`, `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, and `unreachable` across all non-test targets.

## 5. Verification Commands (CLI & `laika_mcp` `FastMCP`)

From the CLI (remember `.cargo/config.toml` defaults to `wasm32-unknown-unknown`, so pass `--target <host>` for native runs):

```bash
cd laika_viewer
# Fast static audit + unit tests across all crates (~10s)
cargo xtest

# Full isolated materialization of all 13 stages (clippy -D warnings + test + wasm32 + Stage 13 trunk build)
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- verify-stages

# Regenerate all 26 tutorial figures headlessly
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- render-tutorials target/tutorials
```

From MCP (`laika_mcp`):
- `course_list_stages()` — list all 13 stages, layers, crates, step counts, and owned files.
- `course_get_stage(stage="08-commands")` — inspect exact `### Step` headings and line counts for one stage.
- `course_audit_architecture(max_file_lines=280)` — instant pure-Python check of `<= 280` lines, `--8<--` single ownership, `1 Step = 1 File`, and `L0..L6` dependency boundaries.
- `course_verify_stages()` / `course_render_tutorials()` — run full compiler & figure verification.

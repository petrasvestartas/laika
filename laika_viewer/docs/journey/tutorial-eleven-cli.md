# Tutorial 11 · Headless CLI, diagram generator and 12-stage compiler verifier

## Goal

Build `apps/laika-viewer-cli` (`main`, `sheets`, `scenes`, `gallery`, `audit`, `verify`, and `render_pb`) providing headless CAD automation (`exec`, `render-pb`), stdio MCP serving (`mcp`), JSON Schema export (`schema`), graceful-font tutorial figure generation (`render-tutorials`), `<= 280`-line & `L0..L6` architecture audits, and the isolated 12-stage Student-Simulator (`verify-stages`).

![Analytical BRep::cut_by_plane bevelled column and truncated pyramid alongside an extruded rational NURBS arc wall rendered headlessly at 1280x720](../screenshots/tutorials/t11.png)

## How it works

`apps/laika-viewer-cli` drives the exact same `L0..L6` crates as `apps/laika-viewer` without linking `egui`, `eframe`, or `winit`:

- **`exec` (`main.rs`):** Runs batch `--cmd` pipelines and writes `.laika`, `.obj`, and headless `1280×720` `.png` snapshots on any SSH server or CI runner.
- **`mcp` & `schema` (`main.rs`):** Serves pure-Rust MCP JSON-RPC 2.0 over stdio and dumps all `46` command JSON Schemas.
- **`render-tutorials` (`sheets.rs`, `scenes.rs`, `gallery.rs`):** Discovers `NotoSans`/`DejaVuSans` from `assets/text/` or system font paths (`load_diagram_font`), rasterizes all `12` Wood-style technical diagrams (`explain-01..12.png`), and renders all `12` real `wgpu` viewport scenes (`t01..t12.png`).
- **`verify-stages` (`audit.rs`, `verify.rs`):** Enforces `MAX_FILE_LINES = 280` across all `96` files, `100%` single-owner `--8<--` tutorial parity, strict `L0..L6` dependency boundaries, and isolated empty-folder builds across Stages `01..=12` (including a standalone zero-hook `trunk build` in `Stage 12`!).

![Native wgpu desktop binary, headless CLI subcommands, and automated 12-stage compiler verifier](../screenshots/tutorials/explain-11-cli.png)

## Prerequisites and owned files

Requires [Tutorial 9](tutorial-nine-ui.md) and [Tutorial 10](tutorial-ten-mcp.md). Owns **8 files** in `apps/laika-viewer-cli/` (every file `<= 270` lines):

1. `apps/laika-viewer-cli/Cargo.toml`
2. `apps/laika-viewer-cli/src/main.rs`
3. `apps/laika-viewer-cli/src/sheets.rs`
4. `apps/laika-viewer-cli/src/scenes.rs`
5. `apps/laika-viewer-cli/src/gallery.rs`
6. `apps/laika-viewer-cli/src/audit.rs`
7. `apps/laika-viewer-cli/src/verify.rs`
8. `apps/laika-viewer-cli/src/render_pb.rs`

### Append-only checkpoint slice (`Stage 11`)

Append `"apps/laika-viewer-cli"` to `[workspace].members` in root `Cargo.toml` (all `11` crate/app subdirectories are now registered!):

```toml
# Append to [workspace].members in Cargo.toml:
    "apps/laika-viewer-cli",
```

## Core code walkthrough

### `< 15 ms` retypeability and `--8<--` single-owner gate (`apps/laika-viewer-cli/src/audit.rs:27:108`)

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/audit.rs:27:108"
```

`audit_retypeability_and_snippets` walks every `.rs`, `.wgsl`, `.toml`, and `.html` file in the workspace, rejects any file over `280` lines, verifies every `--8<-- "laika_viewer/...:start:end"` range against the live file's line count, enforces `1 ### Step = 1 full-file snippet`, and confirms `100%` single-owner closure across Tutorials `1..=12`.

## Build

### Step 1 · `apps/laika-viewer-cli/Cargo.toml`

- **What you're building:** Headless CLI & verifier binary manifest linking `model`, `geometry`, `render`, `doc`, `io`, `engine`, `mcp`, and `laika_rs`.
- **Key invariant:** Zero `eframe`, `egui`, or `winit` dependencies—`laika-viewer-cli` runs cleanly on SSH servers, Docker containers, and CI runners without X11/Wayland!
- **Watch out for:** Include `serde_json.workspace = true` for structured command output and MCP framing.

```toml
--8<-- "laika_viewer/apps/laika-viewer-cli/Cargo.toml"
```

### Step 2 · `apps/laika-viewer-cli/src/main.rs`

- **What you're building:** Subcommand router (`exec`, `render-pb`, `mcp`, `schema`, `render-tutorials`, `verify-stages`) with multi-format `--open` (`.laika`, `.pb`, `.json`, `.obj`, `.xyz`) and automatic output parent-directory creation.
- **Key invariant:** `render-tutorials` defaults `out_dir` to `"docs/screenshots/tutorials"` when omitted so `laika-viewer-cli render-tutorials` works zero-config from `laika_viewer/`.
- **Watch out for:** Flush `stdout` after every MCP JSON-RPC response line so stdio agent clients never deadlock on buffered pipes!

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/main.rs"
```

### Step 3 · `apps/laika-viewer-cli/src/sheets.rs`

- **What you're building:** Declarative `TechnicalSheet` catalog (`explain-01-model.png` .. `explain-12-web.png`) pairing each tutorial with 3 Wood-style vector cards.
- **Key invariant:** Uses `DiagramVisual::NurbsAndBrepPatch` for Tutorials 3, 8, and 10 and `DiagramVisual::McpJsonRpcSchema` for Tutorial 10.
- **Watch out for:** Keep formulas and bullets concise (`<= 34` chars) so every card fits its `438 × 404 px` drafting frame cleanly.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/sheets.rs"
```

### Step 4 · `apps/laika-viewer-cli/src/scenes.rs`

- **What you're building:** `load_diagram_font` (graceful TrueType fallback to system `NotoSans`/`DejaVuSans`), `build_mcp_timber_portal_scene` (Tutorial 10), and `build_two_bay_colonnade_scene` (Tutorial 12).
- **Key invariant:** `load_diagram_font` checks `assets/text/NotoSans-Regular.ttf` first and falls back automatically to `/usr/share/fonts/...` or macOS system fonts so standalone learners don't need extra asset folders to run `render-tutorials`.
- **Watch out for:** Loft vertical `YZ` NURBS arches in both portal and colonnade canopies so roofs curve cleanly above the timber beams.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/scenes.rs"
```

### Step 5 · `apps/laika-viewer-cli/src/gallery.rs`

- **What you're building:** Generator for all `12` distinct `laika_rs` viewport scenes (`t01.png` .. `t12.png`), exercising `BRep::create_block_with_hole`, `BRep::cut_by_plane`, `Primitives::{arc, spiral, ellipse, wave_surface, create_revolve, create_loft, create_extrusion}`, `PointCloud`, and `ElementFeature` joinery.
- **Key invariant:** Every stage `1..=12` builds a distinct, non-overlapping engineering scene verifying a specific crate capability (`Orthographic` Gumball, `Arctic`, `XRay`, section cut, `PointCloud`, plane-cut BReps).
- **Watch out for:** Remember `BRep::cut_by_plane` retains the half-space the plane normal points *toward* (`nz < 0` keeps the lower frustum).

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/gallery.rs"
```

### Step 6 · `apps/laika-viewer-cli/src/audit.rs`

- **What you're building:** `MAX_FILE_LINES = 280`, `audit_retypeability_and_snippets`, `lower_crates_never_depend_on_higher_layers_or_ui_toolkits`, and `retypeability_and_snippet_coverage_gates_pass`.
- **Key invariant:** Both audit gates run automatically inside `cargo xtest` in `< 15 ms`, catching oversized files, broken `--8<--` line slices, or forbidden UI dependencies immediately.
- **Watch out for:** Guard `retypeability_and_snippet_coverage_gates_pass` with `.exists()` on `docs/journey/tutorial-one-model.md` so Stage `11`'s isolated temp directory skips `docs/` cleanly.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/audit.rs"
```

### Step 7 · `apps/laika-viewer-cli/src/verify.rs`

- **What you're building:** Isolated empty-folder compiler verifier (`verify_all_twelve_stages`) materializing monotonic `Stage 01..=12` workspaces (`clippy -D warnings`, `cargo test`, `wasm32`, and standalone `trunk build`).
- **Key invariant:** Stage `12` copies only `Cargo.toml`, `Cargo.lock`, `src/lib.rs`, `crates/`, `apps/`, `Trunk.toml`, and `index.html` into `target/stage-verify/12-web-complete` and runs `trunk build`—proving the web app bundles cleanly outside the monorepo!
- **Watch out for:** Pass `CARGO_TARGET_DIR` to both `cargo` and `trunk` so all 12 stages reuse compiled third-party crates in seconds.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/verify.rs"
```

### Step 8 · `apps/laika-viewer-cli/src/render_pb.rs`

- **What you're building:** Headless `.pb` session renderer (`render-pb <out.png|out.ppm> <in.pb>`) reading Wood's settings: `VIEWER_W`/`VIEWER_H`, `VIEWER_DPR` and `VIEWER_THICKNESS` (pen and outline width), `VIEWER_OPACITY`, `VIEWER_AO`, `VIEWER_OUTLINES`, `VIEWER_VIEW` presets (`iso`, `top`, `bottom`, `front`, `back`, `left`, `right`, and perspective `eye`), `VIEWER_TARGET`, `VIEWER_NO_GRID` and `VIEWER_PLANE_SIZE`, with PNG/PPM output for Wood documentation stills and assembly GIFs.
- **Key invariant:** `VIEWER_AO=1` selects Arctic, which stays Arctic at any opacity: translucent faces keep their shading and the hidden edges show through, so Wood can lay a `0.45` pass under the solid one.
- **Wood's isometric:** `fit_wood_iso` looks along `(0.433, 0.75, -0.5)` with screen right `(0.866, -0.5, 0)` and frames every box corner like a `60°` lens with a `5%` margin, before applying any optional `VIEWER_TARGET` override in millimetres.
- **Watch out for:** Convert `VIEWER_TARGET` millimetres to SI metres (`/ 1_000.0`) when assigning `doc.camera.target_m`.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/render_pb.rs"
```

## Run and observe

Run a headless batch CAD pipeline that creates a perforated BRep block and a revolved NURBS shell, measures exact SI volume, saves a `.laika` archive, and renders a `1280×720` PNG:

```sh
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- exec \
  --cmd "solid.block_with_hole -220,0,0 260 260 110 72" \
  --cmd "surface.revolve 220,0,0 120 260" \
  --cmd "select.clear" \
  --cmd "view.fit" \
  --cmd "measure.volume" \
  --save target/assembly.laika \
  --render target/assembly.png
```

Inspect `target/assembly.png` or open `target/assembly.laika` interactively in `laika-viewer` (`cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- target/assembly.laika`)!

## Predict and try

Predict what `cargo xtest -p laika-viewer-cli` reports if any `.rs` file grows past `280` lines or if someone accidentally adds `egui.workspace = true` to `crates/engine/Cargo.toml`:

```sh
cargo xtest -p laika-viewer-cli -- --nocapture
```

Both `lower_crates_never_depend_on_higher_layers_or_ui_toolkits` and `retypeability_and_snippet_coverage_gates_pass` run in `< 15 ms`—failing immediately with the exact offending file path and rule!

## Question and answer

**Why does `verify-stages` share `CARGO_TARGET_DIR` across all 12 materialized stage directories while deleting each temporary `stage_dir` after checking?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Multiply a `2.5 GiB` `wgpu` + `egui` + `laika_rs` dependency build directory by `12` independent tutorial stages (`30 GiB` of duplicated `.rlib` artifacts).

    **The answer:** Sharing `CARGO_TARGET_DIR` compiles third-party crates (`wgpu`, `naga`, `egui`, `laika_rs`) once while still recompiling each materialized stage's own workspace crates from scratch in total isolation—keeping disk usage under a few gigabytes and verifying all `12` stages rapidly.

## Validation

Verified via `cargo clippy -p laika-viewer-cli -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-cli` (`2/2` architecture & `<= 280`-line retypeability gates passed), and headless CLI `exec --render` PNG output.

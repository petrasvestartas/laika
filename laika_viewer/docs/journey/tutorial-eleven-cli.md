# Tutorial 11 · Native desktop app, headless CLI and stage compiler verifier

## Goal

Build the two native application binaries—`apps/laika-viewer` (local desktop `eframe` window on `wgpu`) and `apps/laika-viewer-cli` (`exec`, `mcp`, `schema`, `render-tutorials`, `verify-stages`, and automated `AGENTS.md` layer-boundary & retypeability gates).

![Analytical BRep::cut_by_plane bevelled column and truncated pyramid alongside an extruded rational NURBS arc wall rendered headlessly at 1280x720](../screenshots/tutorials/t11.png)

## How it works

`apps/laika-viewer` is an `80`-line thin shell that loads an optional CLI file (`.laika`, `.pb`, `.json`, `.obj`, or `.xyz`) or runs `doc.demo_scene`, then launches `LaikaWorkbench` via `eframe::run_native` on `Renderer::Wgpu`. `apps/laika-viewer-cli` drives the exact same lower crates without opening a window:

- `exec`: Runs batch `--cmd` pipelines and writes `.laika`, `.obj`, and headless `1280×720` `.png` snapshots.
- `mcp` & `schema`: Serves pure-Rust MCP JSON-RPC 2.0 over stdio and dumps all `38` command JSON Schemas.
- `render-tutorials`: Generates all `12` Wood-style technical diagrams (`explain-01..12.png`) and all `12` real `wgpu` viewport scenes (`t01..t12.png`).
- `verify-stages`: Enforces `<= 420` lines per file, `100%` single-owner `--8<--` tutorial coverage, and compiles Stages `01..=12` one-by-one from clean folders (`clippy -D warnings` + `cargo test` + `wasm32-unknown-unknown`).

![Native wgpu desktop binary, headless CLI subcommands, and automated 12-stage compiler verifier](../screenshots/tutorials/explain-11-cli.png)

## Prerequisites and owned files

Requires [Tutorial 9](tutorial-nine-ui.md) and [Tutorial 10](tutorial-ten-mcp.md). Owns **7 files** in `apps/`:

1. `apps/laika-viewer/Cargo.toml`
2. `apps/laika-viewer/src/main.rs`
3. `apps/laika-viewer-cli/Cargo.toml`
4. `apps/laika-viewer-cli/src/main.rs`
5. `apps/laika-viewer-cli/src/sheets.rs`
6. `apps/laika-viewer-cli/src/gallery.rs`
7. `apps/laika-viewer-cli/src/verify.rs`

### Compilable checkpoint slice (`Stage 11`)

Add `log`, `"apps/laika-viewer"`, and `"apps/laika-viewer-cli"` to root `Cargo.toml`:

```toml
# In root Cargo.toml:
# 1) Append "apps/laika-viewer" and "apps/laika-viewer-cli" to [workspace].members
# 2) Append to [workspace.dependencies]:
log = "0.4"
```

Both `main.rs` files gate native OS/filesystem entry points behind `#[cfg(not(target_arch = "wasm32"))]` with an empty `wasm32` `fn main() {}` stub so `cargo check --workspace --target wasm32-unknown-unknown` succeeds across the whole workspace without extra flags.

## Core code walkthrough

### Native desktop `eframe::run_native` launcher (`apps/laika-viewer/src/main.rs:20:52`)

```rust
--8<-- "laika_viewer/apps/laika-viewer/src/main.rs:20:52"
```

Notice how `desktop::run()` contains zero custom UI or shader code—it constructs a `Document`, invokes `run_by_id(&mut doc, "doc.demo_scene", &json!({}))` (or loads `argv[1]`), and hands `doc` to the exact `LaikaWorkbench` built in Tutorial 9.

## Build

### Step 1 · `apps/laika-viewer/Cargo.toml`

- **What you're building:** Native desktop binary manifest enabling `eframe`'s `wayland` and `x11` display backends on non-`wasm32` targets.
- **Key invariant:** Keeping `wayland`/`x11` confined to `apps/laika-viewer` prevents Linux windowing crates from breaking `wasm32` builds of `crates/ui-egui`.
- **Watch out for:** Inherit `[lints] workspace = true`.

```toml
--8<-- "laika_viewer/apps/laika-viewer/Cargo.toml"
```

### Step 2 · `apps/laika-viewer/src/main.rs`

- **What you're building:** `80`-line native desktop entry point opening `.laika`, `.pb`, `.json`, `.obj`, or `.xyz` files into `LaikaWorkbench`.
- **Key invariant:** Returns `std::process::ExitCode::FAILURE` with a clean `stderr` diagnostic on unreadable/corrupt CLI files instead of panicking.
- **Watch out for:** Set `viewport.with_inner_size([1440.0, 900.0])` so the 3D viewport and side panels open at comfortable CAD proportions.

```rust
--8<-- "laika_viewer/apps/laika-viewer/src/main.rs"
```

### Step 3 · `apps/laika-viewer-cli/Cargo.toml`

- **What you're building:** Headless CLI & verifier binary manifest linking `model`, `geometry`, `render`, `doc`, `io`, `engine`, `mcp`, and `laika_rs`.
- **Key invariant:** Zero `eframe`, `egui`, or `winit` dependencies—`laika-viewer-cli` runs cleanly on SSH servers, Docker containers, and CI runners without X11/Wayland!
- **Watch out for:** Include `serde_json.workspace = true` for structured command output and MCP framing.

```toml
--8<-- "laika_viewer/apps/laika-viewer-cli/Cargo.toml"
```

### Step 4 · `apps/laika-viewer-cli/src/main.rs`

- **What you're building:** Subcommand router (`exec`, `mcp`, `schema`, `render-tutorials`, `verify-stages`) plus `architecture_tests::lower_crates_never_depend_on_higher_layers_or_ui_toolkits`.
- **Key invariant:** `render-tutorials` defaults `out_dir` to `"docs/screenshots/tutorials"` when omitted so `laika-viewer-cli render-tutorials` works zero-config from `laika_viewer/`.
- **Watch out for:** Flush `stdout` after every MCP JSON-RPC response line so stdio agent clients never deadlock on buffered pipes!

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/main.rs"
```

### Step 5 · `apps/laika-viewer-cli/src/sheets.rs`

- **What you're building:** Declarative `TechnicalSheet` catalog (`explain-01-model.png` .. `explain-12-web.png`) pairing each tutorial with 3 Wood-style vector cards.
- **Key invariant:** Uses `DiagramVisual::NurbsAndBrepPatch` for Tutorials 3, 8, and 10 and `DiagramVisual::McpJsonRpcSchema` for Tutorial 10.
- **Watch out for:** Keep formulas and bullets concise (`<= 34` chars) so every card fits its `438 × 404 px` drafting frame cleanly.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/sheets.rs"
```

### Step 6 · `apps/laika-viewer-cli/src/gallery.rs`

- **What you're building:** Generator for all `12` distinct `laika_rs` viewport scenes (`t01.png` .. `t12.png`), exercising `BRep::create_block_with_hole`, `BRep::cut_by_plane`, `Primitives::{arc, spiral, ellipse, wave_surface, create_revolve, create_loft, create_extrusion}`, `PointCloud`, and `ElementFeature` joinery.
- **Key invariant:** Every stage `1..=12` builds a distinct, non-overlapping engineering scene verifying a specific crate capability (`Orthographic` Gumball, `Arctic`, `XRay`, section cut, `PointCloud`, MCP timber portal frame, plane-cut BReps, two-bay colonnade).
- **Watch out for:** Remember `BRep::cut_by_plane` retains the half-space the plane normal points *toward* (`nz < 0` keeps the lower frustum).

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/gallery.rs"
```

### Step 7 · `apps/laika-viewer-cli/src/verify.rs`

- **What you're building:** Automated Student-Simulator gate checking `MAX_FILE_LINES = 420`, `100%` single-owner `--8<--` snippet parity (`1 Step = 1 File`), and isolated `Stage 01..=12` builds.
- **Key invariant:** `retypeability_and_snippet_coverage_gates_pass` also runs as a fast `< 10 ms` unit test during `cargo xtest`, catching oversized files or broken tutorial line slices immediately in CI!
- **Watch out for:** Guard `retypeability_and_snippet_coverage_gates_pass` with `.exists()` on `docs/journey/tutorial-one-model.md` so Stage `11`'s isolated temp directory skips `docs/` cleanly.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/verify.rs"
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

Launch the interactive desktop application locally on that saved archive with:

```sh
cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- target/assembly.laika
```

## Predict and try

Predict what `cargo xtest -p laika-viewer-cli` reports if any `.rs` file grows past `420` lines or if someone accidentally adds `egui.workspace = true` to `crates/engine/Cargo.toml`:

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

Verified via `cargo clippy -p laika-viewer -p laika-viewer-cli -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-cli` (`2/2` architecture & retypeability gates passed), and headless CLI `exec --render` PNG output.

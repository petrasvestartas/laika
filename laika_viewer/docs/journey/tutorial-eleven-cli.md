# Tutorial 11 · Headless CLI, 26-figure gallery and 13-stage compiler verifier

## Goal

Build `apps/laika-viewer-cli` (`8` files) providing headless batch execution (`exec`), gzip-guarded `.pb` rendering (`render-pb`), stdio MCP serving (`mcp`), JSON Schema export (`schema`), `26`-PNG tutorial generation (`render-tutorials`), static audits (`audit.rs`), and the `13`-stage verifier (`verify-stages`).

![Analytical BRep::cut_by_plane bevelled column and truncated pyramid alongside an extruded rational NURBS arc wall rendered headlessly at 1280x720](../screenshots/tutorials/t11.png)

## How it works

`apps/laika-viewer-cli` links `L0`–`L5` and `laika-viewer-mcp` without `egui`, `eframe`, or `winit`:

- **Batch modeling (`main.rs`, `render_pb.rs`):** `exec` runs `--open`, `--cmd`, `--save`, `--export-obj`, and `--render` (`--gizmo-handle <0..=12>`); `render-pb` unpacks `.pb`/`.pb.gz` behind a `128 MiB + 1` cap to `.png` or `P6` `.ppm`.
- **26-figure gallery (`sheets.rs`, `scenes.rs`, `gallery.rs`):** `render-tutorials` loads a `.ttf` via `load_diagram_font`, rasterizes `13` `explain-*.png` sheets, and renders `13` `t01..t13.png` `wgpu` scenes.
- **Audit and verifier (`audit.rs`, `verify.rs`):** `audit_retypeability_and_snippets` enforces `<= 280` lines across all `217` workspace files, `1:1` `### Step` `--8<--` parity, and `L0`–`L6` `Cargo.toml` rules; `verify-stages` compiles Stages `01..=13` against a shared `CARGO_TARGET_DIR`.

## Prerequisites and owned files

Requires [Tutorial 9](tutorial-nine-ui.md) and [Tutorial 10](tutorial-ten-mcp.md). Owns **8 files** in `apps/laika-viewer-cli/`:

1. `apps/laika-viewer-cli/Cargo.toml`
2. `apps/laika-viewer-cli/src/main.rs`
3. `apps/laika-viewer-cli/src/sheets.rs`
4. `apps/laika-viewer-cli/src/scenes.rs`
5. `apps/laika-viewer-cli/src/gallery.rs`
6. `apps/laika-viewer-cli/src/audit.rs`
7. `apps/laika-viewer-cli/src/verify.rs`
8. `apps/laika-viewer-cli/src/render_pb.rs`

### Append-only checkpoint slice (`Stage 11`)

Append `"apps/laika-viewer-cli"` to `[workspace].members` in root `Cargo.toml`:

```toml
# Append to [workspace].members in Cargo.toml:
    "apps/laika-viewer-cli",
```

## Core code walkthrough

### Analytical `BRep::cut_by_plane` frusta and gzip-guarded framing (`apps/laika-viewer-cli/src/scenes.rs:215:251`, `apps/laika-viewer-cli/src/render_pb.rs:12:148`)

![3D analytical BRep::cut_by_plane half-space frustum cap and aspect-matched orthographic framing](../screenshots/tutorials/explain-11-cli.png)

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/scenes.rs:215:251"
```

`build_plane_cut_scene` slices a `220 × 220 × 400 mm` `BRep` box and a `280 × 360 mm` `BRep` pyramid with `BRep::cut_by_plane(&plane)` beside an extruded rational `NURBS` arc wall. `Plane::from_point_normal(p0, n, Some(true))` normalizes `n`, and `cut_by_plane` retains `(x - p0) · n >= 0` while sealing the oblique loop with a planar cap; downward normals (`n_z < 0`) keep the grounded lower solids.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/render_pb.rs:12:148"
```

`unpack_maybe_gzip` checks the `[0x1f, 0x8b]` gzip header and caps `GzDecoder` with `.take(cap + 1)` (`128 MiB`) to reject zip bombs. `run_render_pb` fits `bounds` to `width / height` before converting `VIEWER_TARGET=x,y,z` millimetres into SI `doc.camera.target_m`, then writes binary `P6` `.ppm` RGB triplets or RGBA8 `.png` bytes.

### Static audit and Stage 04 split-crate materializer (`apps/laika-viewer-cli/src/audit.rs:29:121`, `apps/laika-viewer-cli/src/verify.rs:106:214`)

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/audit.rs:29:121"
```

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/verify.rs:106:214"
```

`audit_retypeability_and_snippets` scans all `217` `.rs`, `.wgsl`, `.toml`, and `.html` workspace files, checking `line_count <= 280`, ranged `--8<--` bounds, `step_count == full_in_build`, and unique file ownership across Tutorials `1..=13`. In `verify.rs`, `materialize_stage` copies cumulative crates from `ALL_CRATE_DIRS`, emitting the `10`-module + `7`-shader subset of `crates/render` at Stage `04` and running a standalone `trunk build` at Stage `13`.

## Build

### Step 1 · `apps/laika-viewer-cli/Cargo.toml`

Links `model`, `geometry`, `mesh`, `render`, `doc`, `io`, `engine`, `mcp`, `laika_rs`, `flate2`, `serde`, and `serde_json` without UI dependencies.

```toml
--8<-- "laika_viewer/apps/laika-viewer-cli/Cargo.toml"
```

### Step 2 · `apps/laika-viewer-cli/src/main.rs`

Dispatches `exec`, `render-pb`, `mcp`, `schema`, `render-tutorials`, and `verify-stages` subcommands, plus a `wasm32` `main()` stub.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/main.rs"
```

### Step 3 · `apps/laika-viewer-cli/src/sheets.rs`

Defines `tutorial_sheets()`, pairing each of the `13` tutorials with a 3-panel `TechnicalSheet` rendered to `explain-<slug>.png`.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/sheets.rs"
```

### Step 4 · `apps/laika-viewer-cli/src/scenes.rs`

Locates `.ttf` diagram fonts in `load_diagram_font` and builds the portal, colonnade, Potree dome, and plane-cut scenes.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/scenes.rs"
```

### Step 5 · `apps/laika-viewer-cli/src/gallery.rs`

Renders all `26` tutorial PNGs (`13` `explain-*.png` sheets and `13` `t01..t13.png` scenes) via `RenderDevice::open_headless()`.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/gallery.rs"
```

### Step 6 · `apps/laika-viewer-cli/src/audit.rs`

Enforces `MAX_FILE_LINES = 280`, single-owner `--8<--` parity across `TUTORIAL_FILES`, snippet line bounds, and `L0`–`L6` `Cargo.toml` layer rules.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/audit.rs"
```

### Step 7 · `apps/laika-viewer-cli/src/verify.rs`

Materializes Stages `01..=13` in isolated directories and runs `clippy -D warnings`, `cargo test`, `wasm32` checks, and Stage `13` `trunk build`.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/verify.rs"
```

### Step 8 · `apps/laika-viewer-cli/src/render_pb.rs`

Decodes raw or `.pb.gz` protobuf sessions (`128 MiB` cap), applies `VIEWER_*` camera and shading overrides, and writes `.png` or `.ppm` images.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/render_pb.rs"
```

## Run and observe

Build a perforated `BRep` block and revolved `NURBS` shell headlessly, measure SI volume, highlight Gumball handle `2` (`Translate(Z)`), and render a `1280 × 720` PNG:

```sh
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- exec \
  --cmd "solid.block_with_hole -220,0,0 260 260 110 72" \
  --cmd "surface.revolve 220,0,0 120 260" \
  --cmd "select.clear" \
  --cmd "view.fit" \
  --cmd "measure.volume" \
  --cmd "select.by_id 2" \
  --gizmo-handle 2 \
  --save target/assembly.laika \
  --render target/assembly.png
```

Inspect `target/assembly.png` to verify the highlighted `+Z` Gumball arrow on object `#2`.

## Predict and try

Run the static architecture and `--8<--` ownership audit tests:

```sh
cargo xtest -p laika-viewer-cli -- --nocapture
```

`lower_crates_never_depend_on_higher_layers_or_ui_toolkits` and `retypeability_and_snippet_coverage_gates_pass` run in `< 15 ms` and report any file over `280` lines, out-of-range `--8<--` slice, or forbidden crate dependency.

## Question and answer

**Why does `verify-stages` share `CARGO_TARGET_DIR` across all 13 materialized directories while deleting each `stage_dir` after checking?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Compare `13` separate `wgpu`, `naga`, `egui`, and `laika_rs` `target/` caches (`> 32 GiB`) against a single shared artifact directory.

    **The answer:** Sharing `CARGO_TARGET_DIR` compiles external dependencies once while recompiling each stage's workspace crates cleanly with `CARGO_INCREMENTAL=0` and minimal disk usage.

## Validation

Run `cargo clippy -p laika-viewer-cli --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, `cargo xtest -p laika-viewer-cli`, and `cargo check -p laika-viewer-cli --target wasm32-unknown-unknown`.

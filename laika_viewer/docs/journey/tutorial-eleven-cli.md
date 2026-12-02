# Tutorial 11 · Headless CLI, 26-figure gallery and 13-stage compiler verifier

## Goal

Build `apps/laika-viewer-cli` (`main`, `sheets`, `scenes`, `gallery`, `audit`, `verify`, and `render_pb`) providing zero-window CAD batch execution (`exec`), gzip-guarded `.pb` session rendering (`render-pb`), stdio MCP serving (`mcp`), JSON Schema export (`schema`), automated `26`-PNG tutorial diagram and `wgpu` scene generation (`render-tutorials`), static architecture & line-budget unit-test audits (`audit.rs`), and the isolated `13`-stage compiler verifier (`verify-stages`).

![Analytical BRep::cut_by_plane bevelled column and truncated pyramid alongside an extruded rational NURBS arc wall rendered headlessly at 1280x720](../screenshots/tutorials/t11.png)

## How it works

`apps/laika-viewer-cli` links the `L0`–`L5` modeling and rendering crates plus `laika-viewer-mcp` without pulling in `egui`, `eframe`, or `winit`, so every subcommand executes headlessly on SSH machines, containers, and CI runners:

- **Headless batch modeling and `.pb` session rendering (`main.rs`, `render_pb.rs`):** `exec` chains `--open`, repeatable `--cmd` scripts, `--save <out.laika>`, `--export-obj <out.obj>`, and `--render <out.png>` (including `--gizmo` and `--gizmo-handle <0..=12>` via `GizmoHandle::from_shader_id` to highlight any of the 13 Gumball handles in regression snapshots). `render-pb` unpacks raw or gzipped `.pb`/`.pb.gz` protobuf sessions behind a `128 MiB + 1` decompression guard, frames orthographic or perspective views to the exact `width / height` output aspect ratio before applying optional millimetre `VIEWER_TARGET` overrides in SI metres, and writes either compressed `.png` or raw `P6` `.ppm` frames.
- **26-image gallery and analytical half-space cuts (`sheets.rs`, `scenes.rs`, `gallery.rs`):** `render-tutorials` (writing into `target/tutorials` by default) locates a sans-serif TrueType face (`load_diagram_font` checking `assets/text/` first with Linux/macOS system font fallbacks), rasterizes all `13` 3-panel technical sheets (`explain-01-model.png` .. `explain-13-stage.png`), and renders all `13` headless `wgpu` viewport scenes (`t01..t13.png`), exercising analytical `BRep::cut_by_plane` half-space frusta, rational `NURBS` lofts, Potree LOD splats with Eye-Dome Lighting, and the split Stage composition.
- **Static `< 15 ms` audit and 13-stage isolated compiler verifier (`audit.rs`, `verify.rs`):** `audit_retypeability_and_snippets` enforces the `280`-line ceiling across all `214` workspace files, `1:1` `### Step` to full-file `--8<--` parity inside `## Build`, valid line-sliced snippet bounds, and acyclic `L0`–`L6` `Cargo.toml` boundaries. `verify-stages` then materializes Stages `01..=13` one by one into clean temporary directories—including Stage `04`'s split `crates/render` subset and Stage `13`'s standalone `trunk build`—sharing `CARGO_TARGET_DIR` so third-party crates compile once.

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

Append `"apps/laika-viewer-cli"` to `[workspace].members` in root `Cargo.toml` (`11` of the workspace's `12` crate/app subdirectories are now registered, leaving `crates/stage` for [Tutorial 12](tutorial-thirteen-stage.md)):

```toml
# Append to [workspace].members in Cargo.toml:
    "apps/laika-viewer-cli",
```

## Core code walkthrough

### Analytical `BRep::cut_by_plane` half-space frusta and gzip-guarded aspect framing (`apps/laika-viewer-cli/src/gallery.rs:212:247`, `apps/laika-viewer-cli/src/render_pb.rs:12:148`)

![3D analytical BRep::cut_by_plane half-space frustum cap and aspect-matched orthographic framing](../screenshots/tutorials/explain-11-cli.png)

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/gallery.rs:212:247"
```

Stage `11`'s viewport scene (`t11.png`) slices a translated `220 × 220 × 400 mm` `BRep` column and a `280 × 360 mm` `BRep` pyramid analytically via `BRep::cut_by_plane(&plane)` alongside an extruded rational `NURBS` arc wall. In `laika_rs`, `Plane::from_point_normal(p0, n, Some(true))` normalizes `n` and `cut_by_plane` retains the closed half-space `(x - p0) · n >= 0` while sealing the oblique intersection loop with a planar cap face. Passing downward-pointing normals `n_1 = (0.32, -0.28, -0.90)` at `p0 = (-360, 0, 270) mm` and `n_2 = (-0.18, 0.22, -0.96)` at `p0 = (0, 0, 210) mm` (`n_z < 0`) satisfies `(x - p0) · n >= 0` for `z <= z_0`, keeping the grounded lower column and truncated pyramid frustum rather than the severed upper apex.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/render_pb.rs:12:148"
```

In `render_pb.rs`, `unpack_maybe_gzip` checks for the two-byte RFC 1952 gzip magic `[0x1f, 0x8b]` and wraps `GzDecoder` in `.take(cap + 1)` (`cap = 128 * 1024 * 1024` bytes = `128 MiB`): reading at most one byte past `128 MiB` catches zip bombs deterministically without unbounded heap growth. Next, `run_render_pb` selects orthographic projection unless `VIEWER_VIEW=eye` or `VIEWER_PERSP` is active, applies `view.standard`, fits the scene bounding box to the exact output aspect ratio `f64::from(width) / f64::from(height).max(1.0)`, and *then* applies any `VIEWER_TARGET=x,y,z` override—dividing CAD millimetres by `1_000.0` into SI `doc.camera.target_m` so custom focal centres preserve the fitted zoom distance. Finally, `.ppm` targets stream a binary Netpbm `P6\n{width} {height}\n255\n` header followed by RGB byte triplets (`&px[..3]`), while `.png` targets encode compressed RGBA8 via `encode_rgba_png`.

### Static `< 15 ms` audit and Stage 04 split-crate materializer (`apps/laika-viewer-cli/src/audit.rs:29:121`, `apps/laika-viewer-cli/src/verify.rs:109:216`)

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/audit.rs:29:121"
```

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/verify.rs:109:216"
```

`audit_retypeability_and_snippets` collects every `.rs`, `.wgsl`, `.toml`, and `.html` file across root config files, `src/`, `crates/`, and `apps/`, verifies `line_count <= MAX_FILE_LINES` (`280`), checks every `--8<-- "laika_viewer/<path>[:start:end]"` directive across `TUTORIAL_FILES`, confirms `step_count == full_in_build` inside each tutorial's `## Build` section, and verifies that every workspace file has a unique owner across Tutorials `1..=13`. In `verify.rs`, `ALL_CRATE_DIRS` lists all `12` crate and app subdirectories in cumulative course order; when `materialize_stage` builds Stage `04` (`04-render-passes`), it copies only the `9` Stage `04` `.rs` modules and `7` `.wgsl` shaders of `crates/render` and writes the interim `9`-module `crates/render/src/lib.rs` stub—proving Tutorial 4 compiles standalone before Tutorial 5 adds the remaining `6` picking, snapshot, and diagram modules (`8` files). At Stage `13`, `materialize_stage` copies the complete root `Cargo.toml`, `src/`, `Trunk.toml`, `index.html`, `assets/`, and `examples/stage/` into `target/stage-verify/13-web-stage-complete`, after which `verify_all_thirteen_stages` runs `verify_standalone_trunk_if_installed` for a zero-hook `trunk build`.

## Build

### Step 1 · `apps/laika-viewer-cli/Cargo.toml`

Link `model`, `geometry`, `mesh`, `render`, `doc`, `io`, `engine`, `mcp`, `laika_rs`, `flate2`, `serde`, and `serde_json` with zero `egui`, `eframe`, or `winit` dependencies.

```toml
--8<-- "laika_viewer/apps/laika-viewer-cli/Cargo.toml"
```

### Step 2 · `apps/laika-viewer-cli/src/main.rs`

Route `exec` (supporting `--open`, repeatable `--cmd`, `--save`, `--export-obj`, `--render`, `--width`, `--height`, `--gizmo`, and `--gizmo-handle <0..=12>` via `GizmoHandle::from_shader_id`), `render-pb`, `mcp` (flushing `stdout` after each newline-delimited JSON-RPC reply), `schema`, `render-tutorials`, and `verify-stages`, plus a `wasm32` `main()` stub.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/main.rs"
```

### Step 3 · `apps/laika-viewer-cli/src/sheets.rs`

Define `tutorial_sheets()`, pairing each of the `13` tutorials (`01-model` .. `13-stage`) with a declarative 3-card `TechnicalSheet` rendered into `explain-<slug>.png` (`explain-01-model.png` .. `explain-13-stage.png`).

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/sheets.rs"
```

### Step 4 · `apps/laika-viewer-cli/src/scenes.rs`

Implement `load_diagram_font` (checking `assets/text/NotoSans-Regular*.ttf` before falling back to standard Linux/macOS `NotoSans`, `DejaVuSans`, or `Arial` paths) alongside `build_mcp_timber_portal_scene` and `build_two_bay_colonnade_scene`.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/scenes.rs"
```

### Step 5 · `apps/laika-viewer-cli/src/gallery.rs`

`render_all_tutorials` generates all `26` PNGs (`13` `explain-*.png` sheets + `13` `t01..t13.png` `wgpu` renders), building distinct per-stage CAD and point-cloud assemblies including `BRep::cut_by_plane` half-space frusta in Stage `11` and the `640 × 720` left-pane funicular network composited via `compose_stage_split_png` in Stage `13`.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/gallery.rs"
```

### Step 6 · `apps/laika-viewer-cli/src/audit.rs`

Enforce `MAX_FILE_LINES = 280`, `1:1` `### Step` to full-file `--8<--` ownership across `TUTORIAL_FILES`, valid line-range bounds, and acyclic `L0`–`L6` `Cargo.toml` dependency rules in two `< 15 ms` unit tests.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/audit.rs"
```

### Step 7 · `apps/laika-viewer-cli/src/verify.rs`

`verify_all_thirteen_stages` materializes Stages `01..=13` across all `12` `ALL_CRATE_DIRS` subdirectories (handling Stage `04`'s split `crates/render` stub and Stage `13`'s standalone `trunk build`), running `cargo clippy -- -D warnings`, `cargo test`, and `cargo check --target wasm32-unknown-unknown` against a shared `CARGO_TARGET_DIR`.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/verify.rs"
```

### Step 8 · `apps/laika-viewer-cli/src/render_pb.rs`

`run_render_pb` decodes raw or `.pb.gz` sessions (`128 MiB + 1` cap in `unpack_maybe_gzip`), configures flat, lit, `Arctic`, or `XRay` shading and `VIEWER_EDL` from environment variables, fits bounds to `width / height` before applying SI-converted `VIEWER_TARGET` millimetre coordinates, and writes `.png` or binary `P6` `.ppm` output.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/render_pb.rs"
```

## Run and observe

Execute a headless batch pipeline that constructs a perforated `BRep` block and a revolved `NURBS` shell, frames the full two-object scene, measures the exact SI volume of the `PerforatedBlock`, highlights Gumball handle `2` (`Translate(Z)`) on the revolved surface, saves a `.laika` archive, and renders a `1280 × 720` PNG:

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

Inspect `target/assembly.png` to see the active `+Z` Gumball arrow highlighted on the revolved surface, or open `target/assembly.laika` interactively in `laika-viewer`.

## Predict and try

Predict what `cargo xtest -p laika-viewer-cli` reports if any workspace source file exceeds `280` lines, if a `--8<--` line slice points past end-of-file, or if `egui.workspace = true` is added to `crates/engine/Cargo.toml`:

```sh
cargo xtest -p laika-viewer-cli -- --nocapture
```

Both `lower_crates_never_depend_on_higher_layers_or_ui_toolkits` and `retypeability_and_snippet_coverage_gates_pass` execute in `< 15 ms`, pinpointing the exact file path, line count, or forbidden crate dependency.

## Question and answer

**Why does `verify-stages` share `CARGO_TARGET_DIR` across all 13 materialized stage directories while deleting each temporary `stage_dir` immediately after checking?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Multiply a `2.5 GiB` `wgpu` + `naga` + `egui` + `laika_rs` build cache by `13` separate `target/` directories (`> 32 GiB` of duplicated `.rlib` artifacts and minutes of repeated dependency compilation).

    **The answer:** Pointing `CARGO_TARGET_DIR` at one shared cache compiles third-party dependencies once while recompiling each stage's own materialized workspace crates from scratch with `CARGO_INCREMENTAL=0`, keeping disk usage small and verifying all `13` stages rapidly.

## Validation

Run `cargo clippy -p laika-viewer-cli --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, `cargo xtest -p laika-viewer-cli`, and `cargo check -p laika-viewer-cli --target wasm32-unknown-unknown` to confirm `0` warnings and `2/2` passing architecture and `--8<--` snippet ownership gates.

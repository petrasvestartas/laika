# Tutorial 11 · Headless CLI, 26-figure gallery and 13-stage compiler verifier

## Goal

Build `apps/laika-viewer-cli` (`9` files) providing headless batch execution (`exec`), scene inspection (`inspect`), format conversion (`convert`), gzip-guarded `.pb` rendering (`render-pb`), stdio MCP serving (`mcp` / `serve`), JSON Schema export (`schema`), `26`-PNG baseline figure generation (`render-tutorials`), static audits (`audit.rs`), and the `13`-stage verifier (`verify-stages`).

![Analytical BRep::cut_by_plane bevelled column and truncated pyramid alongside an extruded rational NURBS arc wall rendered headlessly at 1280x720](../screenshots/tutorials/t11.png)

## How it works

`apps/laika-viewer-cli` links `L0`–`L5` and `laika-viewer-mcp` without `egui`, `eframe`, or `winit`:

- **Batch modeling, inspection, conversion, and `.pb` stills (`main.rs`, `cli_ops.rs`, `render_pb.rs`):** `exec` interleaves positional inputs, `--open`, `--cmd` phrases, and `--op` JSON objects before writing `--save` canonical `.laika` archives, `--export-obj`, and `--render` `.png` or binary `P6` `.ppm` images (`--gizmo-handle <0..=12>`); `inspect` prints scene counts, layers, and `bounds_mm`; `convert` translates inputs to `.laika`, `.session`, or `.obj`; `render-pb` decodes `.pb`/`.pb.gz` via `decode_session_pb` (`512 MiB` cap) with `VIEWER_*` overrides.
- **26-figure baseline gallery (`sheets.rs`, `scenes.rs`, `gallery.rs`):** `render-tutorials` loads a `.ttf` via `load_diagram_font`, rasterizes `13` 3-card `TechnicalSheet` `explain-<slug>.png` summaries, and renders `13` `t01..t13.png` `wgpu` scenes via `RenderDevice::open_headless()`, complementing the multi-panel 3D geometric plates rendered directly in Laika Viewer across `docs/screenshots/tutorials/`.
- **Static audit and 13-stage verifier (`audit.rs`, `verify.rs`, `/laika_viewer_stages`):** `audit_retypeability_and_snippets` enforces `<= 280` lines across all `255` workspace files, `1:1` `### Step` `--8<--` parity, and `L0`–`L6` `Cargo.toml` rules; `verify-stages` materializes and compiles Stages `01..=13` against a shared `CARGO_TARGET_DIR`.

## Prerequisites and owned files

Requires [Tutorial 9](tutorial-nine-ui.md) and [Tutorial 10](tutorial-ten-mcp.md). Owns **9 files** in `apps/laika-viewer-cli/`:

1. `apps/laika-viewer-cli/Cargo.toml`
2. `apps/laika-viewer-cli/src/main.rs`
3. `apps/laika-viewer-cli/src/cli_ops.rs`
4. `apps/laika-viewer-cli/src/sheets.rs`
5. `apps/laika-viewer-cli/src/scenes.rs`
6. `apps/laika-viewer-cli/src/gallery.rs`
7. `apps/laika-viewer-cli/src/audit.rs`
8. `apps/laika-viewer-cli/src/verify.rs`
9. `apps/laika-viewer-cli/src/render_pb.rs`

### Append-only checkpoint slice (`Stage 11`)

Append `"apps/laika-viewer-cli"` to `[workspace].members` in root `Cargo.toml`:

```toml
# Append to [workspace].members in root Cargo.toml:
    "apps/laika-viewer-cli",
```

## Core code walkthrough

Each code block below is a read-only excerpt that explains an idea. Type the full files in **Build**.

### CLI subcommand dispatch and `--cmd` / `--op` / `inspect` / `convert` operations (`apps/laika-viewer-cli/src/main.rs:43:79`, `apps/laika-viewer-cli/src/cli_ops.rs:114:203`)

| Subcommand | Arguments & behavior |
| --- | --- |
| `exec` | `[<file>...] [--open <file>] [--cmd <line>]... [--op <json>]... [--save <out.laika>] [--export-obj <out.obj>] [--render <out.png\|out.ppm>] [--width <px>] [--height <px>] [--gizmo] [--gizmo-handle <0..=12>]` |
| `inspect` | `<file>` — prints pretty JSON with `object_count`, `layer_count`, `layers`, `bounds_mm`, and `objects` |
| `convert` | `<in> <out.laika\|out.session\|out.obj>` — opens any supported CAD/scan input and writes canonical `.laika`/`.session` or Wavefront `.obj` |
| `render-pb` | `<out.png\|out.ppm> <in.pb>` — renders `.pb`/`.pb.gz` (`512 MiB` cap) honoring `VIEWER_ARCTIC`, `VIEWER_W`, `VIEWER_H`, `VIEWER_VIEW`, `VIEWER_TARGET`, `VIEWER_EDL`, `VIEWER_OPACITY`, `VIEWER_PERSP`, `VIEWER_OUTLINES`, `VIEWER_LIT`, `VIEWER_NO_GRID`, and `VIEWER_GROUND` |
| `mcp` / `serve` | `mcp [--open <file>]` or `serve [--stdio] [--open <file>]` — runs `McpServer` over newline-delimited JSON-RPC 2.0 stdio |
| `schema` | Emits pretty JSON Schema descriptors for all `114` `COMMANDS` |
| `render-tutorials` | `[out_dir]` — headlessly renders `26` baseline verification PNGs (`13` `TechnicalSheet` summaries + `13` `t01..t13.png` `wgpu` scenes) |
| `verify-stages` | Materializes and verifies all `13` isolated stages (`clippy -D warnings`, `cargo test`, `wasm32` check, and Stage `13` `trunk build`; see `/laika_viewer_stages`) |

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 43–79 of `apps/laika-viewer-cli/src/main.rs`. Type the full file in [Step 2 · `main.rs`](#step-2-appslaika-viewer-clisrcmainrs).

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/main.rs:43:79"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 114–203 of `apps/laika-viewer-cli/src/cli_ops.rs`. Type the full file in [Step 3 · `cli_ops.rs`](#step-3-appslaika-viewer-clisrccli_opsrs).

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/cli_ops.rs:114:203"
```

`exec_op_json` accepts `{"id"|"cmd"|"op": ...}` objects in both dotted (`solid.box`) and underscore (`solid_box`) form, extracting either nested `"arguments"` / `"args"` maps or flat sibling fields so CLI `--op` calls match MCP `tools/call` payloads verbatim.

### Analytical `BRep::cut_by_plane` frusta and headless `.pb` framing (`apps/laika-viewer-cli/src/scenes.rs:215:251`, `apps/laika-viewer-cli/src/render_pb.rs:10:130`)

![3D analytical BRep::cut_by_plane half-space frustum cap and aspect-matched orthographic framing](../screenshots/tutorials/explain-11-cli.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 215–251 of `apps/laika-viewer-cli/src/scenes.rs`. Type the full file in [Step 5 · `scenes.rs`](#step-5-appslaika-viewer-clisrcscenesrs).

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/scenes.rs:215:251"
```

`build_plane_cut_scene` slices a `220 × 220 × 400 mm` `BRep` box and a `280 × 360 mm` `BRep` pyramid with `BRep::cut_by_plane(&plane)` beside an extruded rational `NURBS` arc wall. `Plane::from_point_normal(p0, n, Some(true))` normalizes `n`, and `cut_by_plane` retains `(x - p0) · n >= 0` while sealing the oblique loop with a planar cap; downward normals (`n_z < 0`) keep the lower solids resting on `Z = 0`.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 10–130 of `apps/laika-viewer-cli/src/render_pb.rs`. Type the full file in [Step 9 · `render_pb.rs`](#step-9-appslaika-viewer-clisrcrender_pbrs).

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/render_pb.rs:10:130"
```

`run_render_pb` delegates `.pb`/`.pb.gz` decompression and finiteness checks (`512 MiB` cap) to `laika_viewer_io::decode_session_pb`, fits `bounds` to `width / height` before converting `VIEWER_TARGET=x,y,z` millimetres into SI `doc.camera.target_m`, and writes binary `P6` `.ppm` RGB triplets (`as_chunks::<4>()`) or RGBA8 `.png` bytes.

### Static audit and Stage 04 split-crate materializer (`apps/laika-viewer-cli/src/audit.rs:28:121`, `apps/laika-viewer-cli/src/verify.rs:106:216`)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 28–121 of `apps/laika-viewer-cli/src/audit.rs`. Type the full file in [Step 7 · `audit.rs`](#step-7-appslaika-viewer-clisrcauditrs).

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/audit.rs:28:121"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 106–216 of `apps/laika-viewer-cli/src/verify.rs`. Type the full file in [Step 8 · `verify.rs`](#step-8-appslaika-viewer-clisrcverifyrs).

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/verify.rs:106:216"
```

`audit_retypeability_and_snippets` scans all `255` `.rs`, `.wgsl`, `.toml`, and `.html` workspace files, checking `line_count <= 280`, ranged `--8<--` bounds, `step_count == full_in_build`, and unique file ownership across Tutorials `1..=13`. In `verify.rs`, `materialize_stage` copies cumulative crates from `ALL_CRATE_DIRS`, emitting the Stage `04` pass/shader subset of `crates/render` before Stage `05` adds GPU picking and running a standalone `trunk build` at Stage `13` (see `/laika_viewer_stages`).

## Build

### Step 1 · `apps/laika-viewer-cli/Cargo.toml`

Links `model`, `geometry`, `mesh`, `render`, `doc`, `io`, `engine`, `mcp`, `laika_rs`, `flate2`, `serde`, and `serde_json` without UI dependencies.

```toml
--8<-- "laika_viewer/apps/laika-viewer-cli/Cargo.toml"
```

### Step 2 · `apps/laika-viewer-cli/src/main.rs`

Dispatches `exec`, `inspect`, `convert`, `render-pb`, `mcp` / `serve`, `schema`, `render-tutorials`, and `verify-stages` subcommands, plus a `wasm32` `main()` stub.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/main.rs"
```

### Step 3 · `apps/laika-viewer-cli/src/cli_ops.rs`

Implements `run_exec`, `exec_op_json`, `run_inspect`, `run_convert`, `load_cli_input`, and headless `.png` / binary `P6` `.ppm` `render_to_file` output.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/cli_ops.rs"
```

### Step 4 · `apps/laika-viewer-cli/src/sheets.rs`

Defines `tutorial_sheets()`, pairing each of the `13` tutorials with a 3-panel `TechnicalSheet` rendered to `explain-<slug>.png`.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/sheets.rs"
```

### Step 5 · `apps/laika-viewer-cli/src/scenes.rs`

Locates `.ttf` diagram fonts in `load_diagram_font` and builds the portal, colonnade, Potree dome, and plane-cut scenes.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/scenes.rs"
```

### Step 6 · `apps/laika-viewer-cli/src/gallery.rs`

Renders all `26` baseline tutorial PNGs (`13` `TechnicalSheet` `explain-*.png` summaries and `13` `t01..t13.png` scenes) via `RenderDevice::open_headless()`.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/gallery.rs"
```

### Step 7 · `apps/laika-viewer-cli/src/audit.rs`

Enforces `MAX_FILE_LINES = 280`, single-owner `--8<--` parity across `TUTORIAL_FILES`, snippet line bounds, and `L0`–`L6` `Cargo.toml` layer rules.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/audit.rs"
```

### Step 8 · `apps/laika-viewer-cli/src/verify.rs`

Materializes Stages `01..=13` in isolated directories and runs `clippy -D warnings`, `cargo test`, `wasm32` checks, and Stage `13` `trunk build`.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/verify.rs"
```

### Step 9 · `apps/laika-viewer-cli/src/render_pb.rs`

Decodes raw or `.pb.gz` protobuf sessions (`512 MiB` cap via `decode_session_pb`), applies `VIEWER_*` camera and shading overrides, and writes `.png` or `.ppm` images.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/render_pb.rs"
```

## Run and observe

Build a perforated `BRep` block and revolved `NURBS` shell headlessly, apply an `--op` JSON style update, highlight Gumball handle `2` (`Translate(Z)`), render a `1280 × 720` PNG, and inspect the saved `.laika` archive:

```sh
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- exec \
  --cmd "solid.block_with_hole -220,0,0 260 260 110 72" \
  --cmd "surface.revolve 220,0,0 120 260" \
  --op '{"op":"view.arctic","enabled":true}' \
  --cmd "select.clear" \
  --cmd "view.fit" \
  --cmd "measure.volume" \
  --cmd "select.by_id 2" \
  --gizmo-handle 2 \
  --save target/assembly.laika \
  --render target/assembly.png
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- inspect target/assembly.laika
```

Inspect `target/assembly.png` to verify the Arctic-shaded assembly and highlighted `+Z` Gumball arrow on object `#2`.

## Predict and try

Run the static architecture and `--8<--` ownership audit tests:

```sh
cargo xtest -p laika-viewer-cli -- --nocapture
```

`lower_crates_never_depend_on_higher_layers_or_ui_toolkits` and `retypeability_and_snippet_coverage_gates_pass` run in `< 15 ms` and report any file over `280` lines, out-of-range `--8<--` slice, or forbidden crate dependency.

## Question and answer

**Why does `verify-stages` point every isolated stage build at one shared `CARGO_TARGET_DIR` while deleting each temporary `stage_dir` immediately after verification?**

??? tip "Answer"
    A shared `CARGO_TARGET_DIR` reuses compiled third-party crates (`wgpu`, `naga`, `egui`, `laika_rs`) across all `13` stages while `CARGO_INCREMENTAL=0` recompiles each stage's workspace crates cleanly and removing each `stage_dir` keeps workspace disk usage bounded.

## Validation

Run `cargo clippy -p laika-viewer-cli --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, `cargo xtest -p laika-viewer-cli`, and `cargo check -p laika-viewer-cli --target wasm32-unknown-unknown`.

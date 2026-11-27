# Tutorial 11 · Native desktop app, headless CLI and stage compiler verifier

## Goal

Build the two native application binaries—`apps/laika-viewer` (local desktop `eframe` window on `wgpu`) and `apps/laika-viewer-cli` (`exec`, `mcp`, `schema`, `render-tutorials`, `verify-stages`, and automated `AGENTS.md` layer-boundary tests).

![Showcase CAD scene rendered headlessly at 1280x720 by laika-viewer-cli exec --render](../screenshots/tutorials/t11.png)

## How it works

`apps/laika-viewer` is an `80`-line thin shell that loads an optional CLI file (`.laika`, `.pb`, `.json`, `.obj`, or `.xyz`) or runs `doc.demo_scene`, then launches `LaikaWorkbench` via `eframe::run_native` on `Renderer::Wgpu`. `apps/laika-viewer-cli` drives the exact same lower crates without opening a window: `exec` runs batch `--cmd` pipelines and writes `.laika`/`.obj`/`.png` outputs, `mcp` serves JSON-RPC 2.0 over stdio, `render-tutorials` rasterizes all `24` tutorial PNGs, and `verify-stages` materializes Stages `01..=12` one-by-one in an isolated directory to prove every single tutorial compiles, passes `clippy -- -D warnings`, passes `cargo test`, and builds for `wasm32-unknown-unknown`.

![Native wgpu desktop binary, headless CLI subcommands, and automated 12-stage compiler verifier](../screenshots/tutorials/explain-11-cli.png)

## Prerequisites and owned files

Requires [Tutorial 9](tutorial-nine-ui.md) and [Tutorial 10](tutorial-ten-mcp.md). Owns **6 files** in `apps/`:

1. `apps/laika-viewer/Cargo.toml`
2. `apps/laika-viewer/src/main.rs`
3. `apps/laika-viewer-cli/Cargo.toml`
4. `apps/laika-viewer-cli/src/main.rs`
5. `apps/laika-viewer-cli/src/gallery.rs`
6. `apps/laika-viewer-cli/src/verify.rs`

### Compilable checkpoint slice (`Stage 11`)

Append `"apps/laika-viewer"` and `"apps/laika-viewer-cli"` to `[workspace].members` in `Cargo.toml`. Both `main.rs` files gate native `eframe::run_native` / filesystem CLI code behind `#[cfg(not(target_arch = "wasm32"))]` with an empty `wasm32` `fn main() {}` stub so `cargo check --workspace --target wasm32-unknown-unknown` succeeds across the whole workspace without flags.

## Core code walkthrough

### Native desktop `eframe::run_native` launcher (`apps/laika-viewer/src/main.rs:20:52`)

```rust
--8<-- "laika_viewer/apps/laika-viewer/src/main.rs:20:52"
```

Notice how `desktop::run()` contains zero custom UI or shader code—it constructs a `Document`, invokes `run_by_id(&mut doc, "doc.demo_scene", &json!({}))` (or loads `argv[1]`), and hands `doc` to the exact `LaikaWorkbench` built in Tutorial 9.

## Build

### Step 1 · `apps/laika-viewer/Cargo.toml` and `src/main.rs`

Create the native desktop binary crate (`wayland` and `x11` enabled on native targets):

```toml
--8<-- "laika_viewer/apps/laika-viewer/Cargo.toml"
```

```rust
--8<-- "laika_viewer/apps/laika-viewer/src/main.rs"
```

### Step 2 · `apps/laika-viewer-cli/Cargo.toml` and `src/main.rs`

Create the headless CLI + MCP stdio server + `architecture_tests` layer-boundary verifier:

```toml
--8<-- "laika_viewer/apps/laika-viewer-cli/Cargo.toml"
```

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/main.rs"
```

### Step 3 · `apps/laika-viewer-cli/src/gallery.rs`

Type `apps/laika-viewer-cli/src/gallery.rs` to generate all `12` Wood-style technical diagrams (`explain-01-model.png` .. `explain-12-web.png`) and all `12` headless `wgpu` viewport captures (`t01.png` .. `t12.png`).

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/gallery.rs"
```

### Step 4 · `apps/laika-viewer-cli/src/verify.rs`

Type `apps/laika-viewer-cli/src/verify.rs` to materialize and compile Stages `01..=12` sequentially against the shared Cargo target cache.

```rust
--8<-- "laika_viewer/apps/laika-viewer-cli/src/verify.rs"
```

## Run and observe

Run a headless batch CAD pipeline that creates a box, measures its SI volume, saves a `.laika` project archive, and renders a `1280×720` PNG:

```sh
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- exec \
  --cmd "solid.box 0,0,0 240 240 600" \
  --cmd "view.fit" \
  --cmd "measure.volume" \
  --save target/column.laika \
  --render target/column.png
```

Launch the interactive desktop application locally with:

```sh
cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- target/column.laika
```

## Predict and try

Predict what `cargo xtest -p laika-viewer-cli` does if someone accidentally adds `egui.workspace = true` to `crates/engine/Cargo.toml`. `architecture_tests::lower_crates_never_depend_on_higher_layers_or_ui_toolkits` inspects the `[dependencies]` section of every `L0..L5` manifest and fails immediately with `"crates/engine/Cargo.toml violates AGENTS.md layer boundary by referencing egui"`.

## Question and answer

**Why does `verify-stages` share `CARGO_TARGET_DIR` across all 12 materialized stage directories while deleting each temporary `stage_dir` after checking?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Multiply a `2.5 GiB` `wgpu` + `egui` + `laika_rs` dependency build directory by `12` independent tutorial stages (`30 GiB` of duplicated `.rlib` artifacts).

    **The answer:** Sharing `CARGO_TARGET_DIR` compiles third-party crates (`wgpu`, `naga`, `egui`, `laika_rs`) once while still recompiling each materialized stage's own workspace crates from scratch in total isolation—keeping disk usage under a few gigabytes and verifying all `12` stages in seconds.

## Validation

Verified via `cargo clippy -p laika-viewer -p laika-viewer-cli -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-cli` (`architecture_tests` passed), and headless CLI `exec --render` PNG output.

# Tutorial 9 · Data-driven egui workbench and Reverse-Z offscreen viewport

## Goal

Create the `L6` `laika-viewer-ui-egui` crate (`state`, `theme`, `viewport`, and `workbench`) implementing a thin `eframe::App` styled strictly from `ThemeTokens`, with `serde` `UiState` and an offscreen `Rgba8Unorm` + `Depth32Float` 3D CAD viewport.

![Shaded+Edges CAD viewport rendered into ViewportTarget with crisp 25-degree creases and selection highlight](../screenshots/tutorials/t09.png)

## How it works

`UiState` holds only pure serializable view state (panel visibility, command-dock draft, log lines, active Gumball handle, and frame counter). Instead of relying on window swapchain depth state—which differs across backends and clears to forward `1.0`—`ViewportTarget` allocates its own `(Rgba8Unorm, Depth32Float)` texture pair resized to the central panel, clears `Depth32Float` to `0.0` for Infinite Reverse-Z, encodes `SceneGpu::draw_into_pass`, and registers the colour view with `egui_wgpu::Renderer::register_native_texture`. Every toolbar button, layer checkbox, and Command Dock submission delegates to `laika_viewer_engine::run_by_id` or `run_command_line`.

![Serializable UiState, offscreen Rgba8Unorm + Depth32Float egui texture registration, and command-driven panels](../screenshots/tutorials/explain-09-ui.png)

## Prerequisites and owned files

Requires [Tutorial 5](tutorial-five-picking.md) and [Tutorial 8](tutorial-eight-commands.md). Owns **6 files** in `crates/ui-egui/`:

1. `crates/ui-egui/Cargo.toml`
2. `crates/ui-egui/src/lib.rs`
3. `crates/ui-egui/src/state.rs`
4. `crates/ui-egui/src/theme.rs`
5. `crates/ui-egui/src/viewport.rs`
6. `crates/ui-egui/src/workbench.rs`

### Compilable checkpoint slice (`Stage 09`)

Append `"crates/ui-egui"` to `[workspace].members` in `Cargo.toml` and `pub use laika_viewer_ui_egui as ui;` to `src/lib.rs`. This is the first layer (`L6`) permitted by `AGENTS.md` to depend on `egui`, `egui-wgpu`, and `eframe`.

## Core code walkthrough

### Offscreen Reverse-Z texture target registered in `egui_wgpu` (`crates/ui-egui/src/viewport.rs:29:156`)

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport.rs:29:156"
```

Whenever the central `egui` panel changes pixel dimensions `[pw, ph]`, `ViewportTarget::draw` reallocates `color_tex` (`Rgba8Unorm`) and `depth_tex` (`Depth32Float`) and updates `self.texture_id` in place via `update_egui_texture_from_wgpu_texture`, allowing `egui` tooltips, resize splitters, and popups to composite cleanly over the 3D CAD pass on both native desktop and WebAssembly.

## Build

### Step 1 · `crates/ui-egui/Cargo.toml`, `src/lib.rs`, and `src/state.rs`

Create the `L6` UI crate manifest, module exports, and `serde` `UiState`:

```toml
--8<-- "laika_viewer/crates/ui-egui/Cargo.toml"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/lib.rs"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/state.rs"
```

### Step 2 · `crates/ui-egui/src/theme.rs`

Type `crates/ui-egui/src/theme.rs` mapping `ThemeTokens` directly onto `egui::Style` and `egui::Visuals` with zero hard-coded literals.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/theme.rs"
```

### Step 3 · `crates/ui-egui/src/viewport.rs`

Type `crates/ui-egui/src/viewport.rs` for offscreen `SceneGpu` rendering, cursor-pinned wheel zoom, right-drag orbit, middle-drag pan, slab ray picking, and live 3D Gumball handle dragging.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport.rs"
```

### Step 4 · `crates/ui-egui/src/workbench.rs`

Type `crates/ui-egui/src/workbench.rs` implementing `eframe::App::ui` with `Panel::{top, bottom, left, right}` and `CentralPanel`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/workbench.rs"
```

## Run and observe

Check `laika-viewer-ui-egui` on both native Linux and `wasm32-unknown-unknown`:

```sh
cargo clippy -p laika-viewer-ui-egui --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-ui-egui
cargo check -p laika-viewer-ui-egui --target wasm32-unknown-unknown
```

`ui_state_round_trips_through_serde_json` passes and `wasm32-unknown-unknown` compiles the entire `egui` + `wgpu` workbench cleanly.

## Predict and try

Predict how many undo snapshots are pushed onto `Document::undo_stack` when you drag the Gumball `+Z` arrow across `45` consecutive mouse-move frames. Because `ViewportTarget` sets `self.undo_recorded_for_drag = true` on the first drag motion and resets it on `response.drag_stopped()`, the entire smooth multi-frame drag records **1** undo snapshot, so a single `Ctrl+Z` returns the beam to its pre-drag pose.

## Question and answer

**Why does `ViewportTarget` render into its own `Rgba8Unorm` + `Depth32Float` offscreen target instead of issuing 3D draw calls inside `egui`'s main window render pass?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Compare `egui`'s 2D UI pass requirements (no depth buffer by default, swapchain-dependent `Bgra8Unorm` vs `Rgba8Unorm` format) against our 3D CAD pass (`Depth32Float` cleared to `0.0` with `CompareFunction::GreaterEqual`).

    **The answer:** Owning a dedicated `(Rgba8Unorm, Depth32Float)` viewport texture decouples Reverse-Z depth clearing (`0.0`) and pipeline formats (`Rgba8Unorm`) from OS/browser swapchain quirks, guaranteeing bit-identical pipeline setup across headless CLI PNGs, Linux Vulkan, macOS Metal, Windows DX12, and Chrome WebGPU.

## Validation

Verified via `cargo clippy -p laika-viewer-ui-egui -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-ui-egui` (`1/1` passed), `cargo check -p laika-viewer-ui-egui --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 09`).

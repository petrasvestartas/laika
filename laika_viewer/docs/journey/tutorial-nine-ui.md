# Tutorial 9 · Data-driven egui workbench and Reverse-Z offscreen viewport

## Goal

Create the `L6` `laika-viewer-ui-egui` crate (`state`, `theme`, `viewport`, and `workbench`) implementing a thin `eframe::App` styled strictly from `ThemeTokens`, with `serde` `UiState` and an offscreen `Rgba8Unorm` + `Depth32Float` 3D CAD viewport.

![Showcase pavilion rendered into ViewportTarget with cross-lapped timber Elements, selected beam highlight, and live 3D Gumball](../screenshots/tutorials/t09.png)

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

Add `egui`, `egui-wgpu`, `eframe`, and `laika-viewer-ui-egui` (`L6`—the first crate permitted by `AGENTS.md` to depend on UI crates) to root `Cargo.toml` and re-export `ui` in `src/lib.rs`:

```toml
# In root Cargo.toml:
# 1) Append "crates/ui-egui" to [workspace].members
# 2) Append to [workspace.dependencies]:
laika-viewer-ui-egui = { path = "crates/ui-egui" }
egui = { version = "=0.34.3", default-features = false }
egui-wgpu = { version = "=0.34.3", default-features = false }
eframe = { version = "=0.34.3", default-features = false, features = ["default_fonts", "wgpu"] }

# 3) In [dependencies]:
laika-viewer-ui-egui.workspace = true
```

```rust
// Root src/lib.rs at Stage 09:
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
pub use laika_viewer_ui_egui as ui;
```

## Core code walkthrough

### Offscreen Reverse-Z texture target registered in `egui_wgpu` (`crates/ui-egui/src/viewport.rs:29:156`)

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport.rs:29:156"
```

Whenever the central `egui` panel changes pixel dimensions `[pw, ph]`, `ViewportTarget::draw` reallocates `color_tex` (`Rgba8Unorm`) and `depth_tex` (`Depth32Float`) and updates `self.texture_id` in place via `update_egui_texture_from_wgpu_texture`, allowing `egui` tooltips, resize splitters, and popups to composite cleanly over the 3D CAD pass on both native desktop and WebAssembly.

## Build

### Step 1 · `crates/ui-egui/Cargo.toml`

- **What you're building:** `L6` UI manifest pinning `egui`, `egui-wgpu`, and `eframe` (`=0.34.3`) alongside `wgpu 29` and `L0..L5` crates.
- **Key invariant:** Keep `default-features = false` on `eframe` (`features = ["default_fonts", "wgpu"]`) so `crates/ui-egui` compiles cleanly for *both* native desktop and `wasm32-unknown-unknown` (`wayland`/`x11` are enabled only in `apps/laika-viewer`).
- **Watch out for:** Matching `egui-wgpu 0.34.3` with `wgpu 29.0` lets `ViewportTarget` borrow the exact `wgpu::Device` and `wgpu::Queue` inside `cc.wgpu_render_state`.

```toml
--8<-- "laika_viewer/crates/ui-egui/Cargo.toml"
```

### Step 2 · `crates/ui-egui/src/lib.rs`

- **What you're building:** Public exports for `UiState`, `apply_theme_tokens`, `ViewportTarget`, and `LaikaWorkbench`.
- **Key invariant:** `LaikaWorkbench` implements `eframe::App`, making desktop (`eframe::run_native`) and browser (`eframe::WebRunner`) shells 50-line one-liners.
- **Watch out for:** Keep `UiState` re-exported at the crate root so `laika_viewer` WASM and `mcp` serialize it directly.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/lib.rs"
```

### Step 3 · `crates/ui-egui/src/state.rs`

- **What you're building:** Pure `#[derive(Serialize, Deserialize)]` `UiState` struct (`show_layers_panel`, `show_properties_panel`, `show_command_dock`, `gizmo_enabled`, `command_input`, bounded `64`-entry `command_log`, and `frame_index`).
- **Key invariant:** `AGENTS.md` mandates that `UiState` hold zero geometry or unserializable GPU handles so automated tests and MCP resources (`laika://ui/state`) can inspect the entire workbench state as JSON.
- **Watch out for:** `push_log` caps `command_log` at `64` lines so long interactive sessions never leak memory.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/state.rs"
```

### Step 4 · `crates/ui-egui/src/theme.rs`

- **What you're building:** `apply_theme_tokens(ctx, &ThemeTokens)` mapping our `L0` Wood-light tokens onto `egui::Visuals` and `egui::Style`.
- **Key invariant:** Zero hard-coded `Color32::from_rgb(...)` calls—every panel background, border hairline, corner radius, and selection stroke comes from `ThemeTokens`.
- **Watch out for:** Call `apply_theme_tokens` once in `LaikaWorkbench::new` so every native and web frame inherits crisp `1 px` architectural rules.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/theme.rs"
```

### Step 5 · `crates/ui-egui/src/viewport.rs`

- **What you're building:** `ViewportTarget` managing offscreen `SceneGpu` rendering, cursor-pinned scroll zoom, right-drag turntable orbit, middle-drag pan, slab ray picking, and live 3D Gumball axis dragging.
- **Key invariant:** `undo_recorded_for_drag` snapshots `Document::snapshot_for_undo()` once on the first mouse-move delta of a Gumball drag and resets on `drag_stopped()`, collapsing a 60-frame drag into **1** clean undo step!
- **Watch out for:** Multiply `rect.width()` and `rect.height()` by `ui.ctx().pixels_per_point()` so HiDPI Retina / 4K monitors render at full native physical resolution.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport.rs"
```

### Step 6 · `crates/ui-egui/src/workbench.rs`

- **What you're building:** `LaikaWorkbench` (`eframe::App::ui`) laying out the Top Toolbar, Left Layers & Scene Tree panel, Right Properties & Quick Primitives panel, Bottom Command Dock (with fuzzy `matching_commands` pills), and Central 3D Viewport.
- **Key invariant:** Every button and keyboard shortcut (`Ctrl+Z` -> `doc.undo`, `Ctrl+Y` -> `doc.redo`, `F` -> `view.fit`, `Delete` -> `transform.delete`) routes through `laika_viewer_engine`.
- **Watch out for:** Use `egui` `0.34`'s `egui::Panel::{top, bottom, left, right}` API and guard keyboard shortcuts behind `!ctx.wants_keyboard_input()` so typing inside the Command Dock never triggers hotkeys!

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

Run the `UiState` serialization test and predict what happens if you push `100` log entries via `state.push_log(...)`:

```sh
cargo xtest -p laika-viewer-ui-egui -- ui_state_round_trips --nocapture
```

`state.command_log.len()` stays bounded at exactly `64` (`MAX_LOG_LINES`), dropping the oldest `36` entries FIFO while preserving the latest `64` in `serde_json::to_string(&state)`.

## Question and answer

**Why does `ViewportTarget` render into its own `Rgba8Unorm` + `Depth32Float` offscreen target instead of issuing 3D draw calls inside `egui`'s main window render pass?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Compare `egui`'s 2D UI pass requirements (no depth buffer by default, swapchain-dependent `Bgra8Unorm` vs `Rgba8Unorm` format) against our 3D CAD pass (`Depth32Float` cleared to `0.0` with `CompareFunction::GreaterEqual`).

    **The answer:** Owning a dedicated `(Rgba8Unorm, Depth32Float)` viewport texture decouples Reverse-Z depth clearing (`0.0`) and pipeline formats (`Rgba8Unorm`) from OS/browser swapchain quirks, guaranteeing bit-identical pipeline setup across headless CLI PNGs, Linux Vulkan, macOS Metal, Windows DX12, and Chrome WebGPU.

## Validation

Verified via `cargo clippy -p laika-viewer-ui-egui -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-ui-egui` (`1/1` passed), `cargo check -p laika-viewer-ui-egui --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 09`).

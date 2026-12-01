# Tutorial 9 · Data-driven egui workbench and live desktop 3D window

## Goal

Build the `L6` `laika-viewer-ui-egui` crate (`state`, `theme`, `picking`, `viewport`, `panels`, and `workbench`) together with the native `apps/laika-viewer` desktop binary so you can **open, orbit, pan, zoom, drag the 3D Gumball, and run `<area>.<thing>` commands in a live interactive 3D window right now**!

![Showcase pavilion rendered into ViewportTarget with cross-lapped timber Elements, selected beam highlight, and live 3D Gumball](../screenshots/tutorials/t09.png)

## How it works

`UiState` holds only pure serializable view state (panel visibility, command-dock draft, log lines, active Gumball handle, and frame counter). Instead of relying on window swapchain depth state—which differs across backends and clears to forward `1.0`—`ViewportTarget` allocates its own `(Rgba8Unorm, Depth32Float)` texture pair resized to the central panel, clears `Depth32Float` to `0.0` for Infinite Reverse-Z, encodes `SceneGpu::draw_into_pass`, and registers the colour view with `egui_wgpu::Renderer::register_native_texture`. Every toolbar button, layer checkbox, and Command Dock submission in `panels.rs` delegates to `laika_viewer_engine::run_by_id` or `run_command_line`, while `apps/laika-viewer` launches the finished `LaikaWorkbench` on native `wgpu` in `80` lines!

![Serializable UiState, offscreen Rgba8Unorm + Depth32Float egui texture registration, and command-driven panels](../screenshots/tutorials/explain-09-ui.png)

## Prerequisites and owned files

Requires [Tutorial 5](tutorial-five-picking.md) and [Tutorial 8](tutorial-eight-commands.md). Owns **11 files** across `crates/ui-egui/` and `apps/laika-viewer/` (every file `<= 280` lines):

1. `crates/ui-egui/Cargo.toml`
2. `crates/ui-egui/src/lib.rs`
3. `crates/ui-egui/src/state.rs`
4. `crates/ui-egui/src/theme.rs`
5. `crates/ui-egui/src/number_box.rs`
6. `crates/ui-egui/src/picking.rs`
7. `crates/ui-egui/src/viewport.rs`
8. `crates/ui-egui/src/panels.rs`
9. `crates/ui-egui/src/workbench.rs`
10. `apps/laika-viewer/Cargo.toml`
11. `apps/laika-viewer/src/main.rs`

### Append-only checkpoint slice (`Stage 09`)

Append `"crates/ui-egui"` and `"apps/laika-viewer"` (`L6` + desktop app—the first crates permitted by `AGENTS.md` to depend on `egui`/`eframe`) to root `Cargo.toml` and append `pub use laika_viewer_ui_egui as ui;` to `src/lib.rs`:

```toml
# Append to [workspace].members in Cargo.toml:
    "crates/ui-egui",
    "apps/laika-viewer",

# Append to [workspace.dependencies]:
laika-viewer-ui-egui = { path = "crates/ui-egui" }
egui = { version = "=0.34.3", default-features = false }
egui-wgpu = { version = "=0.34.3", default-features = false }
eframe = { version = "=0.34.3", default-features = false, features = ["default_fonts", "wgpu"] }

# Append to [dependencies]:
laika-viewer-ui-egui.workspace = true
```

```rust
// Append to src/lib.rs:
pub use laika_viewer_ui_egui as ui;
```

## Core code walkthrough

### Offscreen Reverse-Z + `SsaoPass` + `4x MSAA` Gumball target (`crates/ui-egui/src/viewport.rs:30:130`)

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport.rs:30:130"
```

Whenever the central `egui` panel changes pixel dimensions `[pw, ph]`, `ViewportTarget::draw` reallocates `color_tex` (`Rgba8Unorm`) and `depth_tex` (`Depth32Float`) and updates `self.texture_id` in place via `update_egui_texture_from_wgpu_texture`, encoding `draw_base_pass`, `SsaoPass`, `draw_overlay_pass`, and `draw_gizmo_pass` before rendering any active floating `number_box` over the viewport.

### 80-line native `eframe::run_native` launcher (`apps/laika-viewer/src/main.rs:20:51`)

```rust
--8<-- "laika_viewer/apps/laika-viewer/src/main.rs:20:51"
```

Notice how `desktop::run()` contains zero custom UI or shader code—it constructs a `Document`, loads an optional CLI file (`.laika`, `.pb`, `.json`, `.obj`, `.xyz`) or invokes `doc.demo_scene`, and hands `doc` directly to `LaikaWorkbench::new`.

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

- **What you're building:** Pure `#[derive(Serialize, Deserialize)]` `UiState` struct (`show_layers_panel`, `show_inspector_panel`, `show_command_dock`, `show_gizmo`, `command_input`, bounded `64`-entry `command_log`, and `frames_rendered`).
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

### Step 5 · `crates/ui-egui/src/number_box.rs`

- **What you're building:** `GizmoDragSession` (`begin`, `update`, `cancel`) for 1-undo-per-drag and `Esc` cancel restoration, plus floating `GizmoNumberBox` (`show_number_box`, `Move X (mm): [____]`, `Enter` commits, `Esc` closes).
- **Key invariant:** Drag updates apply `GizmoDrag::solve` against pre-drag entity `Xform` placements and call `snapshot_for_undo` at most once per gesture, while `Esc` restores the pre-drag state via `cancel_last_undo` without touching `redo_stack`.
- **Watch out for:** Clamp the floating `egui::Area` inside `viewport_rect` so clicking handles near screen edges never clips the input field!

```rust
--8<-- "laika_viewer/crates/ui-egui/src/number_box.rs"
```

### Step 6 · `crates/ui-egui/src/picking.rs`

- **What you're building:** `pointer_ray`, `compute_selection_gizmo`, exact Möller–Trumbore `ScenePacket` triangle/curve/point picker (`ray_pick_packet`), and `(Rgba8Unorm, Depth32Float)` target allocation (`alloc_targets`).
- **Key invariant:** `ray_pick_packet` skips hidden layers (`FLAG_HIDDEN`), tests exact world triangles and segments rather than coarse AABBs (so clicking through the cylindrical bore of `BRep::create_block_with_hole` passes cleanly through!), and enforces `section_plane` half-space parity on both desktop and WebAssembly.
- **Watch out for:** Scale `tol_mm` proportionally to `camera.ortho_half_height_mm() / viewport_height_px` (`9 px` screen tolerance) so thin NURBS curves remain effortless to click at any zoom scale.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/picking.rs"
```

### Step 7 · `crates/ui-egui/src/viewport.rs`

- **What you're building:** `ViewportTarget` managing offscreen `SceneGpu` + `4x MSAA` 3D Gumball rendering, pointer hover highlighting (`hovered_gizmo_handle`), 13-handle drags, `Esc` drag cancellation, click-to-type `number_box`, orbit/pan/zoom, and click selection.
- **Key invariant:** Passing `ppp = ui.ctx().pixels_per_point()` to `scene_gpu.set_pixels_per_point(ppp)` keeps the `90 CSS px` 3D Gumball mesh aligned `1:1` with `hit_handle` rays at every HiDPI scale!
- **Watch out for:** Suppress click-picking and hover hit-testing when the pointer is over `last_nb_rect` so interacting with the floating number box never deselects the active object.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport.rs"
```

### Step 8 · `crates/ui-egui/src/panels.rs`

- **What you're building:** `top_toolbar` (with highlighted `Persp`/`Ortho`, display-mode, and `Gumball`), `left_layers_panel`, `right_inspector_panel` (primitives, `XY`/`XZ`/`YZ` `CPlane`, and `World`/`Object`/`CPlane`/`Reset` Gumball alignment toggles), and `bottom_command_dock`.
- **Key invariant:** Every UI button (`Demo Scene`, `Arctic`, `World`, `Object`, `CPlane`, `Volume`) invokes `self.invoke("<area>.<thing>", json!(...))`—zero duplicated CAD logic in widgets!
- **Watch out for:** Keep focus inside the Command Dock `TextEdit` (`resp.request_focus()`) when pressing `Enter` so users can type rapid command sequences hands-free.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/panels.rs"
```

### Step 9 · `crates/ui-egui/src/workbench.rs`

- **What you're building:** `LaikaWorkbench` (`eframe::App::ui`) orchestrating keyboard shortcuts (`Ctrl+Z`, `Ctrl+Y`, `F`, `Delete`, `Ctrl+A`), side panels, and the central 3D viewport.
- **Key invariant:** Guard keyboard shortcuts behind `!ui.ctx().egui_wants_keyboard_input()` so typing `f` inside the Command Dock never triggers `view.fit`.
- **Watch out for:** Implement `#[cfg(target_arch = "wasm32")] fn as_any_mut` so `eframe::WebRunner::app_mut::<LaikaWorkbench>()` can drive live commands in Tutorial 12!

```rust
--8<-- "laika_viewer/crates/ui-egui/src/workbench.rs"
```

### Step 10 · `apps/laika-viewer/Cargo.toml`

- **What you're building:** Native desktop binary manifest enabling `eframe`'s `wayland` and `x11` display backends on non-`wasm32` targets.
- **Key invariant:** Keeping `wayland`/`x11` confined to `apps/laika-viewer` prevents Linux windowing crates from breaking `wasm32` builds of `crates/ui-egui`.
- **Watch out for:** Inherit `[lints] workspace = true`.

```toml
--8<-- "laika_viewer/apps/laika-viewer/Cargo.toml"
```

### Step 11 · `apps/laika-viewer/src/main.rs`

- **What you're building:** `80`-line native desktop entry point opening `.laika`, `.pb`, `.json`, `.obj`, or `.xyz` files into `LaikaWorkbench`.
- **Key invariant:** Includes a `#[cfg(target_arch = "wasm32")] fn main() {}` stub so `cargo check --workspace --target wasm32-unknown-unknown` succeeds across the whole workspace without `--exclude` flags.
- **Watch out for:** Return `std::process::ExitCode::FAILURE` with a clean `stderr` diagnostic on unreadable/corrupt CLI files instead of panicking.

```rust
--8<-- "laika_viewer/apps/laika-viewer/src/main.rs"
```

## Run and observe

Lint, run the `UiState` test, verify `wasm32`, and **launch your live interactive 3D desktop CAD window**:

```sh
cargo clippy -p laika-viewer-ui-egui -p laika-viewer --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-ui-egui
cargo check -p laika-viewer-ui-egui -p laika-viewer --target wasm32-unknown-unknown

# Open the interactive 3D CAD window (on a machine with X11/Wayland/macOS/Windows):
cargo run -p laika-viewer --target x86_64-unknown-linux-gnu
```

Right-drag to orbit the pavilion, scroll anywhere off-center to verify cursor-pinned zoom, drag the RGB Gumball arrows on the selected `PrimaryBeam`, press `G` or type **`arctic`** into `Command >` to toggle real-time GTAO & ground-contact shadows over the finite Rhino3D `CPlane` grid, and try `shadows`, `opacity 0.5`, `bbox`, `hide`/`show`, or `solid.block_with_hole 0,0,920 220 220 60 65`!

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

Verified via `cargo clippy -p laika-viewer-ui-egui -p laika-viewer -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-ui-egui` (`2/2` passed), `cargo check -p laika-viewer-ui-egui -p laika-viewer --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 09`).

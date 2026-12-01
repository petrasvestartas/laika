# Tutorial 9 · Minimal Session Viewer egui interface, Command Dock, and Layers panel

## Goal

Build the `L6` `laika-viewer-ui-egui` crate (`state`, `fonts`, `theme`, `completion`, `command_dock`, `dock_popup`, `layer_widgets`, `layer_actions`, `layers_panel`, `keys`, `picking`, `viewport`, and `workbench`) together with the native `apps/laika-viewer` desktop binary—restoring the clean, minimal Session Viewer interface: full-window 3D canvas, bundled `Noto Sans` typography, thin white bottom `Command:` dock with floating completions and option chips, Rhino-style type-anywhere keyboard handoff, and an on-demand hierarchical right-side `Layers` panel!

![Showcase pavilion rendered into ViewportTarget with cross-lapped timber Elements, selected beam highlight, and live 3D Gumball](../screenshots/tutorials/t09.png)

## How it works

`UiState` holds only pure serializable view state (`show_layers_panel = false` at startup, `show_command_dock = true`, `command_expanded`, `command_input`, `last_command`, `status_line`, bounded `64`-entry `history`, active Gumball handle, and frame counter). `fonts.rs` embeds `NotoSans-Regular.subset.ttf` and `NotoSansSymbols*.subset.ttf` via `include_bytes!`, while `theme.rs` applies crisp white paper `ThemeTokens` (`#ffffff` dock, `1 px` `#d2d2d2` hairlines, `#c8def5` completion highlight). At startup, only the full-window 3D `ViewportTarget` and the thin `32 px` bottom `Command:` dock are shown; typing any printable command letter directly on the focused canvas hands focus to `Command:` on the very first keystroke and opens the floating completion popup above the dock, while running `Layers` / `Layers On` / `Layers All` opens the hierarchical right-side `Layers` tree with independent parent/child lamps, padlocks, 9-swatch + RGB colour popups, inline rename, context menus, and expandable child object rows.

![Serializable UiState, offscreen Rgba8Unorm + Depth32Float egui texture registration, and command-driven panels](../screenshots/tutorials/explain-09-ui.png)

## Prerequisites and owned files

Requires [Tutorial 5](tutorial-five-picking.md) and [Tutorial 8](tutorial-eight-commands.md). Owns **30 files** across `crates/ui-egui/` and `apps/laika-viewer/` (every file `<= 280` lines):

1. `crates/ui-egui/Cargo.toml`
2. `crates/ui-egui/src/lib.rs`
3. `crates/ui-egui/src/state.rs`
4. `crates/ui-egui/src/fonts.rs`
5. `crates/ui-egui/src/theme.rs`
6. `crates/ui-egui/src/completion.rs`
7. `crates/ui-egui/src/command_dock.rs`
8. `crates/ui-egui/src/dock_popup.rs`
9. `crates/ui-egui/src/layer_widgets.rs`
10. `crates/ui-egui/src/layer_actions.rs`
11. `crates/ui-egui/src/layer_graph.rs`
12. `crates/ui-egui/src/layers_panel.rs`
13. `crates/ui-egui/src/keys.rs`
14. `crates/ui-egui/src/picking.rs`
15. `crates/ui-egui/src/number_box.rs`
16. `crates/ui-egui/src/controls.rs`
17. `crates/ui-egui/src/box_select.rs`
18. `crates/ui-egui/src/lasso.rs`
19. `crates/ui-egui/src/hover.rs`
20. `crates/ui-egui/src/object_drag.rs`
21. `crates/ui-egui/src/touch.rs`
22. `crates/ui-egui/src/viewport_input.rs`
23. `crates/ui-egui/src/stage_ext.rs`
24. `crates/ui-egui/src/web_io.rs`
25. `crates/ui-egui/src/web_capture.rs`
26. `crates/ui-egui/src/viewport.rs`
27. `crates/ui-egui/src/workbench.rs`
28. `crates/ui-egui/src/tests_select_drag.rs`
29. `apps/laika-viewer/Cargo.toml`
30. `apps/laika-viewer/src/main.rs`

### Append-only checkpoint slice (`Stage 09`)

Append `"crates/ui-egui"` and `"apps/laika-viewer"` (`L6` + desktop app—the first crates permitted by `AGENTS.md` to depend on `egui`/`eframe`) plus `egui`/`eframe` and the `wasm32` file/clipboard web bindings to root `Cargo.toml`, and append `pub use laika_viewer_ui_egui as ui;` to `src/lib.rs`:

```toml
# Append to [workspace].members in Cargo.toml:
    "crates/ui-egui",
    "apps/laika-viewer",

# Append to [workspace.dependencies]:
laika-viewer-ui-egui = { path = "crates/ui-egui" }
egui = { version = "=0.34.3", default-features = false }
egui-wgpu = { version = "=0.34.3", default-features = false }
eframe = { version = "=0.34.3", default-features = false, features = ["default_fonts", "wgpu"] }
js-sys = "0.3"
wasm-bindgen = "0.2"
wasm-bindgen-futures = "0.4"
web-sys = { version = "0.3", features = [
    "Blob",
    "Document",
    "Element",
    "Event",
    "EventTarget",
    "File",
    "FileList",
    "Headers",
    "HtmlAnchorElement",
    "HtmlCanvasElement",
    "HtmlElement",
    "HtmlInputElement",
    "Location",
    "MessageEvent",
    "Node",
    "Request",
    "RequestCache",
    "RequestInit",
    "Response",
    "Url",
    "UrlSearchParams",
    "Window",
    "console",
] }

# Append to [dependencies]:
laika-viewer-ui-egui.workspace = true
```

```rust
// Append to src/lib.rs:
pub use laika_viewer_ui_egui as ui;
```

## Core code walkthrough

### Dirty-cached offscreen Reverse-Z + `SsaoPass` viewport (`crates/ui-egui/src/viewport.rs:93:155`)

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport.rs:93:155"
```

`ViewportTarget::draw` hashes camera pose, `doc.revision`, `doc.geom_revision`, `[pw, ph]`, `RenderOptions`, and active Gumball state into `frame_signature`: stationary viewports submit **`0` GPU passes**, pure `Xform` drags refresh `ScenePacket` in `O(records)` without re-tessellating solids, and `AsyncPicker::has_pending()` triggers a single pick encode on click while scheduling `12 ms` repaint checks until `map_async` resolves.

### Compact native `eframe::run_native` launcher (`apps/laika-viewer/src/main.rs:19:56`)

```rust
--8<-- "laika_viewer/apps/laika-viewer/src/main.rs:19:56"
```

## Build

### Step 1 · `crates/ui-egui/Cargo.toml`

- **What you're building:** `L6` UI manifest pinning `egui`, `egui-wgpu`, and `eframe` (`=0.34.3`) alongside `wgpu 29` and `L0..L5` crates.
- **Key invariant:** Keep `default-features = false` on `eframe` (`features = ["default_fonts", "wgpu"]`) so `crates/ui-egui` compiles cleanly for *both* native desktop and `wasm32-unknown-unknown`.
- **Watch out for:** Matching `egui-wgpu 0.34.3` with `wgpu 29.0` lets `ViewportTarget` borrow the exact `wgpu::Device` and `wgpu::Queue` inside `cc.wgpu_render_state`.

```toml
--8<-- "laika_viewer/crates/ui-egui/Cargo.toml"
```

### Step 2 · `crates/ui-egui/src/lib.rs`

- **What you're building:** Public exports for `UiState`, `install_fonts`, `apply_theme_tokens`, `ViewportTarget`, and `LaikaWorkbench`.
- **Key invariant:** `LaikaWorkbench` implements `eframe::App`, making desktop (`eframe::run_native`) and browser (`eframe::WebRunner`) shells 50-line one-liners.
- **Watch out for:** Keep `UiState` re-exported at the crate root so `laika_viewer` WASM and `mcp` serialize it directly.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/lib.rs"
```

### Step 3 · `crates/ui-egui/src/state.rs`

- **What you're building:** Pure `#[derive(Serialize, Deserialize)]` `UiState` struct defaulting to a minimal full-window canvas (`show_toolbar = false`, `show_layers_panel = false`, `show_inspector_panel = false`, `show_command_dock = true`).
- **Key invariant:** `AGENTS.md` mandates that `UiState` hold zero geometry or GPU handles so automated tests and MCP resources (`laika://ui/state`) can inspect the workbench state as JSON.
- **Watch out for:** `push_log` and `record_command` cap `history` at `64` lines.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/state.rs"
```

### Step 4 · `crates/ui-egui/src/fonts.rs`

- **What you're building:** Bundled `NotoSans-Regular.subset.ttf` + `NotoSansSymbols*.subset.ttf` loader (`include_bytes!`) placing `Noto Sans` at index `0` of `Proportional` and `Monospace` font families.
- **Key invariant:** Zero runtime machine-font discovery—desktop and WebAssembly render identical `Noto Sans` metrics.
- **Watch out for:** Keep `eframe`'s built-in fallback faces at the tail of each family list so exotic user layer names never render `.notdef` boxes.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/fonts.rs"
```

### Step 5 · `crates/ui-egui/src/theme.rs`

- **What you're building:** `apply_theme_tokens(ctx, &ThemeTokens)` installing `Noto Sans` and configuring the minimal white Session Viewer `Visuals::light()` sheet.
- **Key invariant:** Every background, `1 px` `#d2d2d2` hairline, and `#c8def5` selection fill comes from `ThemeTokens`.
- **Watch out for:** Disable `vis.text_cursor.blink` so on-demand frames and headless screenshots paint a deterministic crisp caret.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/theme.rs"
```

### Step 6 · `crates/ui-egui/src/completion.rs`

- **What you're building:** Dual classic Session Viewer / Rhino3D (`Arctic`, `Layers`, `Box`, `Fit`, `Top`, `Wireframe`, `Opacity`, `Stage`, ...) and dotted `<area>.<thing>` completion vocabulary plus `active_option_chips` (`On` / `Off` / `All`).
- **Key invariant:** Trailing-space queries (`"Layers "`) switch the completion popup to the command's sub-options (`Layers On`, `Layers Off`, `Layers All`).
- **Watch out for:** Cap completion candidates at `16` items for instant layout.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/completion.rs"
```

### Step 7 · `crates/ui-egui/src/command_dock.rs`

- **What you're building:** Thin `32 px` crisp white bottom `Command:` dock (`#d2d2d2` top `1 px` rule, borderless `TextEdit`, clickable inline option chips, `Run`/`Esc`/`+` controls, and expandable scrollable history).
- **Key invariant:** Right margin `22 px` keeps the rightmost `+` button clear of the `20 px` `#viewer-docs` folded-corner triangle in `index.html`.
- **Watch out for:** When folded, `hint_text` displays the latest `status_line` feedback (`"Arctic Off"`, `"Layers On"`) or `"Type a command"` when empty.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/command_dock.rs"
```

### Step 8 · `crates/ui-egui/src/dock_popup.rs`

- **What you're building:** Floating `egui::Area` completion popup anchored `LEFT_BOTTOM` directly above the `Command:` prompt with `ArrowUp`/`ArrowDown`/`Tab`/`Enter` navigation.
- **Key invariant:** `Tab` completes the highlighted item and moves the `TextEdit` caret to the end of the inserted string.
- **Watch out for:** `Order::Foreground` ensures the completion popup floats cleanly above the 3D viewport texture.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/dock_popup.rs"
```

### Step 9 · `crates/ui-egui/src/layer_widgets.rs`

- **What you're building:** Vector-painted Session Viewer layer icons (`draw_expand_arrow`, `draw_lamp_icon`, `draw_lock_icon`) and `draw_color_swatch_popup` (3×3 9-swatch grid + `R`/`G`/`B` sliders + `"Original Clay"`).
- **Key invariant:** When a parent layer is hidden while a child layer's own `visible` lamp is `true`, `draw_lamp_icon` paints a translucent bulb so the user sees the child's preserved lamp state.
- **Watch out for:** Paint icons as resolution-independent `ui.painter()` shapes rather than platform emoji glyphs.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_widgets.rs"
```

### Step 10 · `crates/ui-egui/src/layer_actions.rs`

- **What you're building:** Right-click layer context menu (`Set Current`, `New Layer`, `New Sublayer`, `Rename`, `Duplicate Layer`, `Delete Layer`), expandable child `EntityRecord` object rows, and deferred `LayerAction` execution.
- **Key invariant:** Deferring mutations until after the `ScrollArea` closure finishes avoids borrowing `self.doc` mutably during tree traversal.
- **Watch out for:** Disable `Delete Layer` on `LayerId::DEFAULT` (`0`).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_actions.rs"
```

### Step 11 · `crates/ui-egui/src/layers_panel.rs`

- **What you're building:** Minimal Session Viewer right-side hierarchical `Layers` panel (`#f5f5f5` strip with only `–`/`+` at top-left, checkmark `✓` / bulb / lock / swatch rows, full-width bright yellow selection highlight, and collapsible `Graph · N edges` table).
- **Key invariant:** Hidden by default (`show_layers_panel = false`) and opened on demand via `layer` / `Layers` / `Layers On` / `Layers All`; ignores hidden Boolean cutters (`!r.visible`) when computing yellow group selection so clicking `quarter_0` highlights the row cleanly!
- **Watch out for:** Bumping `doc.display.layers_expand_all` (`Layers All`) unfolds every layer and child object list in one step.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layers_panel.rs"
```

### Step 12 · `crates/ui-egui/src/keys.rs`

- **What you're building:** Canvas keyboard shortcuts (`F` Fit, `A` Arctic, `H` Hide, `S` Show, `Delete`/`Backspace` Delete, `Esc` clear, `Enter` repeat `last_command`, `Ctrl/Cmd+Z` Undo, `Ctrl+Y`/`Ctrl+Shift+Z` Redo, `Ctrl/Cmd+A` Select All) plus Rhino-style type-anywhere handoff to `Command:`.
- **Key invariant:** Calling `ui.memory_mut(|m| m.request_focus(cmd_id))` *before* `show_bottom_command_dock` runs in the same frame lets `egui::TextEdit` consume the very first typed character cleanly.
- **Watch out for:** Keep `F`, `A`, `H`, and `S` as instant canvas shortcuts when `command_input` is empty.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/keys.rs"
```

### Step 13 · `crates/ui-egui/src/picking.rs`

- **What you're building:** `pointer_ray`, `compute_selection_gizmo` (`active_gizmo_with_packet`), AABB-culled Möller–Trumbore `ScenePacket` triangle/curve/point picker (`ray_pick_packet` + `ray_hits_aabb`), and `(Rgba8Unorm, Depth32Float)` target allocation (`alloc_targets`).
- **Key invariant:** `ray_hits_aabb` culls non-intersected `InstanceRow`s in `9` multiplies before testing triangles, keeping ray picks instant even on `654`-object timber assemblies.
- **Watch out for:** Scale `tol_mm` proportionally to `camera.ortho_half_height_mm() / viewport_height_px` (`9 px` screen tolerance).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/picking.rs"
```

### Step 14 · `crates/ui-egui/src/viewport.rs`

- **What you're building:** `ViewportTarget` managing dirty-cached `SceneGpu` + half-res `SsaoPass` rendering, cursor-pinned scroll zoom, right-drag turntable orbit, middle-drag pan, click selection, and live `80 fps` multi-element Gumball & `CPlane` dragging.
- **Key invariant:** Stationary viewports hit the `frame_signature` cache (`0` GPU passes when idle), while active drags update `SceneGpu` in place without re-tessellating solids.
- **Watch out for:** Multiply `avail.x` and `avail.y` by `ui.ctx().pixels_per_point()` so HiDPI displays render at full physical resolution.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport.rs"
```

### Step 15 · `crates/ui-egui/src/workbench.rs`

- **What you're building:** `LaikaWorkbench` (`eframe::App::ui`) synchronizing `doc.display.layers_panel` with `ui_state.show_layers_panel` and orchestrating `keys`, `command_dock`, `layers_panel`, and the full-window `CentralPanel`.
- **Key invariant:** Zero top toolbar, zero left panel, and zero right inspector clutter—only the 3D canvas, thin bottom `Command:` dock, and optional `Layers` panel!
- **Watch out for:** Implement `#[cfg(target_arch = "wasm32")] fn as_any_mut` so `eframe::WebRunner::app_mut::<LaikaWorkbench>()` can drive live commands in Tutorial 12.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/workbench.rs"
```

### Step 16 · `apps/laika-viewer/Cargo.toml`

- **What you're building:** Native desktop binary manifest enabling `eframe`'s `wayland` and `x11` display backends on non-`wasm32` targets.
- **Key invariant:** Keeping `wayland`/`x11` confined to `apps/laika-viewer` prevents Linux windowing crates from breaking `wasm32` builds of `crates/ui-egui`.
- **Watch out for:** Inherit `[lints] workspace = true`.

```toml
--8<-- "laika_viewer/apps/laika-viewer/Cargo.toml"
```

### Step 17 · `apps/laika-viewer/src/main.rs`

- **What you're building:** `80`-line native desktop entry point opening `.laika`, `.pb`, `.json`, `.obj`, or `.xyz` files into `LaikaWorkbench`.
- **Key invariant:** Includes a `#[cfg(target_arch = "wasm32")] fn main() {}` stub so `cargo check --workspace --target wasm32-unknown-unknown` succeeds across the whole workspace.
- **Watch out for:** Return `std::process::ExitCode::FAILURE` with a clean `stderr` diagnostic on unreadable CLI files instead of panicking.

```rust
--8<-- "laika_viewer/apps/laika-viewer/src/main.rs"
```

### Step 18 · `crates/ui-egui/src/layer_graph.rs`

- **What you're building:** Collapsible `Graph · N edges` two-column (`From` / `To`) table at the foot of the `Layers` panel plus `apply_layer_action` (`Change Object Layer`, `Copy Object Layer`, per-layer & per-object `Faces`/`Edges` swatch updates).
- **Key invariant:** Clicking a graph edge row selects both connected endpoint entities in `Document`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_graph.rs"
```

### Step 19 · `crates/ui-egui/src/number_box.rs`

- **What you're building:** `GizmoDragSession` (13-handle translate, planar translate, rotate with `Shift` `15°` snap, 1D scale, and uniform scale) plus the floating typed `GizmoNumberBox` when clicking a Gumball handle without dragging.
- **Key invariant:** Records **one** undo snapshot for an entire drag and rolls back cleanly via `cancel_last_undo()` if `Escape` is pressed mid-drag!

```rust
--8<-- "laika_viewer/crates/ui-egui/src/number_box.rs"
```

### Step 20 · `crates/ui-egui/src/controls.rs`

- **What you're building:** `effective_pick_filter` (`Ctrl` edge, `Ctrl+Shift` face, `F10` control points), `apply_click_pick`, `apply_selection_set`, and `paint_control_net` (`7×7 px` NURBS/polyline CV grips).
- **Key invariant:** Projects control-polygon cages with camera-anchored `f64` rebasing so grips stay locked onto curves at large world coordinates.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/controls.rs"
```

### Step 21 · `crates/ui-egui/src/box_select.rs`

- **What you're building:** `BoxSelectState` implementing Rhino3D / Session Viewer left-to-right **Window** (solid blue border, all vertices inside) and right-to-left **Crossing** (dashed border, Liang–Barsky segment/triangle clip) selection.
- **Key invariant:** Respects active `section_plane` clipping and skips hidden or locked layers.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/box_select.rs"
```

### Step 22 · `crates/ui-egui/src/lasso.rs`

- **What you're building:** `LassoState` (`Select Lasso` freehand polygon selection with even-odd ray-casting containment) and `paint_sub_target_edge` sub-object highlight.
- **Key invariant:** Thins incoming pointer samples (`>= 3 px` step, capped at `2,048` vertices) for bounded memory and instant closure on release.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/lasso.rs"
```

### Step 23 · `crates/ui-egui/src/hover.rs`

- **What you're building:** `HoverState`, AABB slab test `ray_hits_aabb`, and manipulation-only `paint_osnap_badge` (`End`, `Mid`, `Center`, `Vertex`, `Near`, `Perp` HUD).
- **Key invariant:** `paint_osnap_badge` is never drawn on an idle cursor—it renders only when `ObjectDragState` is actively translating geometry or control points!

```rust
--8<-- "laika_viewer/crates/ui-egui/src/hover.rs"
```

### Step 24 · `crates/ui-egui/src/object_drag.rs`

- **What you're building:** `ObjectDragState` translating selected objects or `F10` control points directly across the active `CPlane` with live `OSnap` target locking (`collect_ray_nearest` with `ray_hits_aabb` culling).
- **Key invariant:** Commits **1** `UndoStack` entry on mouse release, leaves `UndoStack` untouched on zero-distance clicks, and activates `OSnap` solely while dragging.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/object_drag.rs"
```

### Step 25 · `crates/ui-egui/src/touch.rs`

- **What you're building:** Multi-touch viewport gesture recognizer (`1`-finger turntable orbit, `2`-finger pinch-zoom + pan, tap-to-pick, and double-tap `view.fit`).
- **Key invariant:** Tracks active touch IDs in a bounded set so tablet and mobile WebGPU sessions orbit and pinch-zoom smoothly.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/touch.rs"
```

### Step 26 · `crates/ui-egui/src/viewport_input.rs`

- **What you're building:** Unified `ViewportTarget::handle_input` priority chain: multi-touch -> `Esc` drag cancel -> 13-handle Gumball drag/click -> `Select Lasso` -> direct `CPlane`/CV drag -> Window/Crossing box select -> camera orbit/pan/zoom -> async `Rg32Uint` click selection (zero passive hover pre-selection!).
- **Key invariant:** Moving the cursor across the viewport never pre-highlights hovered objects or displays a cursor rectangle; selection happens strictly on click, Window/Crossing drag, Lasso, or `Layers` click.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport_input.rs"
```

### Step 27 · `crates/ui-egui/src/stage_ext.rs`

- **What you're building:** `StageIntegration` extension trait, `frame_signature` dirty-frame hasher, `sync_packet` (`O(records)` fast path via `refresh_packet_instances`), `ViewportTarget::draw_passive_rect`, `harvest_pick`, and fallback 3D `Text`/`View Names` labels.
- **Key invariant:** Keeps `crates/ui-egui` `100%` decoupled from peer `L6` crate `laika-viewer-stage` so `Stage 09` compiles standalone!

```rust
--8<-- "laika_viewer/crates/ui-egui/src/stage_ext.rs"
```

### Step 28 · `crates/ui-egui/src/web_io.rs`

- **What you're building:** Browser & desktop file I/O bridge (`poll_file_io`, drag-and-drop `HoveredFile`/`DroppedFile`, hidden `<input type="file">` picker, and Blob download triggers for `.laika` and `.obj`).
- **Key invariant:** Routes dropped or selected `.laika`, `.pb`, `.pb.gz`, `.json`, `.obj`, `.xyz`, and `.yaml` buffers through `laika_viewer_io` validation gates.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/web_io.rs"
```

### Step 29 · `crates/ui-egui/src/web_capture.rs`

- **What you're building:** Cross-platform `ViewportTarget` PNG screenshot encoder (`capture_viewport_png`) reading back the rendered `Rgba8Unorm` CAD target on both desktop and WebAssembly (`view.screenshot`).
- **Key invariant:** Uses `map_async` on `wasm32` to trigger an instant PNG browser download without blocking the event loop.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/web_capture.rs"
```

### Step 30 · `crates/ui-egui/src/tests_select_drag.rs`

- **What you're building:** Unit tests verifying Window vs Crossing Liang–Barsky selection and single-undo `CPlane` direct object dragging.
- **Key invariant:** Runs headlessly without requiring a GPU adapter.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/tests_select_drag.rs"
```

## Run and observe

Lint, run the `laika-viewer-ui-egui` unit suite, verify `wasm32`, and **launch your live minimal 3D desktop CAD window**:

```sh
cargo clippy -p laika-viewer-ui-egui -p laika-viewer --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-ui-egui
cargo check -p laika-viewer-ui-egui -p laika-viewer --target wasm32-unknown-unknown

# Open the interactive 3D CAD window (with the connected 654-object Wood C++ floor):
cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- assets/scenes/view_floor.yaml
```

Press `A` to toggle Arctic contact shadows, `F` to fit, or type `layer` + `Enter` directly on the canvas to open the right-side `Layers` panel and click `quarter_0` to drag an entire connected bay smoothly!

## Predict and try

Run the keyboard & type-anywhere handoff test:

```sh
cargo xtest -p laika-viewer-ui-egui -- canvas_shortcuts_and_type_anywhere --nocapture
```

Pressing `A` on the focused canvas toggles `DisplayStyle::Arctic` while keeping `command_input` empty, whereas typing `"L"` focuses `Command:` and populates `"L"` with `completion_visible == true` in the very same frame.

## Question and answer

**Why does `ViewportTarget` render into its own `Rgba8Unorm` + `Depth32Float` offscreen target instead of issuing 3D draw calls inside `egui`'s main window render pass?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Compare `egui`'s 2D UI pass requirements (no depth buffer by default, swapchain-dependent `Bgra8Unorm` vs `Rgba8Unorm` format) against our 3D CAD pass (`Depth32Float` cleared to `0.0` with `CompareFunction::GreaterEqual`).

    **The answer:** Owning a dedicated `(Rgba8Unorm, Depth32Float)` viewport texture decouples Reverse-Z depth clearing (`0.0`) and pipeline formats (`Rgba8Unorm`) from OS/browser swapchain quirks, guaranteeing bit-identical pipeline setup across headless CLI PNGs, Linux Vulkan, macOS Metal, Windows DX12, and Chrome WebGPU.

## Validation

Verified via `cargo clippy -p laika-viewer-ui-egui -p laika-viewer -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-ui-egui` (`5/5` passed), `cargo check -p laika-viewer-ui-egui -p laika-viewer --target wasm32-unknown-unknown`, and Chrome WebGPU visual verification.

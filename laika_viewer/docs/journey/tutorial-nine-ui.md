# Tutorial 9 · Interactive egui workbench, Command Dock, Layers tree and 3D gestures

## Goal

Build `laika-viewer-ui-egui` and `apps/laika-viewer` (`30` files), adding `LaikaWorkbench`, the `30 px` `Command:` dock, the hierarchical `Layers` tree, CPU/GPU picking, `OSnap` dragging, marquee and lasso selection, and the 13-handle 3D Gumball.

![Showcase pavilion rendered into ViewportTarget with cross-lapped timber Elements, selected beam highlight, and live 3D Gumball](../screenshots/tutorials/t09.png)

## How it works

`LaikaWorkbench` (`eframe::App`) separates serializable UI state from GPU and kernel resources so one crate drives the desktop binary (`apps/laika-viewer`), the WebGPU bundle ([Tutorial 13](tutorial-twelve-web.md)), and JSON inspection:

- **Serializable state and typography (`state.rs`, `fonts.rs`, `theme.rs`):** `UiState` stores `serde`-serializable panel flags, `command_input`, `64`-line `history`, and Gumball state; `fonts.rs` embeds `60 KB` of `Noto Sans` subsets and `theme.rs` applies `ThemeTokens`.
- **Minimal chrome and keyboard handoff (`completion.rs`, `keys.rs`, `command_dock.rs`, `dock_popup.rs`):** Only the 3D canvas and `30 px` `Command:` bar show at startup; typing any command character on the canvas focuses `Command:` on the same frame with ghost completion across `114` `COMMANDS`.
- **On-demand `Layers` tree (`layer_widgets.rs`, `layer_actions.rs`, `layer_graph.rs`, `layers_panel.rs`):** Running `layer` or `Layers` opens the right-side tree with visibility bulbs, padlocks, `Faces`/`Edges` swatches, deferred `Vec<LayerAction>` edits, and the `Graph · N edges` adjacency table.
- **Direct dragging and region selection (`picking.rs`, `controls.rs`, `hover.rs`, `object_drag.rs`, `box_select.rs`, `lasso.rs`):** Dragging uses CPU ray picking, a horizon-safe `slide_plane`, and 7-tier `OSnap`, while empty-canvas drags run `Window`/`Crossing` marquee or dyadic-decimated Jordan `Lasso` selection.
- **Cached GPU passes and touch Gumball (`number_box.rs`, `touch.rs`, `viewport_input.rs`, `stage_ext.rs`, `viewport.rs`):** `ViewportTarget` hashes view and scene state into a 64-bit `frame_signature` to skip idle GPU passes, submits 6 passes when dirty, and pairs `8 px` mouse and `18 px` touch Gumball hits with `GizmoNumberBox`.

## Prerequisites and owned files

Requires [Tutorial 5](tutorial-five-picking.md) and [Tutorial 8](tutorial-eight-commands.md). Owns **30 files** across `crates/ui-egui/` and `apps/laika-viewer/`:

1. `crates/ui-egui/Cargo.toml`
2. `crates/ui-egui/src/state.rs`
3. `crates/ui-egui/src/fonts.rs`
4. `crates/ui-egui/src/theme.rs`
5. `crates/ui-egui/src/completion.rs`
6. `crates/ui-egui/src/keys.rs`
7. `crates/ui-egui/src/command_dock.rs`
8. `crates/ui-egui/src/dock_popup.rs`
9. `crates/ui-egui/src/layer_widgets.rs`
10. `crates/ui-egui/src/layer_actions.rs`
11. `crates/ui-egui/src/layer_graph.rs`
12. `crates/ui-egui/src/layers_panel.rs`
13. `crates/ui-egui/src/picking.rs`
14. `crates/ui-egui/src/controls.rs`
15. `crates/ui-egui/src/hover.rs`
16. `crates/ui-egui/src/object_drag.rs`
17. `crates/ui-egui/src/box_select.rs`
18. `crates/ui-egui/src/lasso.rs`
19. `crates/ui-egui/src/number_box.rs`
20. `crates/ui-egui/src/touch.rs`
21. `crates/ui-egui/src/viewport_input.rs`
22. `crates/ui-egui/src/stage_ext.rs`
23. `crates/ui-egui/src/viewport.rs`
24. `crates/ui-egui/src/web_io.rs`
25. `crates/ui-egui/src/web_capture.rs`
26. `crates/ui-egui/src/workbench.rs`
27. `crates/ui-egui/src/lib.rs`
28. `crates/ui-egui/src/tests_select_drag.rs`
29. `apps/laika-viewer/Cargo.toml`
30. `apps/laika-viewer/src/main.rs`

### Append-only checkpoint slice (`Stage 09`)

Append `"crates/ui-egui"`, `"apps/laika-viewer"`, `egui`/`eframe` `=0.34.3`, and the `wasm32` DOM bindings to root `Cargo.toml`, and append `pub use laika_viewer_ui_egui as ui;` to `src/lib.rs`:

```toml
# Append to [workspace].members in Cargo.toml:
    "crates/ui-egui",
    "apps/laika-viewer",

# Append to [workspace.dependencies]:
laika-viewer-ui-egui = { path = "crates/ui-egui" }
egui = { version = "=0.34.3", default-features = false }
egui-wgpu = { version = "=0.34.3", default-features = false }
eframe = { version = "=0.34.3", default-features = false, features = ["wgpu"] }
js-sys = "0.3"
wasm-bindgen = "0.2"
wasm-bindgen-futures = "0.4"
web-sys = { version = "0.3", features = [
    "Blob",
    "Document",
    "DomRect",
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

### CPU ray picking, `slide_plane`, and 7-tier `OSnap` (`crates/ui-egui/src/picking.rs:45:162`, `crates/ui-egui/src/picking.rs:177:244`, `crates/ui-egui/src/hover.rs:166:185`, `crates/ui-egui/src/object_drag.rs:223:262`)

![3D Kay-Kajiya AABB slab culling, Möller-Trumbore ray-triangle hit, and horizon-safe slide_plane switch](../screenshots/tutorials/explain-09-ui.png)

```rust
--8<-- "laika_viewer/crates/ui-egui/src/picking.rs:45:162"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/picking.rs:177:244"
```

`ObjectDragState::try_start` runs synchronous CPU intersection across `ScenePacket` geometry in `ray_pick_packet`:

- **Kay–Kajiya AABB culling (`ray_hits_aabb`):** Clips `p(t) = o + t d` against `[lo_k - pad, hi_k + pad]` (`pad = 1.5 * tol_mm`) on three slabs and rejects the `InstanceRow` when `t0 > t1`.
- **Möller–Trumbore triangles (`ray_triangle_t`):** Solves `o + t d = a + u e1 + v e2` (`|det| > 1e-10`, `u >= 0`, `v >= 0`, `u + v <= 1`, `t > 1e-5`) and checks `section_ok(sec, hit)`.
- **Skew-ray segments (`ray_segment_hit`):** Clamps `u` on `a + u ab` to minimize squared distance to the ray and accepts curve hits within `gap² <= tol_mm²` (`9 px` orthographic height).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/hover.rs:166:185"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/object_drag.rs:223:262"
```

`slide_plane` keeps drags on `doc.cplane` when `|fwd · z| >= 0.18` (above `10.4°`) and switches to `WorldXZ` or `WorldYZ` near the horizon. `resolve_target` merges unselected `collect_packet_snaps` (`exclude_sel = true`) with `collect_ray_nearest`, evaluates all 7 `SnapKind` tiers inside `12 px`, and projects the winning snap badge via `project_anchored_pixels`.

### Window vs Liang–Barsky Crossing marquee and Jordan `Lasso` (`crates/ui-egui/src/box_select.rs:127:165`, `crates/ui-egui/src/lasso.rs:30:48`, `crates/ui-egui/src/lasso.rs:160:176`)

![Window vs Liang-Barsky Crossing marquee selection and dyadic-decimated Jordan even-odd Lasso](../screenshots/tutorials/explain-09-marquee-lasso.png)

```rust
--8<-- "laika_viewer/crates/ui-egui/src/box_select.rs:127:165"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/lasso.rs:30:48"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/lasso.rs:160:176"
```

- **Left-to-right `Window` (`cursor.x >= down.x`):** Selects `InstanceRow` `r` only when `all_in[r]` holds across every unclipped vertex, point marker, and stroke endpoint.
- **Right-to-left `Crossing` (`cursor.x < down.x`):** Selects `r` if any sample lies in `[min, max]`, any edge clips via Liang–Barsky `segment_intersects_rect`, or a large triangle contains the marquee centre `in_tri(ctr, a, b, c)`.
- **Dyadic-decimated `Lasso` (`LassoState`):** `follow` samples at `MIN_SPACING_PT = 2.0`, compacts `MAX_LASSO_POINTS = 4_096` to `2,048` odd vertices while doubling `spacing`, and classifies points with `-X` Jordan ray crossings in `point_in_polygon_even_odd`.

### Mouse vs touch Gumball, `GizmoNumberBox`, and pinch rollback (`crates/ui-egui/src/touch.rs:108:154`)

![8 px mouse vs 18 px mobile fingertip 3D Gumball hit cylinders, GizmoNumberBox, and 2-finger pinch cancellation](../screenshots/tutorials/explain-09-touch-gumball.png)

```rust
--8<-- "laika_viewer/crates/ui-egui/src/touch.rs:108:154"
```

- **Dual hit apertures:** Mouse clicks test `Gizmo::hit_handle` (`GRAB_PX = 8 px`), while a first touch tests `Gizmo::hit_handle_touch` (`TOUCH_GRAB_PX = 18 px`) in `TouchState::step_gizmo` before camera orbit.
- **Tap-to-type `GizmoNumberBox`:** Releasing one finger within `12.0 pt` and `300.0 ms` emits `GizmoTap`, opening `GizmoNumberBox` clamped to `vp_rect.right() - 276.0` while `keys.rs` calls `surrender_focus(cmd_id)`.
- **2-finger pinch rollback:** A second finger touching down mid-drag emits `TouchAction::GizmoCancel`, restoring `initial_xforms` via `GizmoDragSession::cancel` and entering 2-finger pan and zoom.

### 6-pass `ViewportTarget` encoder and desktop launcher (`crates/ui-egui/src/viewport.rs:157:243`, `apps/laika-viewer/src/main.rs:39:93`)

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport.rs:157:243"
```

```rust
--8<-- "laika_viewer/apps/laika-viewer/src/main.rs:39:93"
```

`ViewportTarget::encode_and_submit` records 6 ordered passes into one `wgpu::CommandEncoder`: Reverse-Z base meshes and grid, `section.encode_caps`, half-res `ssao.encode`, `section.encode_points_edl`, `encode_overlay_pass` creases and arrowheads, and `4x MSAA` `draw_gizmo_pass` plus `19 × 19` `Rg32Uint` click readback. Stationary viewports match `frame_signature` and submit `0` GPU passes. `apps/laika-viewer/src/main.rs` parses scene paths alongside `--lit`, `--arctic`, `--edl`, `--point-size`, `--cmd`, and 4-frame `--capture <out.png>`.

## Build

### Step 1 · `crates/ui-egui/Cargo.toml`

Pins `egui`, `egui-wgpu`, and `eframe` `=0.34.3` with `wgpu 29`, gating `web-sys` under `wasm32` and `wayland`/`x11` under Linux.

```toml
--8<-- "laika_viewer/crates/ui-egui/Cargo.toml"
```

### Step 2 · `crates/ui-egui/src/state.rs`

Defines `serde`-serializable `UiState` with panel flags, `64`-line `history`, `loading_scene`, and Gumball highlight precedence in `highlighted_gizmo_handle`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/state.rs"
```

### Step 3 · `crates/ui-egui/src/fonts.rs`

Embeds `NotoSans-Regular`, `NotoSansSymbols`, and `NotoSansSymbols2` subsets (`60 KB` total) across `Proportional` and `Monospace` font families.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/fonts.rs"
```

### Step 4 · `crates/ui-egui/src/theme.rs`

Maps `ThemeTokens` into `Visuals::light()` with a non-blinking `1.5 px` caret in `apply_theme_tokens` and draws `paint_loading_badge`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/theme.rs"
```

### Step 5 · `crates/ui-egui/src/completion.rs`

Matches `CLASSIC_VERBS`, `114` dotted `COMMANDS`, and space-separated sub-options in `completion_choices`, `active_option_chips`, and `resolve_submitted_line`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/completion.rs"
```

### Step 6 · `crates/ui-egui/src/keys.rs`

Dispatches canvas shortcuts (`F`, `A`, `H`, `S`, `F10`), undo/redo, delete, and same-frame printable keystroke focus handoff to `Command:`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/keys.rs"
```

### Step 7 · `crates/ui-egui/src/command_dock.rs`

Renders the `30 px` bottom `Command:` bar, expandable history log, option chips, and `TextEdit` input in `show_bottom_command_dock`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/command_dock.rs"
```

### Step 8 · `crates/ui-egui/src/dock_popup.rs`

Paints the muted inline completion suffix in `paint_inline_ghost`, handles arrow/tab navigation, and anchors `draw_completion_popup` above `dock_top`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/dock_popup.rs"
```

### Step 9 · `crates/ui-egui/src/layer_widgets.rs`

Paints vector tree arrows, visibility bulbs, padlocks, and the `Faces`/`Edges` RGB swatch popup in `draw_color_swatch_popup`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_widgets.rs"
```

### Step 10 · `crates/ui-egui/src/layer_actions.rs`

Queues layer tree context-menu edits, inline renames, and delete confirmations into a deferred `Vec<LayerAction>`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_actions.rs"
```

### Step 11 · `crates/ui-egui/src/layer_graph.rs`

Draws the `Graph · N edges` `From`/`To` adjacency table from `doc.session.graph` and applies `LayerAction` mutations onto `Document`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_graph.rs"
```

### Step 12 · `crates/ui-egui/src/layers_panel.rs`

Mounts the collapsible right-side hierarchical `Layers` panel (`depth <= 12`) and subtree selection highlights in `show_right_layers_panel`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layers_panel.rs"
```

### Step 13 · `crates/ui-egui/src/picking.rs`

Implements `pointer_ray`, camera-anchored `project_world_to_viewport`, `ray_hits_aabb`, and CPU `ray_pick_packet` over triangles and segments.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/picking.rs"
```

### Step 14 · `crates/ui-egui/src/controls.rs`

Allocates offscreen viewport textures, builds `GizmoDrawState`, applies modifier pick filters, and paints `F10` `ControlNet` grips.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/controls.rs"
```

### Step 15 · `crates/ui-egui/src/hover.rs`

Collects unselected static and ray-nearest `OSnap` candidates, computes the horizon-safe `slide_plane`, and paints `paint_osnap_badge`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/hover.rs"
```

### Step 16 · `crates/ui-egui/src/object_drag.rs`

Drives live `slide_plane` translations for objects and `F10` grips with 7-tier `OSnap` and single-entry undo commits in `ObjectDragState`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/object_drag.rs"
```

### Step 17 · `crates/ui-egui/src/box_select.rs`

Implements left-to-right `Window` and right-to-left Liang–Barsky `Crossing` marquee hit classification in `BoxSelectState`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/box_select.rs"
```

### Step 18 · `crates/ui-egui/src/lasso.rs`

Samples freehand `LassoState` polygons with dyadic decimation at `4_096` vertices and classifies hits via `point_in_polygon_even_odd`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/lasso.rs"
```

### Step 19 · `crates/ui-egui/src/number_box.rs`

Applies `GizmoDrag` deltas with single-step undo rollback in `GizmoDragSession` and renders the floating `GizmoNumberBox`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/number_box.rs"
```

### Step 20 · `crates/ui-egui/src/touch.rs`

Tracks multi-touch 3D Gumball drags, taps, 2-finger `GizmoCancel` pinch handoffs, orbit, pan, and double-tap fit in `TouchState`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/touch.rs"
```

### Step 21 · `crates/ui-egui/src/viewport_input.rs`

Sequences touch, Gumball, `Lasso`, `CPlane` drag, marquee, orbit/zoom, and async click picking inside `ViewportTarget::handle_input`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport_input.rs"
```

### Step 22 · `crates/ui-egui/src/stage_ext.rs`

Defines `StageIntegration`, the 64-bit `frame_signature` dirty hasher, `sync_packet` fast-path instance updates, and `harvest_pick`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/stage_ext.rs"
```

### Step 23 · `crates/ui-egui/src/viewport.rs`

Owns the HiDPI `(Rgba8Unorm, Depth32Float)` offscreen `ViewportTarget` textures and submits the 6-pass `encode_and_submit` pipeline when dirty.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport.rs"
```

### Step 24 · `crates/ui-egui/src/web_io.rs`

Bridges native file drops and `wasm32` multi-file `<input>` / `Blob` downloads, including batched Potree 2.0 octree imports.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/web_io.rs"
```

### Step 25 · `crates/ui-egui/src/web_capture.rs`

Captures `view.screenshot` PNGs via headless `RenderDevice` on native targets and `256`-byte-aligned `MAP_READ` buffers on `wasm32`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/web_capture.rs"
```

### Step 26 · `crates/ui-egui/src/workbench.rs`

Implements `LaikaWorkbench` (`eframe::App`), command dispatch, `Layers` synchronization, and `1:1` physical WebGPU DPR scaling in `raw_input_hook`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/workbench.rs"
```

### Step 27 · `crates/ui-egui/src/lib.rs`

Wires all `25` `ui-egui` modules plus `tests_select_drag` and re-exports `LaikaWorkbench`, `ViewportTarget`, `UiState`, and `StageIntegration`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/lib.rs"
```

### Step 28 · `crates/ui-egui/src/tests_select_drag.rs`

Tests `Window`/`Crossing` marquee hits, single-undo `CPlane` dragging, `18 px` mobile touch Gumball drags, `GizmoNumberBox`, and 2-finger pinch rollback.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/tests_select_drag.rs"
```

### Step 29 · `apps/laika-viewer/Cargo.toml`

Defines the native `laika-viewer` binary linking `model`, `doc`, `io`, `engine`, `ui-egui`, and `eframe`'s `wgpu`/`wayland`/`x11` backends.

```toml
--8<-- "laika_viewer/apps/laika-viewer/Cargo.toml"
```

### Step 30 · `apps/laika-viewer/src/main.rs`

Opens CAD and Potree scenes in a `1360 × 840` desktop window with `--lit`, `--arctic`, `--edl`, `--point-size`, `--cmd`, and `--capture` flags.

```rust
--8<-- "laika_viewer/apps/laika-viewer/src/main.rs"
```

## Run and observe

Lint, run the `ui-egui` and `laika-viewer` test suites, check `wasm32`, and open the `654`-object floor scene in a native window:

```sh
cargo clippy -p laika-viewer-ui-egui -p laika-viewer --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-ui-egui -p laika-viewer
cargo check -p laika-viewer-ui-egui -p laika-viewer --target wasm32-unknown-unknown
cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- assets/scenes/view_floor.yaml
```

Press `A` for Arctic GTAO, `F` to fit bounds, or type `layer` + `Enter` to inspect `quarter_0` and drag timber elements with `OSnap` badges.

## Predict and try

Run the four targeted keyboard, `OSnap`, mobile touch Gumball, and Potree drop tests:

```sh
cargo xtest -p laika-viewer-ui-egui -- canvas_shortcuts_and_type_anywhere --nocapture
cargo xtest -p laika-viewer-ui-egui -- drag_only_osnap_collects_unselected_targets --nocapture
cargo xtest -p laika-viewer-ui-egui -- mobile_touch_gizmo_drags_handle --nocapture
cargo xtest -p laika-viewer-ui-egui -- dropped_potree2_trio_decodes_octree_and_fits_camera --nocapture
```

- **Focus isolation:** When `gizmo_number_box.is_some()`, `handle_canvas_keys` calls `surrender_focus(cmd_id)` and returns early so typed digits stay inside `GizmoNumberBox`.
- **Touch aperture and pinch rollback:** A touch `14 CSS px` off-axis misses `hit_handle` (`8 px`) but hits `hit_handle_touch` (`18 px`), and a second finger triggers `GizmoCancel` to restore `x = 75.0 mm`.

## Question and answer

**Why does `ViewportTarget` render into dedicated `(Rgba8Unorm, Depth32Float)` offscreen textures instead of drawing inside `egui`'s swapchain pass?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Compare `egui`'s 2D swapchain pass (platform-varying surface format, no persistent `Depth32Float`) against our 6-pass Reverse-Z pipeline where EDL, GTAO, and `ribbon.wgsl` sample `depth_view` as a texture.

    **The answer:** Dedicated `(Rgba8Unorm, Depth32Float)` textures decouple Reverse-Z depth clearing, depth-sampled post passes, and `frame_signature` caching (`0` passes when idle) from OS and browser swapchain formats.

## Validation

Run `cargo clippy -p laika-viewer-ui-egui -p laika-viewer --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, `cargo xtest -p laika-viewer-ui-egui -p laika-viewer`, and `cargo check -p laika-viewer-ui-egui -p laika-viewer --target wasm32-unknown-unknown`.

# Tutorial 9 · Interactive egui workbench, Command Dock, Layers tree and 3D gestures

## Goal

Build the `L6` `laika-viewer-ui-egui` crate (`28` files: `Cargo.toml`, `lib.rs`, `25` production modules, and `tests_select_drag.rs`) and the `157`-line standalone `apps/laika-viewer` desktop executable (`30` files total), turning the `L0`–`L5` CAD and point-cloud stack into an interactive desktop and WebAssembly workbench: a full-window Reverse-Z `ViewportTarget`, bundled `Noto Sans` typography, a `30 px` bottom `Command:` bar with inline ghost completion and type-anywhere keyboard handoff, an on-demand hierarchical `Layers` tree with an adjacency graph, CPU/GPU picking, horizon-safe `CPlane` and `F10` control-point dragging with 7-tier `OSnap`, Window/Crossing marquee and Jordan even-odd `Lasso` selection, and a 13-handle 3D Gumball supporting both desktop pointers and mobile multi-touch gestures.

![Showcase pavilion rendered into ViewportTarget with cross-lapped timber Elements, selected beam highlight, and live 3D Gumball](../screenshots/tutorials/t09.png)

## How it works

`LaikaWorkbench` (`eframe::App`) separates pure serializable interface state from GPU and kernel resources so the same crate drives the native desktop binary (`apps/laika-viewer`), the browser WebGPU bundle ([Tutorial 13](tutorial-twelve-web.md)), and headless JSON inspection:

- **Serializable view state and minimal chrome (`state.rs`, `fonts.rs`, `theme.rs`, `command_dock.rs`, `layers_panel.rs`):** `UiState` holds only `serde`-serializable view state—panel visibility flags, `command_input`, `last_command`, `status_line`, a bounded `64`-entry command `history`, active/hovered Gumball handles, `GizmoNumberBox`, active `OSnap` badge text, and `frames_rendered`—with zero GPU handles or geometry pointers. At startup, only the full-window 3D canvas and the collapsed `30 px` bottom `Command:` bar (`Panel::bottom` with its `1 px` top hairline rule and single `+`/`–` history toggle) are visible (`show_toolbar = false`, `show_layers_panel = false`, `show_inspector_panel = false`). Typing any printable command character on the focused canvas hands focus to `Command:` on that very frame; running `layer`, `Layers`, `Layers On`, or `Layers All` opens the right-side hierarchical `Layers` panel with vector-painted visibility bulbs, padlocks, `Faces`/`Edges` colour popups, inline rename, and a collapsible `Graph · N edges` connectivity table.
- **On-demand GPU rendering and manipulation-only snapping (`viewport.rs`, `stage_ext.rs`, `hover.rs`, `object_drag.rs`):** `Document::new()` opens in unlit `DisplayStyle::ShadedEdges` (`lighting = false`, `uses_post_pass() == false`) so authored layer and face colours read cleanly without shading bias or ambient-occlusion post-passes until `Arctic` (`A`) or `Shadows` is enabled. `ViewportTarget::draw` hashes camera matrices, document revisions, pixel dimensions, `RenderOptions`, and Gumball pose into a 64-bit `frame_signature` so stationary viewports submit `0` GPU passes and pure `Xform` drags update instance buffers in `O(records)` without re-tessellating solids. Similarly, cropped `19×19` `Rg32Uint` GPU readbacks run only on explicit clicks rather than continuous cursor hover, and the 7-tier `OSnap` solver (`Endpoint > Vertex > Midpoint > Center > Perpendicular > Nearest > Grid`) activates solely during active object or `F10` control-point drags so idle navigation stays free of readback stalls and snap-badge clutter.

## Prerequisites and owned files

Requires [Tutorial 5](tutorial-five-picking.md) and [Tutorial 8](tutorial-eight-commands.md). Owns **30 files** across `crates/ui-egui/` and `apps/laika-viewer/` in bottom-up dependency order:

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

Append `"crates/ui-egui"` and `"apps/laika-viewer"` (`L6` + native desktop binary—the first workspace crates permitted to depend on `egui` and `eframe`) together with `egui`/`eframe` `=0.34.3` and the `wasm32` DOM/fetch bindings to root `Cargo.toml`, and append `pub use laika_viewer_ui_egui as ui;` to `src/lib.rs`:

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

### CPU ray picking, horizon-safe `slide_plane`, and 7-tier `OSnap` (`crates/ui-egui/src/picking.rs:45:162`, `crates/ui-egui/src/picking.rs:177:244`, `crates/ui-egui/src/hover.rs:166:185`, `crates/ui-egui/src/object_drag.rs:223:262`)

![3D Kay-Kajiya AABB slab culling, Möller-Trumbore ray-triangle hit, and horizon-safe slide_plane switch](../screenshots/tutorials/explain-09-ui.png)

```rust
--8<-- "laika_viewer/crates/ui-egui/src/picking.rs:45:162"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/picking.rs:177:244"
```

When the user starts dragging directly on a selected solid or curve (`ObjectDragState::try_start`), the UI needs an immediate synchronous hit test without waiting a frame for an asynchronous GPU readback. `ray_pick_packet` provides exact CPU ray intersection across `ScenePacket` triangles, strokes, and point markers in three stages:

1. **Kay–Kajiya 3-slab AABB culling (`ray_hits_aabb`):** For each visible `InstanceRow`, the ray `p(t) = o + t d` (`t >= 0`) is clipped against the padded world bounding box `[lo_k - pad, hi_k + pad]` (`pad = 1.5 * tol_mm`) along axes `k ∈ {0, 1, 2}`. On axes where `|d_k| <= 1e-12`, the ray is parallel to the slab and misses immediately if `o_k ∉ [b0, b1]`; otherwise `(s0, s1) = ((b0 - o_k) / d_k, (b1 - o_k) / d_k)` narrows the active interval `t0 = max(t0, min(s0, s1))` and `t1 = min(t1, max(s0, s1))`, rejecting the entire object as soon as `t0 > t1`.
2. **Möller–Trumbore ray–triangle intersection (`ray_triangle_t`):** Triangles belonging to surviving `InstanceRow`s solve `o + t d = a + u e1 + v e2` (`e1 = b - a`, `e2 = c - a`) via `p = d × e2` and determinant `det = e1 · p`. Degenerate or grazing rays (`|det| <= 1e-10`) reject early; valid hits satisfy barycentric bounds `u ∈ [0, 1]`, `v >= 0`, `u + v <= 1`, forward ray distance `t > 1e-5`, and active section half-space `section_ok(sec, hit)` (`s · hit + s_3 >= 0`).
3. **Skew-ray segment distance (`ray_segment_hit`):** Wireframe curves and `Nearest` snap strokes have zero surface area, so `ray_segment_hit` minimizes squared Euclidean distance between the unit-direction ray `o + t d` and segment `a + u ab` (`u ∈ [0, 1]`). Setting the partial derivatives of `|(a + u ab) - (o + t d)|²` to zero yields the clamped segment parameter `u = clamp(((o - a)·ab - (d·ab)((o - a)·d)) / (|ab|² - (d·ab)²), 0, 1)` (falling back to `u = 0` when `|ab|² <= 1e-10` for point markers or when the ray and segment are nearly parallel), projects `seg_pt = a + u ab` onto the ray at `t = (seg_pt - o) · d`, and accepts hits within `gap² <= tol_mm²` where `tol_mm` corresponds to `9 px` of orthographic viewport height.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/hover.rs:166:185"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/object_drag.rs:223:262"
```

Once a direct object drag or `F10` `ControlNet` grip drag begins, `slide_plane` chooses a well-conditioned translation plane through the grab origin: whenever the camera views `doc.cplane` at a healthy elevation (`|fwd · z| >= 0.18`, above `~10.4°`), motion stays parallel to the active `CPlane`, whereas near-horizon views (`|fwd · z| < 0.18`) automatically flip to `CPlane::world_xz()` (when `|fwd_y| >= |fwd_x|`) or `CPlane::world_yz()` so ray–plane intersections never race off to infinity. On each motion frame, `resolve_target` merges static unselected `Center`, `Endpoint`, `Midpoint`, and stride-decimated `Vertex` candidates (`collect_packet_snaps` with `exclude_sel = true` so dragged geometry never snaps to itself) with AABB-culled dynamic `Nearest` stroke hits (`collect_ray_nearest`), evaluates `snap_point` across all 7 `SnapKind` tiers inside `doc.snap.aperture_px` (`12 px`), and projects the winning `[x, y, z]` coordinate through camera-anchored `f64` math (`project_anchored_pixels`) to paint the amber `9×9 px` square and dark pill badge (`End`, `Vtx`, `Mid`, `Cen`, `Perp`, `Near`, `Grid`).

### Window vs Liang–Barsky Crossing marquee and dyadic-decimated Jordan `Lasso` (`crates/ui-egui/src/box_select.rs:127:165`, `crates/ui-egui/src/lasso.rs:30:48`, `crates/ui-egui/src/lasso.rs:160:176`)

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

Dragging on empty canvas space starts `BoxSelectState`, whose selection semantics depend on horizontal drag direction:

- **Left-to-right `Window` (`cursor.x >= down.x`, solid blue border):** Selects an entity if and only if `all_in[r]` remains `true` across every unclipped mesh vertex, point marker, and stroke endpoint of `InstanceRow` `r`.
- **Right-to-left `Crossing` (`cursor.x < down.x`, dashed `8 px / 5 px` border):** Selects an entity if any projected sample falls inside `[min, max]`, if any stroke or triangle edge clips into the rectangle under **Liang–Barsky parametric clipping** (`segment_intersects_rect`, intersecting `t ∈ [0, 1]` against the four directed inequalities `p_k t <= q_k` for `(-dx, a_x - min_x)`, `(dx, max_x - a_x)`, `(-dy, a_y - min_y)`, `(dy, max_y - a_y)`), *or* if a large projected triangle completely surrounds the marquee without any of its three edges touching the rectangle boundary—caught by evaluating the marquee centre `ctr` against the three 2D half-plane edge functions `in_tri(ctr, a, b, c)`!

When `select.lasso` (`Lasso` / `Select Lasso`) arms freehand polygon selection, `LassoState::follow` enforces a minimum step `MIN_SPACING_PT = 2.0` pt and bounds vertex storage at `MAX_LASSO_POINTS = 4_096` via **dyadic decimation**: whenever `self.points.len() >= 4_096` (on the 4,097th sample), `retain` keeps odd 1-based indices (`idx % 2 == 1`, compacting the polyline to `2,048` vertices in place) while doubling `self.spacing = 2.0 * min_d`, preserving uniform arc-length density over arbitrarily long strokes in bounded `O(1)` memory. On mouse release, `point_in_polygon_even_odd` casts a `-X` leftward horizontal Jordan ray (`x_edge < x`) from `pt = [x, y]`; testing half-open vertical straddling `(a_y <= y && y < b_y) || (b_y <= y && y < a_y)` guarantees shared polygon vertices are counted at most once and handles concave U-notches and self-intersecting bowties cleanly.

### Desktop `8 px` vs mobile `18 px` touch Gumball, `GizmoNumberBox`, and pinch cancellation (`crates/ui-egui/src/touch.rs:108:154`)

![8 px mouse vs 18 px mobile fingertip 3D Gumball hit cylinders, GizmoNumberBox, and 2-finger pinch cancellation](../screenshots/tutorials/explain-09-touch-gumball.png)

```rust
--8<-- "laika_viewer/crates/ui-egui/src/touch.rs:108:154"
```

Desktop mice and mobile fingertips require different hit tolerances and multi-finger state transitions:

- **Dual hit apertures (`viewport_input.rs`, `touch.rs`):** Primary mouse drags hit-test `Gizmo::hit_handle` (`GRAB_PX = 8 px`), whereas the first finger touching down on a touchscreen (`TouchPhase::Start` when `self.fingers.is_empty()`) evaluates `Gizmo::hit_handle_touch` (`TOUCH_GRAB_PX = 18 px`) *before* falling back to camera orbit. When a handle hits, `TouchState::step_gizmo` sets `gizmo_captured = true` and emits `TouchAction::GizmoDown(pos, h)`. Subsequent 1-finger `TouchPhase::Move` events emit `TouchAction::GizmoMove { down, pos }`—engaging `GizmoDragSession::begin` once finger excursion exceeds `4.0 pt` while keeping camera yaw and pitch completely locked (`0.0 rad` drift).
- **Tap-to-type `GizmoNumberBox` & 2-finger pinch handoff (`number_box.rs`, `keys.rs`):** Releasing that single finger within `TAP_SLOP_PT = 12.0` pt and `TAP_MAX_MS = 300.0` ms emits `TouchAction::GizmoTap(pos)` (matching a stationary desktop handle click), opening the floating `GizmoNumberBox` (`Move X (mm): [____] [OK] [×]`) clamped within `vp_rect.right() - 276.0` so `390 px` mobile viewports always keep the touch `[OK]` and `[×]` buttons on screen. While `gizmo_number_box.is_some()`, `keys.rs` calls `surrender_focus(cmd_id)` and returns early so typed digits, `-`, `Backspace`, and `Escape` never leak into `Command:` or `transform.delete`. Conversely, if a second finger touches down mid-drag (`self.fingers.len() >= 2`), `step_gizmo` atomically clears `gizmo_captured` and emits `TouchAction::GizmoCancel`, rolling back the in-flight transform via `GizmoDragSession::cancel` (`cancel_last_undo`) and transitioning directly into 2-finger midpoint pan + clamped (`0.5..=2.0`) `zoom_at_ndc` pinch-zoom.

### 6-pass `ViewportTarget` encoder and standalone CLI launcher (`crates/ui-egui/src/viewport.rs:157:243`, `apps/laika-viewer/src/main.rs:39:93`)

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport.rs:157:243"
```

```rust
--8<-- "laika_viewer/apps/laika-viewer/src/main.rs:39:93"
```

Whenever `frame_signature` detects a scene, camera, resize, display-option, or Gumball change (or `picker.has_pending()` is set after a click), `ViewportTarget::encode_and_submit` records up to **6 ordered GPU passes** into one `wgpu::CommandEncoder`: **(1)** `begin_cad_pass` + `draw_base_pass` clearing Reverse-Z `Depth32Float` to `0.0` and drawing meshes, points, and the finite `CPlane` grid, **(2)** `section.encode_caps` filling solid section planes, **(3)** `ssao.encode` running half-res `R8Unorm` GTAO, floor shadows, and exterior silhouettes when `opts.uses_post_pass()` is active, **(4)** `section.encode_points_edl` applying Reverse-Z Eye-Dome Lighting over point-cloud splats, **(5)** `scene_gpu.encode_overlay_pass` drawing screen-affine CAD creases and `12 px` SDF arrowheads, and **(6)** `scene_gpu.draw_gizmo_pass` (`4x MSAA` 13-handle Gumball) followed by `picker.encode_if_pending` (`19×19` scissored `Rg32Uint` click pick, polling repaints every `12 ms` while `picker.is_busy()`). On the native desktop side, `apps/laika-viewer/src/main.rs` (`157` lines) parses positional file/Potree paths alongside `--lit`/`--lighting`, `--arctic`, `--edl`, `--point-size`, repeatable `--cmd`, and `--capture <out.png>` (which renders 4 live `wgpu` window frames in `DesktopShell`, invokes `view.screenshot`, and closes cleanly).

## Build

> **Part I — Crate Manifest, Serializable `UiState`, Bundled `Noto Sans` & Paper Theme (`Steps 1–4`)**

### Step 1 · `crates/ui-egui/Cargo.toml`

Pin `egui`, `egui-wgpu`, and `eframe` (`=0.34.3` with `default-features = false`) alongside `wgpu 29`, gating browser `web-sys`/`wasm-bindgen` crates under `cfg(target_arch = "wasm32")` and `eframe`'s `wayland`/`x11` display features under `cfg(target_os = "linux")` so the crate compiles cleanly across Linux, macOS, Windows, and `wasm32-unknown-unknown`.

```toml
--8<-- "laika_viewer/crates/ui-egui/Cargo.toml"
```

### Step 2 · `crates/ui-egui/src/state.rs`

`UiState` stores pure `#[derive(Serialize, Deserialize)]` view state—defaulting to a full-bleed canvas (`show_toolbar = false`, `show_layers_panel = false`, `show_inspector_panel = false`, `show_command_dock = true`), tracking `loading_scene` for streamed startup feedback, capping `history` at `MAX_HISTORY_LINES = 64`, and resolving Gumball highlight precedence (`active_gizmo_handle` > `gizmo_number_box` > `hovered_gizmo_handle`) in `highlighted_gizmo_handle`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/state.rs"
```

### Step 3 · `crates/ui-egui/src/fonts.rs`

Embed `NotoSans-Regular.subset.ttf` (`51 KB`), `NotoSansSymbols2-Regular.subset.ttf` (`2.5 KB`), and `NotoSansSymbols-Regular.subset.ttf` (`6.2 KB`) via `include_bytes!` across both `Proportional` and `Monospace` `FontDefinitions` families—supplying complete Latin, European, and CAD symbol typography (`60 KB` total) so `eframe`'s `default_fonts` feature can stay disabled across desktop and WebAssembly builds.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/fonts.rs"
```

### Step 4 · `crates/ui-egui/src/theme.rs`

`apply_theme_tokens` installs `Noto Sans` and maps every `ThemeTokens` ink, surface, border, and selection colour into `Visuals::light()`, disabling `text_cursor.blink` so on-demand repaints and automated screenshots render a deterministic `1.5 px` caret, while `paint_loading_badge` draws the `ThemeTokens`-styled viewport badge shown while an initial scene streams.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/theme.rs"
```

> **Part II — `30 px` Bottom `Command:` Bar, Ghost Completion & Keyboard Handoff (`Steps 5–8`)**

### Step 5 · `crates/ui-egui/src/completion.rs`

`completion_choices` unifies classic CAD shorthand (`CLASSIC_VERBS`: `Arctic`, `Layers`, `Box`, `ClippingPlane`, `Stage`, ...) with all `114` dotted `COMMANDS`, switching to sub-option completions (`Layers On`, `Layers Off`, `Layers All`) after a trailing space, exposing clickable `active_option_chips`, capping results at `16` items, and completing unambiguous bare prefixes (`"Lay"` → `"Layers"`) in `resolve_submitted_line`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/completion.rs"
```

### Step 6 · `crates/ui-egui/src/keys.rs`

`handle_canvas_keys` dispatches single-key canvas shortcuts (`F` Fit, `A` Arctic, `H` Hide, `S` Show), `F10` `SelectionMode::Controls` toggling, `Ctrl/Cmd+Z` / `Ctrl+Y` / `Ctrl+Shift+Z` undo/redo, `Delete`/`Backspace`, `Escape` step-down, and `Enter` repeat-last-command, surrendering `Command:` focus immediately whenever `gizmo_number_box` is open and calling `request_focus(cmd_id)` on the first printable keystroke so `TextEdit` captures type-anywhere input in the same frame.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/keys.rs"
```

### Step 7 · `crates/ui-egui/src/command_dock.rs`

`show_bottom_command_dock` renders the `30 px` collapsed `Panel::bottom` (expanding to a resizable `64..=0.75*h` history log when `+`/`–` is toggled) with its `1 px` top hairline rule, inline clickable option words, borderless `TextEdit` showing `status_line` feedback when idle, mouse-wheel and arrow-key completion cycling (`read_dock_keys`), and headless key-to-text synthesis.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/command_dock.rs"
```

### Step 8 · `crates/ui-egui/src/dock_popup.rs`

`paint_inline_ghost` measures the pixel advance of `command_input` to draw the muted completion suffix directly after the caret, `apply_dock_key_nav` handles `Up`/`Down`/`Tab`/`Enter` selection, and `draw_completion_popup` anchors a `216 px` `Order::Foreground` `Area` above `dock_top`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/dock_popup.rs"
```

> **Part III — On-Demand Hierarchical `Layers` Panel & Connectivity Graph (`Steps 9–12`)**

### Step 9 · `crates/ui-egui/src/layer_widgets.rs`

Paint resolution-independent vector layer controls (`draw_expand_arrow`, `draw_vis_icon`, `draw_lock_icon`) plus `draw_color_swatch_popup` (`Faces`/`Edges` channel selector, `"Original"` reset, `3×3` `SWATCH_GRID`, and `0..=255` `R`/`G`/`B` sliders); when a child layer's own `visible` flag is `true` under a hidden ancestor, `draw_vis_icon` renders a translucent `alpha = 95` bulb to distinguish inherited hiding from explicit hiding.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_widgets.rs"
```

### Step 10 · `crates/ui-egui/src/layer_actions.rs`

Queue tree mutations into a deferred `Vec<LayerAction>` (`Set Current`, `New Layer`, `New Sublayer`, inline `Rename Layer`, `Duplicate Layer`, `Delete Layer`, `Change Object Layer`, `Copy Object Layer`, and expandable child `EntityRecord` rows) so UI traversal borrows `self.doc` immutably; `layer_context_menu` disables `Delete Layer` on both the active current layer (`is_current`) and the root layer (`LayerId::DEFAULT`) and requires a two-step submenu confirmation when `obj_count > 0`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_actions.rs"
```

### Step 11 · `crates/ui-egui/src/layer_graph.rs`

`draw_graph_section` renders the collapsible `Graph · N edges` two-column (`From` / `To`) adjacency table backed by `doc.session.graph.get_edges()`—selecting connected element pairs via `LayerAction::SelectPair(a, b)` on click—while `apply_layer_action` executes layer/object colour overrides and wraps `CopyObjectLayer` inside `doc.run_atomic` for single-step undo.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_graph.rs"
```

### Step 12 · `crates/ui-egui/src/layers_panel.rs`

`show_right_layers_panel` mounts the collapsible right-side `Layers` tree when `ui_state.show_layers_panel` is `true`, unfolding all subtrees when `doc.display.layers_expand_all` increments (`Layers All`), capping recursion at `depth <= 12`, guarding the current layer's checkmark against visibility clicks (`!is_current`), and computing full-width yellow row highlights across visible unlocked subtree objects (`r.visible && !is_entity_locked(r.id)`).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layers_panel.rs"
```

> **Part IV — Ray Picking, `F10` Grips, `OSnap`, Marquee/Lasso, Touch Gumball & `ViewportTarget` (`Steps 13–23`)**

### Step 13 · `crates/ui-egui/src/picking.rs`

Implement `pointer_ray`, camera-anchored `project_world_to_viewport`, Kay–Kajiya 3-slab `ray_hits_aabb`, and `ray_pick_packet` (Möller–Trumbore `ray_triangle_t` + skew-ray `ray_segment_hit` with `section_ok` clipping), while re-exporting `alloc_targets` and `compute_selection_gizmo` from `controls.rs`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/picking.rs"
```

### Step 14 · `crates/ui-egui/src/controls.rs`

`alloc_targets` creates the `(Rgba8Unorm, Depth32Float)` offscreen viewport textures with `RENDER_ATTACHMENT | TEXTURE_BINDING` usage, `compute_selection_gizmo` builds the active `GizmoDrawState`, `effective_pick_filter` maps `Ctrl` to `PickFilter::Edges` and `Ctrl+Shift` to `PickFilter::Faces`, `apply_click_pick` updates object or sub-object selection on selectable layers, and `pick_control_point` / `paint_control_net` project `F10` `ControlNet` cages and `7×7 px` CV grips (`10 pt` hit radius) using camera-anchored `f64` rebasing.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/controls.rs"
```

### Step 15 · `crates/ui-egui/src/hover.rs`

Provide `HoverState::clear`, `apply_harvested_hover`, unselected-only `collect_packet_snaps` (`Center`, `Endpoint`, `Midpoint`, decimated `Vertex`), AABB-culled `collect_ray_nearest`, the horizon-safe `slide_plane` (`|fwd · z| < 0.18` switch to `WorldXZ`/`WorldYZ`), and `paint_osnap_badge`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/hover.rs"
```

### Step 16 · `crates/ui-egui/src/object_drag.rs`

`ObjectDragState` drives live `slide_plane` translations for both selected objects (`MovingObjects`) and `F10` control vertices (`MovingControl`), resolving 7-tier `OSnap` targets via `resolve_target`, previewing object motion in `O(records)` via `doc.session.set_xform` + `bump_instance_revision()`, and committing a single `undo_stack` snapshot on release whenever excursion exceeds `1e-6 mm`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/object_drag.rs"
```

### Step 17 · `crates/ui-egui/src/box_select.rs`

`BoxSelectState` implements left-to-right `Window` (`all_in[r]`) and right-to-left `Crossing` (`hit[r]` via Liang–Barsky `segment_intersects_rect` plus `in_tri(ctr, a, b, c)` triangle-engulfment testing) marquee selection, ignoring tiny `< 2 pt` click jitter.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/box_select.rs"
```

### Step 18 · `crates/ui-egui/src/lasso.rs`

`LassoState` samples freehand `select.lasso` drags at `MIN_SPACING_PT = 2.0` pt with in-place dyadic decimation at `MAX_LASSO_POINTS = 4_096` (`idx % 2 == 1`, doubling `spacing`), classifies projected entities with `point_in_polygon_even_odd`, disarms `lasso_armed` on completion, and provides `paint_sub_target_edge` for gold sub-edge highlights.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/lasso.rs"
```

### Step 19 · `crates/ui-egui/src/number_box.rs`

`GizmoDragSession` composes closed-form `GizmoDrag` deltas against pre-drag `initial_xforms`—pushing at most one undo entry per gesture and restoring cleanly via `cancel_last_undo()` on `Escape` or 2-finger pinch—while `show_number_box` renders the floating `GizmoNumberBox` (`[____] [OK] [×]`) beside the active handle.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/number_box.rs"
```

### Step 20 · `crates/ui-egui/src/touch.rs`

`TouchState` tracks chronological multi-touch streams: `step_gizmo` captures 1-finger 3D Gumball drags and taps (`GizmoDown`, `GizmoMove`, `GizmoTap`, `GizmoEnd`), emits `GizmoCancel` as soon as a second finger starts a pinch, orbits off-Gumball 1-finger drags, pans and zooms (`PINCH_MAX_RATIO = 2.0`) on 2-finger pinches, and recognizes single-tap picks and double-tap `view.fit`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/touch.rs"
```

### Step 21 · `crates/ui-egui/src/viewport_input.rs`

`ViewportTarget::handle_input` sequences input in deterministic priority order—`Escape` cancel, multi-touch (`18 px` `hit_handle_touch`), desktop Gumball (`8 px` `hit_handle`), armed `Lasso`, direct `CPlane`/`F10` drag, `Window`/`Crossing` marquee, scroll zoom, middle/right pan & orbit, and async `Rg32Uint` click pick—shielding foreground UI layers via `over_ui`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport_input.rs"
```

### Step 22 · `crates/ui-egui/src/stage_ext.rs`

Define the `StageIntegration` trait (allowing [Tutorial 13](tutorial-twelve-web.md) to plug in `StageHost` and `CadTextPainter` without coupling `ui-egui` to `crates/stage`), the 64-bit `frame_signature` dirty-frame hasher, `sync_packet`'s `O(records)` `refresh_packet_instances` fast path, `ViewportTarget::draw_passive_rect`, `harvest_pick`, and `paint_fallback_cad_text`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/stage_ext.rs"
```

### Step 23 · `crates/ui-egui/src/viewport.rs`

`ViewportTarget` owns the offscreen `(Rgba8Unorm, Depth32Float)` textures registered with `egui_wgpu::Renderer`, scaling `[pw, ph]` by `pixels_per_point()` for sharp HiDPI edges, skipping GPU work whenever `sig == self.last_render_sig && !picker.has_pending()`, and submitting the 6-pass `encode_and_submit` pipeline when dirty.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport.rs"
```

> **Part V — Cross-Platform File & Potree I/O, Offscreen PNG Capture, `LaikaWorkbench` & Tests (`Steps 24–28`)**

### Step 24 · `crates/ui-egui/src/web_io.rs`

Bridge desktop drag-and-drop paths (`apply_native_drop`) and browser `<input type="file" multiple>` / `Blob` downloads (`wasm`), routing multi-file drops—such as a Potree 2.0 `metadata.json` + `hierarchy.bin` + `octree.bin` trio—through `import_byte_batch` (and prefetching Potree siblings on `open <url>/metadata.json` via `potree2_sibling_paths`) with a single undo snapshot and `Url::revoke_object_url` cleanup.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/web_io.rs"
```

### Step 25 · `crates/ui-egui/src/web_capture.rs`

`capture_viewport_png` renders `view.screenshot` into dedicated offscreen targets rather than reading back `ViewportTarget::color_tex` (which stays lean with `RENDER_ATTACHMENT | TEXTURE_BINDING`): native desktop renders through `RenderDevice::open_headless()` and `render_scene_with_options`, while `wasm32` (`wasm_shot::screenshot_viewport`) renders into a fresh `RENDER_ATTACHMENT | COPY_SRC` texture, copies `256`-byte-aligned rows (`bpr = (w * 4).div_ceil(256) * 256`) into a `MAP_READ` buffer, strips row padding after `map_async`, and triggers a PNG download.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/web_capture.rs"
```

### Step 26 · `crates/ui-egui/src/workbench.rs`

`LaikaWorkbench` orchestrates command execution (`execute_line`, including `Stage` deck switching), bidirectional `doc.display.layers_panel` synchronization, `keys` / `command_dock` / `layers_panel`, and the full-bleed `CentralPanel`; on `wasm32`, `raw_input_hook` computes `dpr = (canvas.width() / get_bounding_client_rect().width()).clamp(0.5, 8.0)` so `screen_rect` and `native_pixels_per_point` stay locked `1:1` with physical WebGPU backing pixels.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/workbench.rs"
```

### Step 27 · `crates/ui-egui/src/lib.rs`

Wire all `25` production `ui-egui` modules (plus `#[cfg(test)] mod tests_select_drag`) and re-export `LaikaWorkbench`, `ViewportTarget`, `UiState`, `GizmoNumberBox`, `StageIntegration`, `install_fonts`, `apply_theme_tokens`, `entity_label_anchor_mm`, `project_mm_to_rect`, and `paint_fallback_cad_text`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/lib.rs"
```

### Step 28 · `crates/ui-egui/src/tests_select_drag.rs`

Verify `Window` vs Liang–Barsky `Crossing` marquee classification, single-undo `CPlane` object dragging, and `390×844` mobile 1-finger Gumball dragging (`14 CSS px` off-axis hitting `18 px` `hit_handle_touch` while missing `8 px` `hit_handle`), tap-to-`GizmoNumberBox`, and 2-finger `GizmoCancel` rollback without requiring a GPU adapter.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/tests_select_drag.rs"
```

> **Part VI — Standalone Desktop `apps/laika-viewer` Executable (`Steps 29–30`)**

### Step 29 · `apps/laika-viewer/Cargo.toml`

Define the standalone `laika-viewer` binary package linking `model`, `doc`, `io`, `engine`, and `ui-egui`, pulling `eframe`'s native `wgpu`, `wayland`, and `x11` backend features under `cfg(not(target_arch = "wasm32"))`.

```toml
--8<-- "laika_viewer/apps/laika-viewer/Cargo.toml"
```

### Step 30 · `apps/laika-viewer/src/main.rs`

The `157`-line native desktop entry point (`desktop::run`) opens `.laika`, `.yaml`, `.pb`/`.pb.gz`, `.json`, `.obj`, `.xyz`, `.ply`, or Potree 2.0 directories into `LaikaWorkbench` at `1360 × 840`, applies `--lit`/`--lighting`, `--arctic`, `--edl`, `--point-size`, `--cmd`, and 4-frame `--capture` screenshot automation (`DesktopShell`), and provides a `#[cfg(target_arch = "wasm32")] fn main() {}` stub so workspace-wide `wasm32` checks succeed.

```rust
--8<-- "laika_viewer/apps/laika-viewer/src/main.rs"
```

## Run and observe

Lint, run the `15` `laika-viewer-ui-egui` unit tests plus the `laika-viewer` CLI flag test, check `wasm32` compilation, and open the live standalone 3D desktop window:

```sh
cargo clippy -p laika-viewer-ui-egui -p laika-viewer --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-ui-egui -p laika-viewer
cargo check -p laika-viewer-ui-egui -p laika-viewer --target wasm32-unknown-unknown

# Open the connected 654-object timber floor assembly in a native wgpu window:
cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- assets/scenes/view_floor.yaml

# Open a Potree 2.0 directory, .ply, or .xyz scan with world-spaced splats and EDL:
# cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- path/to/potree_dir --point-size 5 --edl 0.35

# Render 4 live window frames and save a viewport PNG automatically:
# cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- assets/scenes/view_floor.yaml --capture target/desktop-floor.png
```

Press `A` to toggle Arctic GTAO and floor contact shadows, `F` to fit the scene, or type `layer` + `Enter` to open the right-side `Layers` tree, select `quarter_0`, and drag a connected timber bay across `CPlane` with live 7-tier `OSnap` badges (`End`, `Mid`, `Cen`, `Near`). Click any Gumball arrow or arc without dragging to type an exact millimetre or degree offset in `GizmoNumberBox`.

## Predict and try

Before running the four targeted UI tests below, predict:

1. When `GizmoNumberBox` is open over the `+Z` handle and the user types `"250"`, why does `command_input` remain empty instead of triggering type-anywhere handoff?
2. On a `390 × 844` mobile viewport in `Top` orthographic view, a fingertip lands `14 CSS px` below the `+X` Gumball shaft (`p_down = (255, 436)`). What do `g.hit_handle(...)` and `g.hit_handle_touch(...)` return, and what happens to the transform if a second finger lands at `(100, 422)` mid-drag?

```sh
cargo xtest -p laika-viewer-ui-egui -- canvas_shortcuts_and_type_anywhere --nocapture
cargo xtest -p laika-viewer-ui-egui -- drag_only_osnap_collects_unselected_targets --nocapture
cargo xtest -p laika-viewer-ui-egui -- mobile_touch_gizmo_drags_handle --nocapture
cargo xtest -p laika-viewer-ui-egui -- dropped_potree2_trio_decodes_octree_and_fits_camera --nocapture
```

- **Focus isolation:** `handle_canvas_keys` checks `self.ui_state.gizmo_number_box.is_some()` at the top of the frame, calls `surrender_focus(cmd_id)`, and returns before reading `Event::Text("250")`, keeping numeric input strictly inside `GizmoNumberBox`.
- **Touch aperture & pinch rollback:** `14 CSS px` exceeds desktop `GRAB_PX = 8.0` (`hit_handle == None`) but falls inside mobile `TOUCH_GRAB_PX = 18.0` (`hit_handle_touch == Some(Translate(X))`), translating the box with `0.0 rad` camera yaw change; when finger `#4` touches down mid-gesture, `step_gizmo` returns `TouchAction::GizmoCancel` and `GizmoDragSession::cancel` restores the pre-drag `Xform` (`x = 75.0 mm`).

## Question and answer

**Why does `ViewportTarget` render into its own `(Rgba8Unorm, Depth32Float)` offscreen textures instead of issuing 3D draw calls directly inside `egui`'s window render pass?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Compare `egui`'s 2D swapchain pass (platform-dependent `Bgra8Unorm` vs `Rgba8Unorm` surface format, no persistent `Depth32Float` attachment) against our 6-pass CAD pipeline (`Depth32Float` cleared to `0.0` with `GreaterEqual`, plus `SectionPass` EDL, `SsaoPass` GTAO, and `ribbon.wgsl` sampling `depth_view` as a texture).

    **The answer:** Owning dedicated `(Rgba8Unorm, Depth32Float)` textures decouples Reverse-Z depth clearing, depth-sampled post passes (EDL, GTAO, and screen-affine edge visibility), and `frame_signature` caching (`0` GPU passes when stationary) from OS and browser swapchain formats, keeping pipeline state identical across Linux Vulkan, macOS Metal, Windows DX12, headless CLI snapshots, and Chrome WebGPU.

## Validation

Run `cargo clippy -p laika-viewer-ui-egui -p laika-viewer --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, `cargo xtest -p laika-viewer-ui-egui -p laika-viewer`, and `cargo check -p laika-viewer-ui-egui -p laika-viewer --target wasm32-unknown-unknown` to confirm all `30` files compile cleanly and pass every keyboard, selection, `OSnap`, Potree drop, and touch-Gumball test.

# Tutorial 9 · Interactive egui workbench, Command Dock, Layers tree and 3D gestures

## Goal

Build `laika-viewer-ui-egui` and `apps/laika-viewer` (`32` files), adding `LaikaWorkbench`, the `30 px` `Command:` dock, the virtualized `Layers` tree, `RowSpan`-indexed CPU/GPU picking, `OSnap` dragging, 8-corner screen-AABB marquee and lasso selection, and the 13-handle 3D Gumball.

![Showcase pavilion rendered into ViewportTarget with cross-lapped timber Elements, selected beam highlight, and live 3D Gumball](../screenshots/tutorials/t09.png)

## How it works

`LaikaWorkbench` (`eframe::App`) separates serializable UI state from GPU and kernel resources while keeping `10,000+` object scenes at sub-millisecond UI frame times across the desktop binary (`apps/laika-viewer`), the WebGPU bundle ([Tutorial 13](tutorial-twelve-web.md)), and JSON inspection:

- **Serializable state and typography (`state.rs`, `fonts.rs`, `theme.rs`):** `UiState` stores `serde`-serializable panel flags, `command_input`, `64`-line `history`, and Gumball state; `fonts.rs` embeds `60 KB` of `Noto Sans` subsets and `theme.rs` applies `ThemeTokens`.
- **Minimal chrome and keyboard handoff (`completion.rs`, `keys.rs`, `command_dock.rs`, `dock_popup.rs`):** Only the 3D canvas and `30 px` `Command:` bar show at startup; typing any command character on the canvas focuses `Command:` on the same frame with ghost completion across `114` `COMMANDS`.
- **`O(N)` `LayerRollup` and virtualized `Layers` / `Graph` rows (`layer_rollup.rs`, `layer_widgets.rs`, `layer_actions.rs`, `layer_graph.rs`, `layers_panel.rs`):** `LayerRollup::build` precomputes hierarchy, subtree counts, and visibility/lock/selection maps in one `O(N)` pass; `draw_layer_object_rows` virtualizes `first..last` clipped rows with exact top/bottom spacers, and `draw_graph_section` pairs `ScrollArea::show_rows` with `O(1)` `doc.record_by_guid` lookups.
- **`RowSpan` picking and 8-corner screen-AABB culling (`packet_cull.rs`, `picking.rs`, `controls.rs`, `hover.rs`, `object_drag.rs`, `box_select.rs`, `lasso.rs`):** `pkt.row_spans[r]` slices per-entity triangles, strokes, markers, and GPU NURBS spans in `O(1)` after Kay–Kajiya ray-AABB or 8-corner `project_row_screen_aabb` trivial accept/reject checks, while `apply_selection_set` merges `Shift`/`Ctrl` sets in `O(N)` via `HashSet<EntityId>`.
- **Cached GPU passes, `O(1)` label anchors, and touch Gumball (`number_box.rs`, `touch.rs`, `viewport_input.rs`, `stage_ext.rs`, `viewport.rs`, `workbench.rs`):** `ViewportTarget` binds `nurbs_bind_group_layout` on `AsyncPicker`, releases idle `SsaoPass` textures via `release_if_idle`, skips stationary frames via `frame_signature`, resolves `entity_label_anchor_mm` in `O(1)` from `pkt.row_world_bounds`, and pairs `8 px` mouse and `18 px` touch Gumball hits with `GizmoNumberBox`.

## Prerequisites and owned files

Requires [Tutorial 5](tutorial-five-picking.md) and [Tutorial 8](tutorial-eight-commands.md). Owns **32 files** across `crates/ui-egui/` and `apps/laika-viewer/`:

1. `crates/ui-egui/Cargo.toml`
2. `crates/ui-egui/src/state.rs`
3. `crates/ui-egui/src/fonts.rs`
4. `crates/ui-egui/src/theme.rs`
5. `crates/ui-egui/src/completion.rs`
6. `crates/ui-egui/src/keys.rs`
7. `crates/ui-egui/src/command_dock.rs`
8. `crates/ui-egui/src/dock_popup.rs`
9. `crates/ui-egui/src/layer_rollup.rs`
10. `crates/ui-egui/src/layer_widgets.rs`
11. `crates/ui-egui/src/layer_actions.rs`
12. `crates/ui-egui/src/layer_graph.rs`
13. `crates/ui-egui/src/layers_panel.rs`
14. `crates/ui-egui/src/packet_cull.rs`
15. `crates/ui-egui/src/picking.rs`
16. `crates/ui-egui/src/controls.rs`
17. `crates/ui-egui/src/hover.rs`
18. `crates/ui-egui/src/object_drag.rs`
19. `crates/ui-egui/src/box_select.rs`
20. `crates/ui-egui/src/lasso.rs`
21. `crates/ui-egui/src/number_box.rs`
22. `crates/ui-egui/src/touch.rs`
23. `crates/ui-egui/src/viewport_input.rs`
24. `crates/ui-egui/src/stage_ext.rs`
25. `crates/ui-egui/src/viewport.rs`
26. `crates/ui-egui/src/web_io.rs`
27. `crates/ui-egui/src/web_capture.rs`
28. `crates/ui-egui/src/workbench.rs`
29. `crates/ui-egui/src/lib.rs`
30. `crates/ui-egui/src/tests_select_drag.rs`
31. `apps/laika-viewer/Cargo.toml`
32. `apps/laika-viewer/src/main.rs`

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

### `O(N)` `LayerRollup` and virtualized `Layers` / `Graph` rows (`crates/ui-egui/src/layer_rollup.rs:18:88`, `crates/ui-egui/src/layers_panel.rs:31:115`, `crates/ui-egui/src/layer_actions.rs:172:265`, `crates/ui-egui/src/layer_graph.rs:68:97`)

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_rollup.rs:18:88"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layers_panel.rs:31:115"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_actions.rs:172:265"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_graph.rs:68:97"
```

To keep `10,000+` object scenes responsive when `Layers` is open, `show_right_layers_panel` builds `LayerRollup` once per frame in `O(N)` without cloning `EntityRecord`s, accumulating subtree `(total, selectable, selected)` counts memoized by `LayerId`. Inside each expanded layer, `draw_layer_object_rows` computes the visible `[first..last]` index window from `(ui.clip_rect() - y0) / row_h`, allocates exact top (`first * row_h`) and bottom (`(len - last) * row_h`) spacer rects, and lays out widgets only for visible rows. `draw_graph_section` likewise uses `ScrollArea::show_rows` and resolves edge endpoints in `O(1)` via `doc.record_by_guid`.

### `RowSpan` CPU ray picking, GPU NURBS spans, `slide_plane`, and 7-tier `OSnap` (`crates/ui-egui/src/picking.rs:45:153`, `crates/ui-egui/src/picking.rs:168:241`, `crates/ui-egui/src/packet_cull.rs:52:96`, `crates/ui-egui/src/packet_cull.rs:126:145`, `crates/ui-egui/src/hover.rs:148:212`, `crates/ui-egui/src/object_drag.rs:222:262`)

![3D Kay-Kajiya AABB slab culling, Möller-Trumbore ray-triangle hit, and horizon-safe slide_plane switch](../screenshots/tutorials/explain-09-ui.png)

```rust
--8<-- "laika_viewer/crates/ui-egui/src/picking.rs:45:153"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/picking.rs:168:241"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/packet_cull.rs:52:96"
```

`ObjectDragState::try_start` runs synchronous CPU intersection in `ray_pick_packet` without scanning unrelated scene geometry:

- **Kay–Kajiya AABB + `RowSpan` indexing (`ray_hits_aabb`, `pkt.row_spans[r]`):** `pkt.row_world_bounds(r)` tests `(lo - pad)..=(hi + pad)` (`pad = 1.5 * tol_mm`) first; only surviving rows inspect their `O(1)` `sp.indices()`, `sp.strokes()`, `sp.markers()`, and GPU NURBS spans.
- **Möller–Trumbore triangles, skew-ray segments, and NURBS (`ray_triangle_t`, `ray_segment_hit`, `ray_pick_nurbs_row`):** Solves `o + t d = a + u e1 + v e2` on mesh triangles, clamps `u` on curve strokes within `tol_mm` (`9 px`), and evaluates coarse `pkt.nurbs` curve segments (`n <= 8`) and `6 × 6` surface quads on demand.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/packet_cull.rs:126:145"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/hover.rs:148:212"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/object_drag.rs:222:262"
```

`slide_plane` keeps drags on `doc.cplane` when `|fwd · z| >= 0.18` (above `10.4°`) and switches to `WorldXZ` or `WorldYZ` near the horizon. During active drags, `collect_ray_nearest` uses `ray_hits_aabb` + `RowSpan` to test `Near` strokes and NURBS spans only on rows pierced by the cursor ray, and `resolve_target` evaluates all 7 `SnapKind` tiers inside `12 px`.

### 8-corner screen-AABB culling, `Window`/`Crossing` marquee, Jordan `Lasso`, and `O(N)` `apply_selection_set` (`crates/ui-egui/src/packet_cull.rs:10:28`, `crates/ui-egui/src/box_select.rs:117:155`, `crates/ui-egui/src/box_select.rs:157:274`, `crates/ui-egui/src/lasso.rs:32:50`, `crates/ui-egui/src/lasso.rs:123:139`, `crates/ui-egui/src/controls.rs:149:171`)

![Window vs Liang-Barsky Crossing marquee selection and dyadic-decimated Jordan even-odd Lasso](../screenshots/tutorials/explain-09-marquee-lasso.png)

```rust
--8<-- "laika_viewer/crates/ui-egui/src/packet_cull.rs:10:28"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/box_select.rs:117:155"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/box_select.rs:157:274"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/lasso.rs:32:50"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/lasso.rs:123:139"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/controls.rs:149:171"
```

- **`O(1)` 8-corner screen-AABB pre-filter (`project_row_screen_aabb`):** Projects the 8 world AABB corners of row `r` to `[b_lo, b_hi]`. `select_entities_in_box` skips disjoint rows immediately and trivially accepts rows whose projected AABB lies inside `[min, max]` when `sec.is_none()`, avoiding per-vertex and `visit_nurbs_marquee` work on nearly every object in `10,000+` entity scenes.
- **Boundary rows (`Window`, `Crossing`, `Lasso`):** Straddling rows test `RowSpan` vertices, markers, strokes, and `visit_nurbs_marquee` samples (`all_in` for left-to-right `Window`; Liang–Barsky `segment_intersects_rect` and `in_tri(ctr, a, b, c)` for right-to-left `Crossing`; dyadic-decimated `4,096`-vertex `point_in_polygon_even_odd` after AABB rejection in `LassoState`).
- **`O(N)` selection updates (`apply_selection_set`):** Deduplicates `Shift`-added IDs and filters `Ctrl`-removed IDs with `HashSet<EntityId>` instead of quadratic `Vec::contains` scans.

### Mouse vs touch Gumball, `GizmoNumberBox`, and pinch rollback (`crates/ui-egui/src/touch.rs:106:154`)

![8 px mouse vs 18 px mobile fingertip 3D Gumball hit cylinders, GizmoNumberBox, and 2-finger pinch cancellation](../screenshots/tutorials/explain-09-touch-gumball.png)

```rust
--8<-- "laika_viewer/crates/ui-egui/src/touch.rs:106:154"
```

- **Dual hit apertures:** Mouse clicks test `Gizmo::hit_handle` (`GRAB_PX = 8 px`), while a first touch tests `Gizmo::hit_handle_touch` (`TOUCH_GRAB_PX = 18 px`) in `TouchState::step_gizmo` before camera orbit.
- **Tap-to-type `GizmoNumberBox`:** Releasing one finger within `12.0 pt` and `300.0 ms` emits `GizmoTap`, opening `GizmoNumberBox` clamped to `vp_rect.right() - 276.0` while `keys.rs` calls `surrender_focus(cmd_id)`.
- **2-finger pinch rollback:** A second finger touching down mid-drag emits `TouchAction::GizmoCancel`, restoring `initial_xforms` via `GizmoDragSession::cancel` and entering 2-finger pan and zoom.

### `ViewportTarget` encoder, `O(1)` label anchors, and desktop launcher (`crates/ui-egui/src/viewport.rs:52:95`, `crates/ui-egui/src/viewport.rs:162:251`, `crates/ui-egui/src/stage_ext.rs:263:277`, `crates/ui-egui/src/workbench.rs:238:264`, `apps/laika-viewer/src/main.rs:39:93`)

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport.rs:52:95"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport.rs:162:251"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/stage_ext.rs:263:277"
```

```rust
--8<-- "laika_viewer/crates/ui-egui/src/workbench.rs:238:264"
```

```rust
--8<-- "laika_viewer/apps/laika-viewer/src/main.rs:39:93"
```

`ViewportTarget::new` wires both `scene_gpu.bind_group_layout()` and `scene_gpu.nurbs_bind_group_layout()` into `AsyncPicker::new` so `19 × 19` `Rg32Uint` GPU picks hit untessellated NURBS surfaces and curves alongside meshes. `encode_and_submit` records 6 ordered passes into one `wgpu::CommandEncoder` when `frame_signature` changes and calls `self.ssao.release_if_idle(&self.rd.device)` whenever post-processing is off. `LaikaWorkbench::ui` passes `Some(&vp.cached_packet)` to `paint_cad_text` and `paint_fallback_cad_text` so `entity_label_anchor_mm` reads `p.row_world_bounds(row)` in `O(1)` via `doc.row_of(id)`. `apps/laika-viewer/src/main.rs` parses scene paths alongside `--lit`, `--arctic`, `--edl`, `--point-size`, `--cmd`, and 4-frame `--capture <out.png>`.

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

### Step 9 · `crates/ui-egui/src/layer_rollup.rs`

Builds the `O(N)` `LayerRollup` index of root/child layers, direct record row lists, visibility/lock/selection maps, and memoized subtree object counts.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_rollup.rs"
```

### Step 10 · `crates/ui-egui/src/layer_widgets.rs`

Paints vector tree arrows, visibility bulbs, padlocks, and the `Faces`/`Edges` RGB swatch popup in `draw_color_swatch_popup`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_widgets.rs"
```

### Step 11 · `crates/ui-egui/src/layer_actions.rs`

Queues layer context-menu edits and inline renames into `Vec<LayerAction>` and renders viewport-virtualized `first..last` object rows in `draw_layer_object_rows`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_actions.rs"
```

### Step 12 · `crates/ui-egui/src/layer_graph.rs`

Draws the virtualized `Graph · N edges` table via `ScrollArea::show_rows` and `O(1)` `record_by_guid` lookups, and applies `LayerAction` mutations onto `Document`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_graph.rs"
```

### Step 13 · `crates/ui-egui/src/layers_panel.rs`

Mounts the collapsible right-side hierarchical `Layers` panel (`depth <= 12`) backed by `LayerRollup` in `show_right_layers_panel`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layers_panel.rs"
```

### Step 14 · `crates/ui-egui/src/packet_cull.rs`

Provides `O(1)` 8-corner `project_row_screen_aabb` projection, GPU NURBS `ray_pick_nurbs_row` and `visit_nurbs_marquee` evaluators, `slide_plane`, and `paint_sub_target_edge`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/packet_cull.rs"
```

### Step 15 · `crates/ui-egui/src/picking.rs`

Implements `pointer_ray`, camera-anchored `project_world_to_viewport`, `ray_hits_aabb`, and `RowSpan`-indexed CPU `ray_pick_packet` over triangles, strokes, markers, and NURBS.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/picking.rs"
```

### Step 16 · `crates/ui-egui/src/controls.rs`

Allocates offscreen viewport textures, routes sub-object click filters, paints `F10` `ControlNet` grips, and updates selections in `O(N)` via `HashSet` in `apply_selection_set`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/controls.rs"
```

### Step 17 · `crates/ui-egui/src/hover.rs`

Collects unselected `RowSpan`-indexed static and AABB-culled ray-nearest `OSnap` candidates (including GPU NURBS curves) and paints square `paint_osnap_badge` markers.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/hover.rs"
```

### Step 18 · `crates/ui-egui/src/object_drag.rs`

Drives live `slide_plane` translations for objects and `F10` grips with 7-tier `OSnap` and single-entry undo commits in `ObjectDragState`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/object_drag.rs"
```

### Step 19 · `crates/ui-egui/src/box_select.rs`

Implements left-to-right `Window` and right-to-left Liang–Barsky `Crossing` marquee selection with `O(1)` 8-corner screen-AABB trivial accept/reject in `BoxSelectState`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/box_select.rs"
```

### Step 20 · `crates/ui-egui/src/lasso.rs`

Samples freehand `LassoState` polygons with dyadic decimation at `4_096` vertices and classifies AABB-filtered `RowSpan` and NURBS hits via `point_in_polygon_even_odd`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/lasso.rs"
```

### Step 21 · `crates/ui-egui/src/number_box.rs`

Applies `GizmoDrag` deltas with single-step undo rollback in `GizmoDragSession` and renders the floating `GizmoNumberBox`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/number_box.rs"
```

### Step 22 · `crates/ui-egui/src/touch.rs`

Tracks multi-touch 3D Gumball drags, taps, 2-finger `GizmoCancel` pinch handoffs, orbit, pan, and double-tap fit in `TouchState`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/touch.rs"
```

### Step 23 · `crates/ui-egui/src/viewport_input.rs`

Sequences touch, Gumball, `Lasso`, `CPlane` drag, marquee, orbit/zoom, and async click picking inside `ViewportTarget::handle_input`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport_input.rs"
```

### Step 24 · `crates/ui-egui/src/stage_ext.rs`

Defines `StageIntegration`, the 64-bit `frame_signature` dirty hasher, `sync_packet` fast-path instance updates, `harvest_pick`, and `O(1)` `entity_label_anchor_mm`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/stage_ext.rs"
```

### Step 25 · `crates/ui-egui/src/viewport.rs`

Owns the HiDPI `(Rgba8Unorm, Depth32Float)` offscreen `ViewportTarget` textures, binds NURBS picking layouts, releases idle SSAO targets, and submits `encode_and_submit`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport.rs"
```

### Step 26 · `crates/ui-egui/src/web_io.rs`

Bridges native file drops and `wasm32` multi-file `<input>` / `Blob` downloads, including batched Potree 2.0 octree imports.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/web_io.rs"
```

### Step 27 · `crates/ui-egui/src/web_capture.rs`

Captures `view.screenshot` PNGs via headless `RenderDevice` on native targets and `256`-byte-aligned `MAP_READ` buffers on `wasm32`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/web_capture.rs"
```

### Step 28 · `crates/ui-egui/src/workbench.rs`

Implements `LaikaWorkbench` (`eframe::App`), command dispatch, `Layers` synchronization, `cached_packet`-backed label overlays, and `1:1` WebGPU DPR scaling in `raw_input_hook`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/workbench.rs"
```

### Step 29 · `crates/ui-egui/src/lib.rs`

Wires all `27` `ui-egui` modules plus `tests_select_drag` and re-exports `LaikaWorkbench`, `ViewportTarget`, `UiState`, and `StageIntegration`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/lib.rs"
```

### Step 30 · `crates/ui-egui/src/tests_select_drag.rs`

Tests `Window`/`Crossing` marquee hits, single-undo `CPlane` dragging, `18 px` mobile touch Gumball drags, `GizmoNumberBox`, and 2-finger pinch rollback.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/tests_select_drag.rs"
```

### Step 31 · `apps/laika-viewer/Cargo.toml`

Defines the native `laika-viewer` binary linking `model`, `doc`, `io`, `engine`, `ui-egui`, and `eframe`'s `wgpu`/`wayland`/`x11` backends.

```toml
--8<-- "laika_viewer/apps/laika-viewer/Cargo.toml"
```

### Step 32 · `apps/laika-viewer/src/main.rs`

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

??? tip "Answer"
    Dedicated `(Rgba8Unorm, Depth32Float)` textures decouple Reverse-Z depth clearing, depth-sampled post passes (EDL, GTAO, and `ribbon.wgsl`), and `frame_signature` caching (`0` passes when idle) from OS and browser swapchain formats.

## Validation

Run `cargo clippy -p laika-viewer-ui-egui -p laika-viewer --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, `cargo xtest -p laika-viewer-ui-egui -p laika-viewer`, and `cargo check -p laika-viewer-ui-egui -p laika-viewer --target wasm32-unknown-unknown`.

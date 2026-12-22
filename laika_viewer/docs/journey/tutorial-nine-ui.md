# Tutorial 9 · Interactive egui workbench, Command Dock, Layers tree and 3D gestures

## Goal

Build `laika-viewer-ui-egui` and `apps/laika-viewer` (`39` files), adding `LaikaWorkbench`, the `30 px` `Command:` dock, the virtualized `Layers` tree, `RowSpan`-indexed CPU/GPU picking, `OSnap` dragging, 8-corner screen-AABB marquee and lasso selection, per-copy picking of instance arrays, and the 13-handle 3D Gumball.

![Showcase pavilion rendered into ViewportTarget with cross-lapped timber Elements, selected beam highlight, and live 3D Gumball](../screenshots/tutorials/t09.png)

## How it works

`LaikaWorkbench` (`eframe::App`) separates serializable UI state from GPU and kernel resources while keeping `10,000+` object scenes at sub-millisecond UI frame times across the desktop binary (`apps/laika-viewer`), the WebGPU bundle ([Tutorial 13](tutorial-twelve-web.md)), and JSON inspection:

- **Serializable state and typography (`state.rs`, `fonts.rs`, `theme.rs`):** `UiState` stores `serde`-serializable panel flags, `command_input`, `64`-line `history`, and Gumball state; `fonts.rs` embeds `60 KB` of `Noto Sans` subsets and `theme.rs` applies `ThemeTokens`.
- **Window layout (`panel_layout.rs`):** `UiState::layout` holds the side and size of each panel, so the dividers and titles only change plain data and the panels read their size from it on the next frame. `whole_pixels` rounds each size to screen pixels, so a divider looks the same wherever a panel ends.
- **Tree look (`tree_view.rs`):** `Layers` and `Graph` share one title bar, header and row style. `Branch` remembers at which levels more rows follow, so the connecting lines end at the last child, also when only the visible rows are drawn.
- **Minimal chrome, verb tables, and keyboard handoff (`completion_verbs.rs`, `completion.rs`, `keys.rs`, `command_dock.rs`, `dock_popup.rs`):** Only the 3D canvas and `30 px` `Command:` bar show at startup; typing any command character on the canvas focuses `Command:` on the same frame with ghost completion across `CLASSIC_VERBS`, `118` `COMMANDS`, and `StageIntegration::extra_verbs`. The right end of the bar names the selected object (`selection_label`), so no label covers the model.
- **`O(N)` `LayerRollup` and virtualized `Layers` / `Graph` rows (`layer_rollup.rs`, `layer_widgets.rs`, `layer_actions.rs`, `layer_graph.rs`, `layers_panel.rs`):** `LayerRollup::build` precomputes hierarchy, subtree counts, and visibility/lock/selection maps in one `O(N)` pass; `draw_layer_object_rows` virtualizes `first..last` clipped rows with exact top/bottom spacers, and `draw_graph_section` pairs `ScrollArea::show_rows` with `O(1)` `doc.record_by_guid` lookups.
- **`RowSpan` picking and 8-corner screen-AABB culling (`packet_cull.rs`, `picking.rs`, `controls.rs`, `hover.rs`, `object_drag.rs`, `box_select.rs`, `lasso.rs`):** `picking.rs` unprojects viewport rays onto `L3` `laika_viewer_doc::ray_pick` (`ray_pick_packet`, `ray_hits_aabb`), `packet_cull.rs` projects 8-corner world AABBs in `O(1)` for marquee/snap culling and evaluates coarse GPU NURBS spans on demand, and `apply_selection_set` merges `Shift`/`Ctrl` sets in `O(N)` via `HashSet<EntityId>`.
- **`FrameComposer` viewport, `StageIntegration`, and touch Gumball (`gizmo_session.rs`, `number_box.rs`, `touch.rs`, `viewport_input.rs`, `viewport_sync.rs`, `stage_ext.rs`, `viewport.rs`, `workbench.rs`):** `ViewportTarget` orchestrates `FrameComposer` and cropped `19 × 19` `AsyncPicker`, `viewport_sync.rs` skips stationary frames via `frame_signature` and refreshes instance transforms in place, `StageIntegration` decouples Stage decks (`show_stage`, `paint_cad_text`, `try_command`, `extra_verbs`), and `GizmoDragSession` pairs `8 px` mouse and `18 px` touch Gumball drags with single-step undo rollback.

## Prerequisites and owned files

Requires [Tutorial 5](tutorial-five-picking.md) and [Tutorial 8](tutorial-eight-commands.md). Owns **39 files** across `crates/ui-egui/` and `apps/laika-viewer/`:

1. `crates/ui-egui/Cargo.toml`
2. `crates/ui-egui/src/state.rs`
3. `crates/ui-egui/src/fonts.rs`
4. `crates/ui-egui/src/theme.rs`
5. `crates/ui-egui/src/panel_layout.rs`
6. `crates/ui-egui/src/tree_view.rs`
7. `crates/ui-egui/src/completion_verbs.rs`
8. `crates/ui-egui/src/completion.rs`
9. `crates/ui-egui/src/keys.rs`
10. `crates/ui-egui/src/command_dock.rs`
11. `crates/ui-egui/src/dock_popup.rs`
12. `crates/ui-egui/src/layer_rollup.rs`
13. `crates/ui-egui/src/layer_widgets.rs`
14. `crates/ui-egui/src/layer_actions.rs`
15. `crates/ui-egui/src/layer_graph.rs`
16. `crates/ui-egui/src/layers_panel.rs`
17. `crates/ui-egui/src/packet_cull.rs`
18. `crates/ui-egui/src/picking.rs`
19. `crates/ui-egui/src/controls.rs`
20. `crates/ui-egui/src/hover.rs`
21. `crates/ui-egui/src/object_drag.rs`
22. `crates/ui-egui/src/box_select.rs`
23. `crates/ui-egui/src/lasso.rs`
24. `crates/ui-egui/src/gizmo_session.rs`
25. `crates/ui-egui/src/number_box.rs`
26. `crates/ui-egui/src/touch.rs`
27. `crates/ui-egui/src/viewport_input.rs`
28. `crates/ui-egui/src/viewport_sync.rs`
29. `crates/ui-egui/src/stage_ext.rs`
30. `crates/ui-egui/src/viewport.rs`
31. `crates/ui-egui/src/web_io.rs`
32. `crates/ui-egui/src/web_capture.rs`
33. `crates/ui-egui/src/workbench.rs`
34. `crates/ui-egui/src/lib.rs`
35. `crates/ui-egui/src/tests_select_drag.rs`
36. `apps/laika-viewer/Cargo.toml`
37. `apps/laika-viewer/src/main.rs`
38. `crates/ui-egui/src/tests_array_select.rs`
39. `crates/ui-egui/src/tests_panel_layout.rs`

### Append-only checkpoint slice (`Stage 09`)

Append `"crates/ui-egui"`, `"apps/laika-viewer"`, `egui`/`eframe` `=0.34.3`, and the `wasm32` DOM bindings to root `Cargo.toml`, and append `pub use laika_viewer_ui_egui as ui;` to `src/lib.rs`:

```toml
# Append to [workspace].members in root Cargo.toml:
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

# Append to [dependencies] in root Cargo.toml:
laika-viewer-ui-egui.workspace = true
```

```rust
// Append to root src/lib.rs (not crates/*/src/lib.rs):
pub use laika_viewer_ui_egui as ui;
```

## Core code walkthrough

Each code block below is a read-only excerpt that explains an idea. Type the full files in **Build**.

### `O(N)` `LayerRollup` and virtualized `Layers` / `Graph` rows (`crates/ui-egui/src/layer_rollup.rs:16:98`, `crates/ui-egui/src/layers_panel.rs:39:157`, `crates/ui-egui/src/layer_actions.rs:174:257`, `crates/ui-egui/src/layer_graph.rs:18:95`)

![O(N) LayerRollup lamp/lock propagation and viewport-clipped virtualized rows](../screenshots/tutorials/explain-09-virtual-layers.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 16–98 of `crates/ui-egui/src/layer_rollup.rs`. Type the full file in [Step 12 · `layer_rollup.rs`](#step-12-cratesui-eguisrclayer_rolluprs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_rollup.rs:16:98"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 39–157 of `crates/ui-egui/src/layers_panel.rs`. Type the full file in [Step 16 · `layers_panel.rs`](#step-16-cratesui-eguisrclayers_panelrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layers_panel.rs:39:157"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 174–257 of `crates/ui-egui/src/layer_actions.rs`. Type the full file in [Step 14 · `layer_actions.rs`](#step-14-cratesui-eguisrclayer_actionsrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_actions.rs:174:257"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 18–95 of `crates/ui-egui/src/layer_graph.rs`. Type the full file in [Step 15 · `layer_graph.rs`](#step-15-cratesui-eguisrclayer_graphrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_graph.rs:18:95"
```

The panel lists only layers and their objects. Joint, cut and drill outlines belong to the elements themselves, so typing `Element Features` in the command line is the way to show them.

To keep `10,000+` object scenes responsive when `Layers` is open, `show_right_layers_panel` caches `Rc<LayerRollup>` keyed by `self.doc.revision`, computing `vis_map`, `lock_map`, `sel_set`, and subtree `(total, selectable, selected)` `LayerStats` in one `O(N)` pass without cloning `EntityRecord`s. Inside each expanded layer, `draw_layer_object_rows` computes the visible `[first..last]` index window from `(clip - y0) / row_h`, allocates exact top (`first * row_h`) and bottom (`(len - last) * row_h`) spacer rects, and lays out widgets only for visible rows. `draw_graph_section` likewise caches `Rc<[(String, String)]>` by revision, uses `ScrollArea::show_rows`, and resolves edge endpoints in `O(1)` via `doc.record_by_guid`.

### `RowSpan` CPU ray picking, GPU NURBS spans, `slide_plane`, and `OSnap` (`crates/ui-egui/src/picking.rs:6:45`, `crates/ui-egui/src/packet_cull.rs:83:102`, `crates/ui-egui/src/packet_cull.rs:148:211`, `crates/ui-egui/src/hover.rs:73:179`, `crates/ui-egui/src/object_drag.rs:223:259`)

![3D Kay-Kajiya AABB slab culling, Möller-Trumbore ray-triangle hit, and horizon-safe slide_plane switch](../screenshots/tutorials/explain-09-ui.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 6–45 of `crates/ui-egui/src/picking.rs`. Type the full file in [Step 18 · `picking.rs`](#step-18-cratesui-eguisrcpickingrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/picking.rs:6:45"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 83–102 of `crates/ui-egui/src/packet_cull.rs`. Type the full file in [Step 17 · `packet_cull.rs`](#step-17-cratesui-eguisrcpacket_cullrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/packet_cull.rs:83:102"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 148–211 of `crates/ui-egui/src/packet_cull.rs`. Type the full file in [Step 17 · `packet_cull.rs`](#step-17-cratesui-eguisrcpacket_cullrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/packet_cull.rs:148:211"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 73–179 of `crates/ui-egui/src/hover.rs`. Type the full file in [Step 20 · `hover.rs`](#step-20-cratesui-eguisrchoverrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/hover.rs:73:179"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 223–259 of `crates/ui-egui/src/object_drag.rs`. Type the full file in [Step 21 · `object_drag.rs`](#step-21-cratesui-eguisrcobject_dragrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/object_drag.rs:223:259"
```

`picking.rs` unprojects CSS pointer coordinates through `doc.camera.screen_ray_mm` (`pointer_ray`), projects camera-anchored world points (`project_world_to_viewport`), and re-exports `L3` `laika_viewer_doc::ray_pick` (`ray_pick_packet`, `ray_hits_aabb`, `ray_segment_hit`, `ray_triangle_t`). `slide_plane` keeps drags on `doc.cplane` when `|fwd · z| >= 0.18` (above `10.4°`) and switches to `WorldXZ` or `WorldYZ` near the horizon. During active drags, `collect_packet_snaps` rejects off-screen rows via `project_row_screen_aabb` (`48 px` guard band), `collect_ray_nearest` tests `Near` strokes and NURBS curve spans only on rows pierced by `ray_hits_aabb`, and `resolve_target` evaluates all 7 `SnapKind` tiers inside `12 px`.

### 8-corner screen-AABB culling, `Window`/`Crossing` marquee, Jordan `Lasso`, and `O(N)` `apply_selection_set` (`crates/ui-egui/src/packet_cull.rs:13:31`, `crates/ui-egui/src/box_select.rs:118:156`, `crates/ui-egui/src/box_select.rs:158:276`, `crates/ui-egui/src/lasso.rs:32:50`, `crates/ui-egui/src/lasso.rs:123:139`, `crates/ui-egui/src/controls.rs:169:209`)

![Window vs Liang-Barsky Crossing marquee selection and dyadic-decimated Jordan even-odd Lasso](../screenshots/tutorials/explain-09-marquee-lasso.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 13–31 of `crates/ui-egui/src/packet_cull.rs`. Type the full file in [Step 17 · `packet_cull.rs`](#step-17-cratesui-eguisrcpacket_cullrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/packet_cull.rs:13:31"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 118–156 of `crates/ui-egui/src/box_select.rs`. Type the full file in [Step 22 · `box_select.rs`](#step-22-cratesui-eguisrcbox_selectrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/box_select.rs:118:156"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 158–276 of `crates/ui-egui/src/box_select.rs`. Type the full file in [Step 22 · `box_select.rs`](#step-22-cratesui-eguisrcbox_selectrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/box_select.rs:158:276"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 32–50 of `crates/ui-egui/src/lasso.rs`. Type the full file in [Step 23 · `lasso.rs`](#step-23-cratesui-eguisrclassors).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/lasso.rs:32:50"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 123–139 of `crates/ui-egui/src/lasso.rs`. Type the full file in [Step 23 · `lasso.rs`](#step-23-cratesui-eguisrclassors).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/lasso.rs:123:139"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 169–209 of `crates/ui-egui/src/controls.rs`. Type the full file in [Step 19 · `controls.rs`](#step-19-cratesui-eguisrccontrolsrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/controls.rs:169:209"
```

- **`O(1)` 8-corner screen-AABB pre-filter (`project_row_screen_aabb`):** Projects the 8 world AABB corners of row `r` to `[s_lo, s_hi]`. `select_entities_in_box` skips disjoint rows immediately and trivially accepts rows whose projected AABB lies inside `[min, max]` when `sec.is_none()`, avoiding per-vertex and `visit_nurbs_marquee` work on interior and exterior objects in `10,000+` entity scenes.
- **Boundary rows (`Window`, `Crossing`, `Lasso`):** Straddling rows test `RowSpan` vertices, markers, strokes, and `visit_nurbs_marquee` samples (`all_in` for left-to-right `Window`; Liang–Barsky `segment_intersects_rect` and `in_tri(ctr, a, b, c)` for right-to-left `Crossing`; dyadic-decimated `4,096`-vertex `point_in_polygon_even_odd` after AABB rejection in `LassoState`).
- **`O(N)` selection updates (`apply_selection_set`):** Deduplicates `Shift`-added IDs and filters `Ctrl`-removed IDs in linear time with `HashSet<EntityId>`.

### `GizmoDragSession`, mouse vs touch Gumball, `GizmoNumberBox`, and pinch rollback (`crates/ui-egui/src/gizmo_session.rs:18:110`, `crates/ui-egui/src/touch.rs:106:154`)

![8 px mouse vs 18 px mobile fingertip 3D Gumball hit cylinders, GizmoNumberBox, and 2-finger pinch cancellation](../screenshots/tutorials/explain-09-touch-gumball.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 18–110 of `crates/ui-egui/src/gizmo_session.rs`. Type the full file in [Step 24 · `gizmo_session.rs`](#step-24-cratesui-eguisrcgizmo_sessionrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/gizmo_session.rs:18:110"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 106–154 of `crates/ui-egui/src/touch.rs`. Type the full file in [Step 26 · `touch.rs`](#step-26-cratesui-eguisrctouchrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/touch.rs:106:154"
```

- **Drift-free single-undo drags (`GizmoDragSession`):** Captures `initial_xforms` on `begin`, opens one undo snapshot and records the first `update`, then applies `delta * base` through undo-free `Document::place_xforms` previews (no per-frame history ops, cached world rows stay exact, and only the moved rows and their session subtrees are marked for the next refresh and upload), records the final pose in `finish` on release so redo replays the whole drag, and restores the pre-drag state on `Esc` or `cancel`. Direct object drags (`object_drag.rs`) preview the same way and record one `transform_entities` step on release.
- **Dual hit apertures and `GizmoNumberBox`:** Mouse clicks test `Gizmo::hit_handle` (`GRAB_PX = 8 px`), while a first touch tests `Gizmo::hit_handle_touch` (`TOUCH_GRAB_PX = 18 px`) in `TouchState::step_gizmo` before camera orbit; releasing one finger within `12.0 pt` and `300.0 ms` emits `GizmoTap` to open `GizmoNumberBox`.
- **2-finger pinch rollback:** A second finger touching down mid-drag emits `TouchAction::GizmoCancel`, calling `GizmoDragSession::cancel` before entering 2-finger pan and zoom.

### `FrameComposer` viewport, `StageIntegration`, `O(1)` label anchors, and desktop launcher (`crates/ui-egui/src/viewport.rs:52:94`, `crates/ui-egui/src/viewport.rs:157:192`, `crates/ui-egui/src/viewport_sync.rs:114:159`, `crates/ui-egui/src/stage_ext.rs:12:43`, `crates/ui-egui/src/stage_ext.rs:99:113`, `crates/ui-egui/src/workbench.rs:210:258`, `apps/laika-viewer/src/main.rs:39:94`)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 52–94 of `crates/ui-egui/src/viewport.rs`. Type the full file in [Step 30 · `viewport.rs`](#step-30-cratesui-eguisrcviewportrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport.rs:52:94"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 157–192 of `crates/ui-egui/src/viewport.rs`. Type the full file in [Step 30 · `viewport.rs`](#step-30-cratesui-eguisrcviewportrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport.rs:157:192"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 114–159 of `crates/ui-egui/src/viewport_sync.rs`. Type the full file in [Step 28 · `viewport_sync.rs`](#step-28-cratesui-eguisrcviewport_syncrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport_sync.rs:114:159"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 12–43 of `crates/ui-egui/src/stage_ext.rs`. Type the full file in [Step 29 · `stage_ext.rs`](#step-29-cratesui-eguisrcstage_extrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/stage_ext.rs:12:43"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 99–113 of `crates/ui-egui/src/stage_ext.rs`. Type the full file in [Step 29 · `stage_ext.rs`](#step-29-cratesui-eguisrcstage_extrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/stage_ext.rs:99:113"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 210–258 of `crates/ui-egui/src/workbench.rs`. Type the full file in [Step 33 · `workbench.rs`](#step-33-cratesui-eguisrcworkbenchrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/workbench.rs:210:258"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 39–94 of `apps/laika-viewer/src/main.rs`. Type the full file in [Step 37 · `main.rs`](#step-37-appslaika-viewersrcmainrs).

```rust
--8<-- "laika_viewer/apps/laika-viewer/src/main.rs:39:94"
```

`ViewportTarget::new` constructs `FrameComposer` and wires both `composer.gpu.bind_group_layout()` and `composer.gpu.nurbs_bind_group_layout()` into `AsyncPicker::new`. When `frame_signature` changes or a pick is queued, `encode_and_submit` delegates the Reverse-Z CAD pass pipeline to `self.composer.encode_cad_frame` and appends `self.picker.encode_if_pending` in one `wgpu::CommandEncoder`. In `viewport_sync.rs`, `sync_packet` updates the changed `InstanceRow`s in place whenever `geom_revision` is unchanged (a click only calls `doc.touch_flags()`: the refresh finds the selection change itself, and `SceneGpu::upload` writes only those rows) and exposes `draw_passive_rect` for Stage's left 3D pane. `StageIntegration` (`show_stage`, `paint_cad_text`, `try_command`, `extra_verbs`) lets `LaikaWorkbench` host Stage decks, intercept `Stage <deck>` commands, and surface `Stage` option chips without coupling `ui-egui` to `laika-viewer-stage`, while `entity_label_anchor_mm` reads `p.row_world_bounds(row)` in `O(1)`. `apps/laika-viewer/src/main.rs` parses scene paths alongside `--lit`, `--arctic`, `--edl`, `--point-size`, `--cmd`, and 4-frame `--capture <out.png>`.

### Picking one copy of an instance array (`crates/ui-egui/src/viewport_sync.rs:161:176`, `crates/ui-egui/src/controls.rs:64:78`, `crates/ui-egui/src/hover.rs:39:71`)

Every copy of an instance array is its own packet row with a tagged pick slot ([Tutorial 6](tutorial-six-document.md)). A harvested pick is resolved against the packet's `array_rows` before anything else reads it, so a copy hit arrives as `PickHit { entity: array, index: Some(k) }`.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 161–176 of `crates/ui-egui/src/viewport_sync.rs`. Type the full file in [Step 28 · `viewport_sync.rs`](#step-28-cratesui-eguisrcviewport_syncrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport_sync.rs:161:176"
```

The selection rules follow the existing object rules, one level down:

- **Click** selects the copy under the cursor alone (`SelectionState::select_copy`); **Shift+click** adds or removes it (`toggle_copy`); a click on empty space clears copies and objects.
- **Double-click** selects the whole array: the second click of a double-click is queued with `last_click_whole`, and its hit drops the copy index. Shift+double-click adds the whole array.
- **Hover** highlights only the copy under the cursor (`hovered_copy`), written straight to the GPU rows by `refresh_copy_flags` like object hover.
- **Window, Crossing and lasso** select the copies they enclose or cross: a copy row resolves through `ScenePacket::pick_target`, and `apply_selection_set` keeps objects and copies apart.
- **Gumball and typed values** move the selected copies (`GizmoDragSession::initial_copies`, `Document::place_copies`) in one undo step. Dragging a copy directly by its body is not supported; drag the whole array (double-click) or use the Gumball.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 64–78 of `crates/ui-egui/src/controls.rs`. Type the full file in [Step 19 · `controls.rs`](#step-19-cratesui-eguisrccontrolsrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/controls.rs:64:78"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 39–71 of `crates/ui-egui/src/hover.rs`. Type the full file in [Step 20 · `hover.rs`](#step-20-cratesui-eguisrchoverrs).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/hover.rs:39:71"
```

## Build

### Step 1 · `crates/ui-egui/Cargo.toml`

Pins `egui`, `egui-wgpu`, and `eframe` `=0.34.3` with `wgpu 29`, gating `web-sys` under `wasm32` and `wayland`/`x11` under Linux.

```toml
--8<-- "laika_viewer/crates/ui-egui/Cargo.toml"
```

### Step 2 · `crates/ui-egui/src/state.rs`

Defines `serde`-serializable `UiState` with panel flags, `64`-line `history`, `preparing_scene`, Stage target state, and Gumball highlight precedence in `highlighted_gizmo_handle`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/state.rs"
```

### Step 3 · `crates/ui-egui/src/fonts.rs`

Embeds `NotoSans-Regular`, `NotoSansSymbols`, and `NotoSansSymbols2` subsets (`60 KB` total) across `Proportional` and `Monospace` font families.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/fonts.rs"
```

### Step 4 · `crates/ui-egui/src/theme.rs`

Maps `ThemeTokens` into `Visuals::light()` with a non-blinking `1 px` caret, and defines the one text size, row height, margin and cell gap that every panel shares, so their texts and icons line up. `IconGrid` draws every icon on whole screen pixels, so icons keep one size and sharp lines at any screen scaling.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/theme.rs"
```

### Step 5 · `crates/ui-egui/src/panel_layout.rs`

Stores the sides and sizes of the `Layers` panel and the command line in `PanelLayout`, and draws the divider lines (resize, hide, open) and lets the panel titles move them. `paint_hairline` fills exactly one row or column of pixels inside the panel, because the 3D view is painted later and would cover a line outside it.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/panel_layout.rs"
```

### Step 6 · `crates/ui-egui/src/tree_view.rs`

Draws the shared look of the `Layers` tree and the `Graph` table: title bar, column titles, rows of alternating colour, and the lines from a row to its parent (`Branch`).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/tree_view.rs"
```

### Step 7 · `crates/ui-egui/src/completion_verbs.rs`

Declares the static `CLASSIC_VERBS` table and zero-allocation clickable option-chip slices (`OPT_ARCTIC`, `OPT_LAYERS`, `OPT_CLIP`, ...) for the Command Dock.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/completion_verbs.rs"
```

### Step 8 · `crates/ui-egui/src/completion.rs`

Matches `CLASSIC_VERBS`, `StageIntegration` `ExtraVerb`s, `118` dotted `COMMANDS`, and sub-options in `completion_choices`, `active_option_chips`, and `resolve_submitted_line`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/completion.rs"
```

### Step 9 · `crates/ui-egui/src/keys.rs`

Dispatches canvas shortcuts (`F`, `A`, `H`, `S`, `F10`), undo/redo, delete, and same-frame printable keystroke focus handoff to `Command:`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/keys.rs"
```

### Step 10 · `crates/ui-egui/src/command_dock.rs`

Renders the `30 px` bottom `Command:` bar, expandable history log, option chips, and `TextEdit` input in `show_bottom_command_dock`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/command_dock.rs"
```

### Step 11 · `crates/ui-egui/src/dock_popup.rs`

Paints the muted inline completion suffix in `paint_inline_ghost`, handles arrow/tab navigation, anchors `draw_completion_popup` above `dock_top`, and writes the name of the selected object or the number of selected objects in `selection_label`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/dock_popup.rs"
```

### Step 12 · `crates/ui-egui/src/layer_rollup.rs`

Builds the `O(N)` `LayerRollup` index of root/child layers, direct record row lists, visibility/lock/selection maps, and memoized subtree `LayerStats`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_rollup.rs"
```

### Step 13 · `crates/ui-egui/src/layer_widgets.rs`

Paints hairline (`1 px`) row icons: tree chevrons, the visibility circle (yellow when shown), the padlock (closed and solid when locked), the colour square (empty until a colour is chosen), and the `Faces`/`Edges` RGB swatch popup in `draw_color_swatch_popup`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_widgets.rs"
```

### Step 14 · `crates/ui-egui/src/layer_actions.rs`

Queues layer context-menu edits and inline renames into `Vec<LayerAction>` and renders viewport-virtualized `first..last` object rows in `draw_layer_object_rows`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_actions.rs"
```

### Step 15 · `crates/ui-egui/src/layer_graph.rs`

Draws the virtualized `Graph · N edges` table via `ScrollArea::show_rows` and `O(1)` `record_by_guid` lookups, and applies `LayerAction` mutations onto `Document`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_graph.rs"
```

### Step 16 · `crates/ui-egui/src/layers_panel.rs`

Mounts the collapsible right-side hierarchical `Layers` panel (`depth <= 12`) backed by revision-cached `Rc<LayerRollup>` in `show_right_layers_panel`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layers_panel.rs"
```

### Step 17 · `crates/ui-egui/src/packet_cull.rs`

Provides `O(1)` 8-corner `project_row_screen_aabb` projection, GPU NURBS `visit_nurbs_marquee` and `collect_ray_nearest` evaluators, `slide_plane`, and `paint_sub_target_edge`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/packet_cull.rs"
```

### Step 18 · `crates/ui-egui/src/picking.rs`

Implements `pointer_ray`, camera-anchored `project_world_to_viewport`, `section_ok`, and re-exports `laika_viewer_doc::ray_pick` primitives.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/picking.rs"
```

### Step 19 · `crates/ui-egui/src/controls.rs`

Computes active Gumball frames, routes sub-object click filters, paints `F10` `ControlNet` grips, and updates selections in `O(N)` via `HashSet` in `apply_selection_set`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/controls.rs"
```

### Step 20 · `crates/ui-egui/src/hover.rs`

Collects screen-AABB-culled `RowSpan` and GPU NURBS `OSnap` candidates in `collect_packet_snaps` and paints square `paint_osnap_badge` markers.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/hover.rs"
```

### Step 21 · `crates/ui-egui/src/object_drag.rs`

Drives live `slide_plane` translations for objects and `F10` grips with 7-tier `OSnap` and single-entry undo commits in `ObjectDragState`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/object_drag.rs"
```

### Step 22 · `crates/ui-egui/src/box_select.rs`

Implements left-to-right `Window` and right-to-left Liang–Barsky `Crossing` marquee selection with `O(1)` 8-corner screen-AABB trivial accept/reject in `BoxSelectState`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/box_select.rs"
```

### Step 23 · `crates/ui-egui/src/lasso.rs`

Samples freehand `LassoState` polygons with dyadic decimation at `4_096` vertices and classifies AABB-filtered `RowSpan` and NURBS hits via `point_in_polygon_even_odd`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/lasso.rs"
```

### Step 24 · `crates/ui-egui/src/gizmo_session.rs`

Tracks pre-drag `Xform`s and custom pivots in `GizmoDragSession`, previewing frames undo-free, recording one undo step per drag, and restoring on `Esc` or pinch cancel.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/gizmo_session.rs"
```

### Step 25 · `crates/ui-egui/src/number_box.rs`

Renders the floating `GizmoNumberBox` beside its 3D handle and commits typed offsets, angles, or scale factors in `commit_number_box`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/number_box.rs"
```

### Step 26 · `crates/ui-egui/src/touch.rs`

Tracks multi-touch 3D Gumball drags, taps, 2-finger `GizmoCancel` pinch handoffs, orbit, pan, and double-tap fit in `TouchState`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/touch.rs"
```

### Step 27 · `crates/ui-egui/src/viewport_input.rs`

Sequences touch, Gumball (`finish` on release), `Lasso`, `CPlane` drag, marquee, orbit/zoom, and async click picking inside `ViewportTarget::handle_input`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport_input.rs"
```

### Step 28 · `crates/ui-egui/src/viewport_sync.rs`

Allocates offscreen `(Rgba8Unorm, Depth32Float)` attachments, hashes `frame_signature`, updates `sync_packet` instances, draws passive Stage rects, and harvests `Rg32Uint` picks.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport_sync.rs"
```

### Step 29 · `crates/ui-egui/src/stage_ext.rs`

Defines `ExtraVerb`, `StageIntegration` (`show_stage`, `paint_cad_text`, `try_command`, `extra_verbs`), `paint_fallback_cad_text`, and `O(1)` `entity_label_anchor_mm`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/stage_ext.rs"
```

### Step 30 · `crates/ui-egui/src/viewport.rs`

Owns `ViewportTarget` (`FrameComposer` + `AsyncPicker`), orchestrating HiDPI sizing, input gestures, `encode_and_submit`, and viewport selection overlays.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport.rs"
```

### Step 31 · `crates/ui-egui/src/web_io.rs`

Bridges native file drops and `wasm32` multi-file `<input>` / `Blob` downloads, including batched Potree 2.0 octree imports.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/web_io.rs"
```

### Step 32 · `crates/ui-egui/src/web_capture.rs`

Captures `view.screenshot` PNGs via headless `RenderDevice` on native targets and `256`-byte-aligned `MAP_READ` buffers on `wasm32`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/web_capture.rs"
```

### Step 33 · `crates/ui-egui/src/workbench.rs`

Implements `LaikaWorkbench` (`eframe::App`), `StageIntegration` command delegation, `pick_viewport`, `Layers` synchronization, and `1:1` WebGPU DPR scaling in `raw_input_hook`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/workbench.rs"
```

### Step 34 · `crates/ui-egui/src/lib.rs`

Wires all `30` `ui-egui` production modules plus `tests_select_drag` and `tests_array_select` and re-exports `LaikaWorkbench`, `ViewportTarget`, `UiState`, `ExtraVerb`, and `StageIntegration`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/lib.rs"
```

### Step 35 · `crates/ui-egui/src/tests_select_drag.rs`

Tests `Window`/`Crossing` marquee hits, single-undo `CPlane` dragging, `18 px` mobile touch Gumball drags, `GizmoNumberBox`, and 2-finger pinch rollback.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/tests_select_drag.rs"
```

### Step 36 · `apps/laika-viewer/Cargo.toml`

Defines the native `laika-viewer` binary linking `model`, `doc`, `io`, `engine`, `ui-egui`, and `eframe`'s `wgpu`/`wayland`/`x11` backends.

```toml
--8<-- "laika_viewer/apps/laika-viewer/Cargo.toml"
```

### Step 37 · `apps/laika-viewer/src/main.rs`

Opens CAD and Potree scenes in a `1360 × 840` desktop window with `--lit`, `--unlit`, `--arctic`, `--edl`, `--point-size`, `--cmd`, and `--capture` flags.

```rust
--8<-- "laika_viewer/apps/laika-viewer/src/main.rs"
```

### Step 38 · `crates/ui-egui/src/tests_array_select.rs`

Tests copy clicks (select, Shift toggle, whole-array hit), Window selection of each copy of a grid, and a Gumball drag that moves only the selected copy and undoes in one step.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/tests_array_select.rs"
```

### Step 39 · `crates/ui-egui/src/tests_panel_layout.rs`

Drags the dividers and titles with simulated pointer events and checks the sizes, the hidden state and the sides, also for tiny windows.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/tests_panel_layout.rs"
```

## Run and observe

Lint, run the `ui-egui` and `laika-viewer` test suites, check `wasm32`, and open the `654`-object floor scene in a native window:

```sh
cargo clippy -p laika-viewer-ui-egui -p laika-viewer --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-ui-egui -p laika-viewer
cargo check -p laika-viewer-ui-egui -p laika-viewer --target wasm32-unknown-unknown
cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- assets/scenes/view_floor.yaml
```

Drag the line above `Command:` upwards to open the history, drag the line beside the `Layers` panel to resize it (or push it to the window edge to hide it), and drag the title `Layers` or the word `Command:` to move that panel to the opposite side. Press `A` for Arctic GTAO, `F` to fit bounds, or type `layer` + `Enter` to inspect `"quarter_0"` and drag timber elements with `OSnap` badges.

## Predict and try

Run the four targeted keyboard, `OSnap`, mobile touch Gumball, and Potree drop tests:

```sh
cargo xtest -p laika-viewer-ui-egui -- canvas_shortcuts_and_type_anywhere --nocapture
cargo xtest -p laika-viewer-ui-egui -- drag_only_osnap_collects_unselected_targets_and_culls_offscreen_rows --nocapture
cargo xtest -p laika-viewer-ui-egui -- mobile_touch_gizmo_drags_handle --nocapture
cargo xtest -p laika-viewer-ui-egui -- dropped_potree2_trio_decodes_octree_and_fits_camera --nocapture
```

- **Focus isolation:** When `gizmo_number_box.is_some()`, `handle_canvas_keys` calls `surrender_focus(cmd_id)` and returns early so typed digits stay inside `GizmoNumberBox`.
- **Touch aperture and pinch rollback:** A touch `14 CSS px` off-axis misses `hit_handle` (`8 px`) but hits `hit_handle_touch` (`18 px`), and a second finger triggers `GizmoCancel` to restore `x = 75.0 mm`.

## Question and answer

**Why does `ViewportTarget` render into dedicated `(Rgba8Unorm, Depth32Float)` offscreen textures via `FrameComposer`?**

??? tip "Answer"
    Dedicated `(Rgba8Unorm, Depth32Float)` attachments keep Reverse-Z depth clearing, depth-sampled post passes (EDL, GTAO, and `ribbon.wgsl`), and `frame_signature` caching (`0` passes when idle) independent of OS and browser swapchain surface formats.

## Validation

Run `cargo clippy -p laika-viewer-ui-egui -p laika-viewer --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, `cargo xtest -p laika-viewer-ui-egui -p laika-viewer`, and `cargo check -p laika-viewer-ui-egui -p laika-viewer --target wasm32-unknown-unknown`.

# Tutorial 9 · Minimal Session Viewer egui interface, Command Dock, and Layers panel

## Goal

Build the `L6` `laika-viewer-ui-egui` crate (`28` modular UI files) together with the `56`-line native `apps/laika-viewer` desktop binary (`30` files total, every file `<= 280` lines)—delivering the clean, minimal Session Viewer CAD interface: full-window 3D canvas opening in crisp **flat unlit CAD color** by default, bundled `Noto Sans` typography, a thin `32 px` white bottom `Command:` bar with inline ghost completion and floating option popups, Rhino-style type-anywhere keyboard handoff, `7-tier` manipulation-only `OSnap` with zero passive hover queries, and an on-demand hierarchical right-side `Layers` panel hidden at startup until requested!

![Showcase pavilion rendered into ViewportTarget with cross-lapped timber Elements, selected beam highlight, and live 3D Gumball](../screenshots/tutorials/t09.png)

## How it works

`UiState` holds only pure serializable view state (`show_toolbar = false`, `show_layers_panel = false`, `show_inspector_panel = false`, `show_command_dock = true`, `command_expanded = false`, `command_input`, `last_command`, `status_line`, bounded `64`-entry `history`, active/hovered Gumball handle, active `OSnap` badge label, and `frames_rendered`). `fonts.rs` embeds `NotoSans-Regular.subset.ttf` and `NotoSansSymbols*.subset.ttf` via `include_bytes!`, while `theme.rs` applies crisp white paper `ThemeTokens` (`#ffffff` dock, `1 px` `#d2d2d2` hairlines, `#c8def5` completion highlight).

At startup, `LaikaWorkbench` shows **only** the full-window 3D `ViewportTarget` (defaulting to crisp flat unlit `DisplayStyle::ShadedEdges` with `lighting = false`) and the thin `32 px` bottom `Command:` bar (`30 px` collapsed strip plus its `1 px` top hairline rule, inline clickable option words, muted inline ghost completion suffix, and a single `+`/`–` history toggle on the far right). Typing any printable command letter directly on the focused canvas hands focus to `Command:` on the very first keystroke and opens the floating completion popup above the bar; typing `layer`, `Layers`, `Layers On`, or `Layers All` opens the hierarchical right-side `Layers` tree with independent parent/child lamps, padlocks, 9-swatch + RGB `Faces`/`Edges` colour popups, inline rename, right-click context menus, expandable child object rows, and a collapsible `Graph · N edges` adjacency table. Moving an idle cursor across the 3D canvas issues **zero passive GPU hover queries** and draws **zero pre-selection boxes**—selection occurs strictly on click, left-to-right Window / right-to-left Crossing box drag, `Select Lasso`, or `Layers` click, while `7-tier` `OSnap` (`End`, `Vtx`, `Mid`, `Cen`, `Perp`, `Near`, `Grid`) activates solely during active object, `F10` control-point, and Gumball manipulation!

![Serializable UiState, offscreen Rgba8Unorm + Depth32Float egui texture registration, and command-driven panels](../screenshots/tutorials/explain-09-ui.png)

## Prerequisites and owned files

Requires [Tutorial 5](tutorial-five-picking.md) and [Tutorial 8](tutorial-eight-commands.md). Owns **30 files** across `crates/ui-egui/` and `apps/laika-viewer/` in bottom-up topological dependency order (every file `<= 280` lines):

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

### Dirty-cached offscreen Reverse-Z + `SsaoPass` viewport (`crates/ui-egui/src/viewport.rs:93:155`)

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport.rs:93:155"
```

`ViewportTarget::draw` hashes camera pose, `doc.revision`, `doc.geom_revision`, `[pw, ph]`, `RenderOptions` (opening in flat unlit `DisplayStyle::ShadedEdges` with `lighting = false` until `A` / `Arctic` or `Shadows` is toggled), and active Gumball state into `frame_signature`: stationary viewports submit **`0` GPU passes**, pure `Xform` drags refresh `ScenePacket` in `O(records)` without re-tessellating solids, and `AsyncPicker::has_pending()` triggers a single GPU `Rg32Uint` pick encode strictly on click while scheduling `12 ms` repaint checks until `map_async` resolves.

### Manipulation-only `7-tier` `OSnap` target resolution (`crates/ui-egui/src/object_drag.rs:223:262`)

```rust
--8<-- "laika_viewer/crates/ui-egui/src/object_drag.rs:223:262"
```

Idle cursor motion in `viewport_input.rs` clears `HoverState` and never runs `OSnap` or hover GPU readbacks. Only while `ObjectDragState` is actively translating selected objects or `F10` control points across `slide_plane` does `resolve_target` combine static unselected `Endpoint`/`Vertex`/`Midpoint`/`Center`/`Perpendicular`/`Grid` candidates with AABB-culled dynamic `Nearest` stroke hits (`collect_ray_nearest`), evaluate `snap_point` across all `7` `SnapKind` tiers inside the `12 px` aperture, and project the amber square marker + dark pill badge (`End`, `Vtx`, `Mid`, `Cen`, `Perp`, `Near`, `Grid`) via camera-anchored coordinates.

### Native `eframe::run_native` launcher with CLI flags & Potree folder support (`apps/laika-viewer/src/main.rs:20:141`)

```rust
--8<-- "laika_viewer/apps/laika-viewer/src/main.rs:20:141"
```

`desktop::run()` parses startup paths and parity flags (`--lit`, `--arctic`, `--edl`, `--point-size`, repeatable `--cmd`, and `--capture`), constructs a fresh `Document::new()` (flat unlit CAD shading by default, `show_layers_panel = false`), routes any CLI path—`.laika` archives, `.yaml` multi-file manifests (`view_floor.yaml`), `.pb`/`.pb.gz`/`.json` sessions, `.obj` meshes, `.xyz`/`.ply` point clouds, or Potree 2.0 `metadata.json` directories—through `open_document_path` / `import_into_document_path` (auto-fitting `doc.camera` to `1360 × 840`), and hands the `Document` to `LaikaWorkbench::new` inside a native `wgpu` window.

## Build

> **Part I — Crate Manifest, Pure `UiState`, Bundled `Noto Sans` & Paper Theme (`Steps 1–4`)**
> Establish the `L6` dependency boundary, JSON-serializable view state, embedded typography, and `ThemeTokens` light sheet before building any interactive widgets.

### Step 1 · `crates/ui-egui/Cargo.toml`

- **What you're building:** `L6` UI manifest pinning `egui`, `egui-wgpu`, and `eframe` (`=0.34.3`) alongside `wgpu 29` and `L0..L5` crates.
- **Key invariant:** Keep `default-features = false` on `eframe` (`features = ["default_fonts", "wgpu"]`) so `crates/ui-egui` compiles cleanly for *both* native desktop and `wasm32-unknown-unknown`.
- **Watch out for:** Matching `egui-wgpu 0.34.3` with `wgpu 29.0` lets `ViewportTarget` borrow the exact `wgpu::Device` and `wgpu::Queue` inside `cc.wgpu_render_state`.

```toml
--8<-- "laika_viewer/crates/ui-egui/Cargo.toml"
```

### Step 2 · `crates/ui-egui/src/state.rs`

- **What you're building:** Pure `#[derive(Serialize, Deserialize)]` `UiState` struct defaulting to a minimal full-window canvas (`show_toolbar = false`, `show_layers_panel = false`, `show_inspector_panel = false`, `show_command_dock = true`).
- **Key invariant:** `AGENTS.md` mandates that `UiState` hold zero geometry or GPU handles so automated tests, WebAssembly (`ui_state_json`), and MCP resources (`laika://ui/state`) can inspect the workbench state as JSON.
- **Watch out for:** `push_log` and `record_command` cap `history` at `64` lines, while `highlighted_gizmo_handle` orders Gumball handle priority cleanly (`active_gizmo_handle` > `gizmo_number_box` > `hovered_gizmo_handle`).

```rust
--8<-- "laika_viewer/crates/ui-egui/src/state.rs"
```

### Step 3 · `crates/ui-egui/src/fonts.rs`

- **What you're building:** Bundled `NotoSans-Regular.subset.ttf` + `NotoSansSymbols*.subset.ttf` loader (`include_bytes!`) placing `Noto Sans` at index `0` of `Proportional` and `Monospace` font families.
- **Key invariant:** Zero runtime machine-font discovery—desktop and WebAssembly render identical `Noto Sans` glyph advances and metrics.
- **Watch out for:** Keep `eframe`'s built-in fallback faces at the tail of each family list so exotic user layer names never render `.notdef` boxes.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/fonts.rs"
```

### Step 4 · `crates/ui-egui/src/theme.rs`

- **What you're building:** `apply_theme_tokens(ctx, &ThemeTokens)` installing `Noto Sans` and configuring the minimal white Session Viewer `Visuals::light()` sheet.
- **Key invariant:** Every background, `1 px` `#d2d2d2` hairline, and `#c8def5` selection fill comes from `ThemeTokens` (`AGENTS.md`).
- **Watch out for:** Disable `vis.text_cursor.blink` so on-demand frames and headless screenshots paint a deterministic crisp caret.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/theme.rs"
```

> **Part II — `32 px` Bottom `Command:` Bar, Inline Ghost Completion & Keyboard Handoff (`Steps 5–8`)**
> Build the dual classic/dotted completion engine, Rhino-style type-anywhere shortcut router, thin `Command:` bar, and floating completion popup.

### Step 5 · `crates/ui-egui/src/completion.rs`

- **What you're building:** Dual classic Session Viewer / Rhino3D (`Arctic`, `Layers`, `Box`, `Fit`, `Top`, `Wireframe`, `Opacity`, `ClippingPlane`, `Stage`, ...) and dotted `<area>.<thing>` completion vocabulary plus `active_option_chips` (`On` / `Off` / `All`).
- **Key invariant:** Trailing-space queries (`"Layers "`) switch the completion popup to the command's sub-options (`Layers On`, `Layers Off`, `Layers All`), and `resolve_submitted_line` completes unambiguous bare prefixes (`"Lay"` -> `"Layers"`).
- **Watch out for:** Cap completion candidates at `16` items so popup layout and inline ghost suffix measurement stay instantaneous on every keystroke.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/completion.rs"
```

### Step 6 · `crates/ui-egui/src/keys.rs`

- **What you're building:** Canvas keyboard shortcuts (`F` Fit, `A` Arctic, `H` Hide, `S` Show, `F10` Controls, `Delete`/`Backspace` Delete, `Esc` step-down/clear, `Enter` repeat `last_command`, `Ctrl/Cmd+Z` Undo, `Ctrl+Y`/`Ctrl+Shift+Z` Redo, `Ctrl/Cmd+A` Select All) plus Rhino-style type-anywhere handoff to `Command:`.
- **Key invariant:** Calling `ui.memory_mut(|m| m.request_focus(cmd_id))` *before* `show_bottom_command_dock` runs in the same frame lets `egui::TextEdit` consume the very first typed character cleanly.
- **Watch out for:** Return immediately whenever `self.ui_state.gizmo_number_box.is_some()`, inline layer renaming, or a popup is open so typing digits, pressing `Backspace`, or pressing `Escape` inside `GizmoNumberBox` is never hijacked by `Command:` or `transform.delete`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/keys.rs"
```

### Step 7 · `crates/ui-egui/src/command_dock.rs`

- **What you're building:** Minimal `32 px` bottom `Command:` bar (`30 px` collapsed `Panel::bottom` + `1 px` top hairline rule, borderless `TextEdit`, clickable inline option words, inline ghost completion suffix, expandable scrollable history, and **only** the single `+`/`–` toggle on the far right).
- **Key invariant:** Zero extra button chrome—`Tab`, `Enter`, `Escape`, `ArrowUp`/`ArrowDown`, and mouse-wheel cycling drive completion and submission directly inside `Command:`.
- **Watch out for:** When collapsed, `hint_text` displays the latest `status_line` feedback (`"Arctic Off"`, `"Layers On"`) or `"Type a command"` when empty.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/command_dock.rs"
```

### Step 8 · `crates/ui-egui/src/dock_popup.rs`

- **What you're building:** `paint_inline_ghost` (painting the muted completion suffix directly after the typed prefix inside `Command:`), `apply_dock_key_nav`, and `draw_completion_popup` (`egui::Area` anchored `LEFT_BOTTOM` above `Command:`).
- **Key invariant:** `Tab` completes the highlighted item and moves the `TextEdit` caret to the end of the inserted string, keeping the popup open when the completed verb expects sub-options (`"Box "`).
- **Watch out for:** `Order::Foreground` ensures the completion popup floats cleanly above the 3D viewport texture.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/dock_popup.rs"
```

> **Part III — On-Demand Hierarchical `Layers` Panel & Connectivity Graph (`Steps 9–12`)**
> Keep the right-side `Layers` panel hidden at startup (`show_layers_panel = false`) until opened via `layer` / `Layers` / `Layers On` / `Layers All`.

### Step 9 · `crates/ui-egui/src/layer_widgets.rs`

- **What you're building:** Vector-painted Session Viewer layer icons (`draw_expand_arrow`, `draw_vis_icon`, `draw_lock_icon`) and `draw_color_swatch_popup` (3×3 9-swatch grid + `Faces`/`Edges` toggle + `R`/`G`/`B` sliders + `"Original"` reset).
- **Key invariant:** When a parent layer is hidden while a child layer's own `visible` lamp is `true`, `draw_vis_icon` paints a translucent bulb so the user sees the child's preserved lamp state.
- **Watch out for:** Paint icons as resolution-independent `ui.painter()` vector primitives rather than platform-dependent emoji glyphs.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_widgets.rs"
```

### Step 10 · `crates/ui-egui/src/layer_actions.rs`

- **What you're building:** Right-click layer context menu (`Set Current`, `New Layer`, `New Sublayer`, `Rename`, `Duplicate Layer`, `Delete Layer`, `Change Object Layer`, `Copy Object Layer`), inline layer rename box, expandable child `EntityRecord` object rows, and `LayerAction`.
- **Key invariant:** Deferring mutations into `Vec<LayerAction>` until after the `ScrollArea` closure finishes avoids borrowing `self.doc` mutably during tree traversal.
- **Watch out for:** Disable `Delete Layer` on the root `LayerId::DEFAULT` (`0`) layer and guard against hiding the active current layer.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_actions.rs"
```

### Step 11 · `crates/ui-egui/src/layer_graph.rs`

- **What you're building:** Collapsible `Graph · N edges` two-column (`From` / `To`) adjacency table at the foot of the `Layers` panel plus `apply_layer_action` (`SelectLayer`, `ChangeObjectLayer`, `CopyObjectLayer`, per-layer & per-object `Faces`/`Edges` colour updates).
- **Key invariant:** Clicking a graph edge row dispatches `LayerAction::SelectPair(a, b)`, selecting both connected timber elements in `Document`.
- **Watch out for:** Wrap multi-entity `CopyObjectLayer` inside `doc.run_atomic(...)` so duplicating an entire selection pushes a single undo snapshot.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layer_graph.rs"
```

### Step 12 · `crates/ui-egui/src/layers_panel.rs`

- **What you're building:** Minimal Session Viewer right-side hierarchical `Layers` panel (`#f5f5f5` strip with only `–`/`+` at top-left, checkmark `✓` / bulb / lock / swatch rows, full-width bright yellow selection highlight, and collapsible `Graph · N edges` table).
- **Key invariant:** Hidden at startup (`show_layers_panel = false`) and opened on demand via `layer` / `Layers` / `Layers On` / `Layers All`; ignores hidden Boolean cutters (`!r.visible`) when computing yellow group selection so clicking `quarter_0` highlights the row cleanly!
- **Watch out for:** Bumping `doc.display.layers_expand_all` (`Layers All`) unfolds every layer subtree in one step, while capping recursion at `depth <= 12` prevents runaway layout on deeply nested trees.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/layers_panel.rs"
```

> **Part IV — Offscreen WebGPU Viewport, Selection Modes & Manipulation-Only `7-tier` `OSnap` (`Steps 13–23`)**
> Build CPU/GPU ray picking, `F10` control cages, drag-only `7-tier` `OSnap`, Window/Crossing & Lasso selection, 13-handle Gumball number boxes, multi-touch gestures, and the dirty-cached Reverse-Z `ViewportTarget`.

### Step 13 · `crates/ui-egui/src/picking.rs`

- **What you're building:** `pointer_ray`, `compute_selection_gizmo` (`active_gizmo_with_packet`), AABB-culled Möller–Trumbore `ScenePacket` triangle/curve/point picker (`ray_pick_packet` + `ray_hits_aabb`), and `(Rgba8Unorm, Depth32Float)` target allocation (`alloc_targets`).
- **Key invariant:** `ray_hits_aabb` culls non-intersected `InstanceRow`s in `9` multiplies before testing triangles, keeping ray picks instant even on `654`-object timber assemblies.
- **Watch out for:** Scale `tol_mm` proportionally to `camera.ortho_half_height_mm() / viewport_height_px` (`9 px` screen tolerance) so curve and point picks feel identical across zoom levels.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/picking.rs"
```

### Step 14 · `crates/ui-egui/src/controls.rs`

- **What you're building:** `effective_pick_filter` (`Ctrl` edge, `Ctrl+Shift` face, `F10` control points), `apply_click_pick`, `apply_selection_set`, `pick_control_point`, and `paint_control_net` (`7×7 px` NURBS/polyline CV grips).
- **Key invariant:** Projects control-polygon cages with camera-anchored `f64` rebasing so grips stay locked onto curves and surfaces at large world coordinates.
- **Watch out for:** Filter out entities on hidden or locked layers via `is_selectable` before mutating `doc.selection`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/controls.rs"
```

### Step 15 · `crates/ui-egui/src/hover.rs`

- **What you're building:** `HoverState`, `apply_harvested_hover`, drag-only `collect_packet_snaps` + AABB-culled `collect_ray_nearest`, view-adaptive `slide_plane`, and `paint_osnap_badge` (`End`, `Vtx`, `Mid`, `Cen`, `Perp`, `Near`, `Grid` HUD).
- **Key invariant:** Zero passive hover `OSnap` queries—`collect_packet_snaps`, `collect_ray_nearest`, and `paint_osnap_badge` run strictly during active object or control-point manipulation, excluding the currently dragged selection (`exclude_sel = true`) so objects never snap to themselves!
- **Watch out for:** When the camera views the active `CPlane` nearly edge-on (`|fwd · z| < 0.18`), `slide_plane` automatically switches to `world_xz()` or `world_yz()` so planar drags never shoot to infinity.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/hover.rs"
```

### Step 16 · `crates/ui-egui/src/object_drag.rs`

- **What you're building:** `ObjectDragState` translating selected objects or `F10` control points directly across `slide_plane` with live `7-tier` `OSnap` target locking (`resolve_target` -> `snap_point`).
- **Key invariant:** Commits **1** `UndoStack` entry on mouse release (`end`), leaves `UndoStack` untouched on zero-distance clicks (`<= 1e-6 mm`), and clears `active_snap` immediately when the drag finishes or cancels (`Esc`).
- **Watch out for:** During live motion, update `doc.session.set_xform` + `doc.bump_instance_revision()` so `ScenePacket` refreshes in `O(records)` without re-tessellating BReps on every mouse frame.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/object_drag.rs"
```

### Step 17 · `crates/ui-egui/src/box_select.rs`

- **What you're building:** `BoxSelectState` implementing Rhino3D / Session Viewer left-to-right **Window** (solid blue border, all projected vertices strictly inside) and right-to-left **Crossing** (dashed border, Liang–Barsky segment/triangle clip) marquee selection.
- **Key invariant:** Respects active `section_plane` clipping and skips hidden or locked layers.
- **Watch out for:** Require a minimum drag excursion before engaging marquee selection so slight finger jitter during a primary click still routes cleanly to `queue_click`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/box_select.rs"
```

### Step 18 · `crates/ui-egui/src/lasso.rs`

- **What you're building:** `LassoState` (`Select Lasso` freehand polygon selection with even-odd Jordan ray-casting containment) and `paint_sub_target_edge` sub-object edge highlight.
- **Key invariant:** Thins incoming pointer samples (`>= 3 px` step, capped at `2,048` vertices) for bounded memory and instant polygon closure on mouse release.
- **Watch out for:** Disarm `doc.selection.lasso_armed` automatically once the lasso stroke completes or cancels on `Escape`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/lasso.rs"
```

### Step 19 · `crates/ui-egui/src/number_box.rs`

- **What you're building:** `GizmoDragSession` (13-handle translate, planar translate, rotate with `Shift` `15°` snap, 1D scale, and uniform scale) plus the floating typed `GizmoNumberBox` (`Move X (mm): [____] [OK] [×]`) opened when clicking or tapping a Gumball handle without dragging.
- **Key invariant:** Records **one** undo snapshot for an entire multi-frame Gumball drag and rolls back cleanly via `cancel_last_undo()` if `Escape` is pressed or a second finger starts a pinch gesture mid-drag!
- **Watch out for:** Always compose `delta * base_xf` against the pre-drag `initial_xforms` captured in `begin` so floating-point rounding never accumulates across drag frames, and include explicit touch-friendly `OK` / `×` buttons clamped within `vp_rect.right() - 276.0` so `390 px` mobile phone viewports commit or dismiss values without needing a physical `Enter`/`Esc` key.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/number_box.rs"
```

### Step 20 · `crates/ui-egui/src/touch.rs`

- **What you're building:** Multi-touch viewport gesture recognizer (`1`-finger 3D Gumball handle drag & tap, `1`-finger turntable orbit off-Gumball, `2`-finger midpoint pan + clamped `0.5..=2.0` pinch-zoom, single-tap pick, and double-tap `view.fit`).
- **Key invariant:** `handle_ui_touches_gizmo` tests `gizmo_hit` (`hit_handle_touch` with `18 px` fingertip aperture) on the first finger `TouchPhase::Start`—capturing 1-finger drags as `GizmoDown` -> `GizmoMove` -> `GizmoEnd` (or `GizmoTap` to open `GizmoNumberBox`) without orbiting the camera, while automatically emitting `GizmoCancel` if a second finger lands for pinch-zoom!
- **Watch out for:** Skip touches starting on foreground UI popups (`over_ui`), return chronological `Vec<TouchAction>` so same-frame `[Start, End]` mobile tap bursts never drop transitions, and short-circuit pointer handlers whenever `saw_touch || self.touch.has_fingers()` so synthesized mobile mouse events never double-fire.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/touch.rs"
```

### Step 21 · `crates/ui-egui/src/viewport_input.rs`

- **What you're building:** Unified `ViewportTarget::handle_input` priority chain: `Esc` drag cancel -> multi-touch (`1`-finger Gumball drag/tap + `2`-finger pinch/pan + `1`-finger orbit/tap) -> desktop 13-handle Gumball drag/click -> `Select Lasso` -> direct `CPlane`/CV drag -> Window/Crossing box select -> cursor-pinned scroll zoom & orbit/pan -> async `Rg32Uint` click selection.
- **Key invariant:** Zero passive hover pre-selection—moving an idle pointer only checks 13-handle Gumball cursor feedback (`PointingHand`) and immediately clears any stale `hovered` or `active_osnap` state, while mobile 1-finger touches hit-test Gumball handles via `hit_handle_touch` (`TOUCH_GRAB_PX = 18.0`) before falling back to camera orbit!
- **Watch out for:** Guard both touch and mouse presses over `self.last_nb_rect` and `Order::Foreground` layers (`over_ui`) so tapping `OK`, `×`, or the text field inside an open `GizmoNumberBox` never triggers a background viewport pick.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport_input.rs"
```

### Step 22 · `crates/ui-egui/src/stage_ext.rs`

- **What you're building:** `StageIntegration` extension trait, `frame_signature` dirty-frame hasher, `sync_packet` (`O(records)` fast path via `refresh_packet_instances`), `ViewportTarget::draw_passive_rect`, `harvest_pick`, and fallback 3D `Text` / `View Names` labels.
- **Key invariant:** Keeps `crates/ui-egui` `100%` decoupled from peer `L6` crate `laika-viewer-stage` ([Tutorial 12](tutorial-thirteen-stage.md)) so `Stage 09` compiles standalone while [Tutorial 13](tutorial-twelve-web.md) can plug in `StageHost` + `CadTextPainter`!
- **Watch out for:** `draw_passive_rect` renders `Scene3` into any sub-rectangle (`rect_3d`) with `egui` clip-rect scoping and zero CAD gizmo overhead.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/stage_ext.rs"
```

### Step 23 · `crates/ui-egui/src/viewport.rs`

- **What you're building:** `ViewportTarget` owning the offscreen `(Rgba8Unorm, Depth32Float)` render target, `SceneGpu`, `SectionPass` (clipping caps + Reverse-Z point-cloud Eye-Dome Lighting), half-res `SsaoPass`, and `AsyncPicker`.
- **Key invariant:** Stationary viewports hit the `frame_signature` cache (`0` GPU passes when idle), while active drags update `SceneGpu` in place without re-tessellating solids.
- **Watch out for:** Multiply `avail.x` and `avail.y` by `ui.ctx().pixels_per_point()` so HiDPI displays render crisp `1 px` silhouettes and CAD wires at full physical resolution.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/viewport.rs"
```

> **Part V — Cross-Platform File I/O, PNG Capture, `LaikaWorkbench` & Headless Tests (`Steps 24–28`)**
> Wire drag-and-drop file import, viewport PNG readback, the top-level `eframe::App` shell, crate root exports, and GPU-less selection/drag unit tests.

### Step 24 · `crates/ui-egui/src/web_io.rs`

- **What you're building:** Browser & desktop file I/O bridge (`poll_file_io`, drag-and-drop `DroppedFile` import, multi-file `<input type="file" multiple>` picker, Potree 2.0 `metadata.json` + `hierarchy.bin` + `octree.bin` batch pairing, and Blob download triggers for `.laika` and `.obj`).
- **Key invariant:** Routes dropped or selected `.laika`, `.pb`, `.pb.gz`, `.json`, `.obj`, `.ply`, `.xyz`, Potree 2.0 octree batches, and `.yaml` buffers through `laika_viewer_io` validation gates (`128 MiB` cap) while recording a single undo snapshot per batch and auto-fitting empty scenes.
- **Watch out for:** Prefer `df.path` on native desktop so dropped Potree folders and `.yaml` manifests resolve sibling files on disk, and revoke the previous `Blob` object URL (`Url::revoke_object_url`) on WebAssembly so repeated exports never leak browser memory.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/web_io.rs"
```

### Step 25 · `crates/ui-egui/src/web_capture.rs`

- **What you're building:** Cross-platform `ViewportTarget` PNG screenshot encoder (`capture_viewport_png`) reading back the rendered `Rgba8Unorm` CAD target on both native desktop and WebAssembly (`view.screenshot`).
- **Key invariant:** Pads `bytes_per_row` to WebGPU's `256`-byte `COPY_BYTES_PER_ROW_ALIGNMENT` requirement and uses non-blocking `map_async` on `wasm32` to trigger an instant PNG browser download.
- **Watch out for:** Strip per-row `256`-byte alignment padding before passing tight `w * h * 4` RGBA pixels to `encode_rgba_png`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/web_capture.rs"
```

### Step 26 · `crates/ui-egui/src/workbench.rs`

- **What you're building:** `LaikaWorkbench` (`eframe::App::ui` + `raw_input_hook`) synchronizing `doc.display.layers_panel` with `ui_state.show_layers_panel`, dispatching `Stage` commands, and orchestrating `keys`, `command_dock`, `layers_panel`, and the full-window `CentralPanel`.
- **Key invariant:** Zero top toolbar, zero left panel, and zero right inspector clutter—only the 3D canvas, thin `32 px` bottom `Command:` bar, and on-demand `Layers` panel!
- **Watch out for:** Implement both `#[cfg(target_arch = "wasm32")] fn as_any_mut` (for `WebRunner::app_mut::<LaikaWorkbench>()`) and `#[cfg(target_arch = "wasm32")] fn raw_input_hook` syncing `screen_rect` and `native_pixels_per_point` with `canvas.width() / get_bounding_client_rect().width()` so mobile touch coordinates and `Rg32Uint` pick pixels align `1:1` even when `ResizeObserver` `devicePixelContentBoxSize` differs from `window.devicePixelRatio`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/workbench.rs"
```

### Step 27 · `crates/ui-egui/src/lib.rs`

- **What you're building:** Crate root wiring all `27` `ui-egui` modules and re-exporting `UiState`, `GizmoNumberBox`, `StageIntegration`, `install_fonts`, `apply_theme_tokens`, `ViewportTarget`, and `LaikaWorkbench`.
- **Key invariant:** `LaikaWorkbench` implements `eframe::App`, making both the native desktop binary (`Steps 29–30`) and the zero-JS WebAssembly shell ([Tutorial 13](tutorial-twelve-web.md)) thin ~50-line launchers.
- **Watch out for:** Gate `mod tests_select_drag` under `#[cfg(test)]` and re-export `entity_label_anchor_mm` + `project_mm_to_rect` so `CadTextPainter` shares identical 3D label anchoring.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/lib.rs"
```

### Step 28 · `crates/ui-egui/src/tests_select_drag.rs`

- **What you're building:** Headless unit tests locking left-to-right Window vs right-to-left Crossing Liang–Barsky selection, single-undo `CPlane` direct object dragging, and mobile phone 1-finger 3D Gumball touch drag, tap-to-`GizmoNumberBox`, and 2-finger pinch cancellation.
- **Key invariant:** Exercises `select_entities_in_box`, `ObjectDragState`, and `TouchState::step_gizmo` (`hit_handle_touch` `18 px` fingertip tolerance) directly against `ScenePacket` without requiring a GPU adapter.
- **Watch out for:** Verify `doc.undo().unwrap() && !doc.undo().unwrap()` after multi-step drags and verify `GizmoCancel` rolls back uncommitted transforms when a second finger lands for pinch-zoom.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/tests_select_drag.rs"
```

> **Part VI — Native Desktop `apps/laika-viewer` Binary (`Steps 29–30`)**
> Now that all `28` `crates/ui-egui` files are in place, wire the native `wgpu` desktop executable last so its dependency on `laika-viewer-ui-egui` resolves bottom-up.

### Step 29 · `apps/laika-viewer/Cargo.toml`

- **What you're building:** Native desktop binary manifest enabling `eframe`'s `wayland` and `x11` display backends on non-`wasm32` targets.
- **Key invariant:** Keeping `wayland`/`x11` confined to `apps/laika-viewer` prevents Linux windowing crates from breaking `wasm32` builds of `crates/ui-egui`.
- **Watch out for:** Inherit `[lints] workspace = true` so the desktop entry point obeys the same zero-`unwrap` safety gates as library crates.

```toml
--8<-- "laika_viewer/apps/laika-viewer/Cargo.toml"
```

### Step 30 · `apps/laika-viewer/src/main.rs`

- **What you're building:** Native standalone desktop entry point opening `.laika`, `.yaml`, `.pb`/`.pb.gz`, `.json`, `.obj`, `.xyz`, `.ply`, or Potree 2.0 `metadata.json` directories via `open_document_path` into `LaikaWorkbench` (in crisp flat unlit CAD color by default, with `--lit`, `--arctic`, `--edl`, `--point-size`, `--cmd`, and `--capture` flags).
- **Key invariant:** Includes a `#[cfg(target_arch = "wasm32")] fn main() {}` stub so `cargo check --workspace --target wasm32-unknown-unknown` succeeds across the entire workspace.
- **Watch out for:** Return `std::process::ExitCode::FAILURE` with a clean `stderr` diagnostic on unreadable CLI paths instead of panicking.

```rust
--8<-- "laika_viewer/apps/laika-viewer/src/main.rs"
```

## Run and observe

Lint, run all `15` `laika-viewer-ui-egui` unit tests plus the `laika-viewer` desktop flag test, verify `wasm32` compilation, and **launch your live standalone 3D desktop CAD window**:

```sh
cargo clippy -p laika-viewer-ui-egui -p laika-viewer --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-ui-egui -p laika-viewer
cargo check -p laika-viewer-ui-egui -p laika-viewer --target wasm32-unknown-unknown

# Open the standalone desktop 3D window in crisp flat unlit color (connected 654-object Wood C++ floor):
cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- assets/scenes/view_floor.yaml

# Or open any Potree 2.0 directory / metadata.json, .ply, .xyz, or .pb point cloud with splat + EDL:
# cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- path/to/potree_dir --point-size 5 --edl 0.35

# Capture a live native desktop viewport PNG automatically after 4 rendered WGPU frames:
# cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- assets/scenes/view_floor.yaml --capture target/desktop-floor.png
```

Notice how the standalone desktop viewer opens with the exact same minimal full-window 3D canvas and `32 px` bottom `Command:` bar as the browser WebGPU build (`Layers` hidden at startup, flat unlit CAD colour by default!). Press `A` to toggle Arctic contact shadows, type `view.lighting` for headlight Lambert, `F` to fit, drag any `.laika` / `.yaml` / `.pb` / `.ply` / `.xyz` / Potree 2.0 directory directly onto the window, or type `layer` + `Enter` to open the right-side `Layers` panel, click `quarter_0`, and drag an entire connected bay with live `7-tier` `OSnap`! On mobile phones and touchscreens, single-tapping an object displays the 13-handle 3D Gumball, 1-finger dragging any handle transforms the selection smoothly without spinning the camera, single-tapping a handle opens `Move X/Y/Z (mm): [____] [OK] [×]`, and landing a second finger mid-gesture cleanly cancels the grab into 2-finger pinch-zoom.

## Predict and try

Run the keyboard & type-anywhere handoff test, the manipulation-only `OSnap` test, the mobile 1-finger Gumball touch test, and the multi-file Potree 2.0 drag-and-drop test (shared between Web and Desktop):

```sh
cargo xtest -p laika-viewer-ui-egui -- canvas_shortcuts_and_type_anywhere --nocapture
cargo xtest -p laika-viewer-ui-egui -- drag_only_osnap_collects_unselected_targets --nocapture
cargo xtest -p laika-viewer-ui-egui -- mobile_touch_gizmo_drags_handle --nocapture
cargo xtest -p laika-viewer-ui-egui -- dropped_potree2_trio_decodes_octree_and_fits_camera --nocapture
```

Pressing `A` on the focused canvas toggles `DisplayStyle::Arctic` while keeping `command_input` empty, whereas typing `"L"` focuses `Command:` and populates `"L"` with `completion_visible == true` in the very same frame (unless `GizmoNumberBox` is open, in which case digits stay inside the handle prompt!)—and on mobile touchscreens, a fingertip landing `14 CSS px` from the `+X` shaft misses desktop `hit_handle` (`8 px`) yet engages `hit_handle_touch` (`18 px`), translating the solid with `0.0 rad` camera yaw drift and rolling back cleanly if a second finger initiates pinch-zoom!

## Question and answer

**Why does `ViewportTarget` render into its own `Rgba8Unorm` + `Depth32Float` offscreen target instead of issuing 3D draw calls inside `egui`'s main window render pass?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Compare `egui`'s 2D UI pass requirements (no depth buffer by default, swapchain-dependent `Bgra8Unorm` vs `Rgba8Unorm` format) against our 3D CAD pass (`Depth32Float` cleared to `0.0` with `CompareFunction::GreaterEqual`, plus post-process `SectionPass` EDL and half-res `SsaoPass` sampling `depth_view`).

    **The answer:** Owning a dedicated `(Rgba8Unorm, Depth32Float)` viewport texture decouples Reverse-Z depth clearing (`0.0`), depth-sampled post passes (EDL & Arctic GTAO), dirty-frame caching (`0` GPU passes when idle), and pipeline formats (`Rgba8Unorm`) from OS/browser swapchain quirks, guaranteeing bit-identical pipeline setup across headless CLI PNGs, Linux Vulkan, macOS Metal, Windows DX12, and Chrome WebGPU.

## Validation

Verified via `cargo clippy -p laika-viewer-ui-egui -p laika-viewer --all-targets --target x86_64-unknown-linux-gnu -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-ui-egui` (`15/15` passed), `cargo check -p laika-viewer-ui-egui -p laika-viewer --target wasm32-unknown-unknown`, and desktop + mobile Chrome WebGPU (`390×844` touch) visual verification.

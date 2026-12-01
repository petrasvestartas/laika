# Tutorial 6 · Session-backed Document, Layer tree and lossless Undo ring

## Goal

Create the `L3` `laika-viewer-doc` crate across all **9 submodules** (`bounds`, `clip_doc`, `display`, `document`, `ext`, `layer`, `selection`, `sync`, and `undo`) uniting `laika_rs::Session` geometry, hierarchical `Layer` visibility/locking, `SelectionState`, flat-unlit-default `DisplaySettings`, a bounded `64`-step lossless `UndoStack`, and `O(records)` `ScenePacket` synchronization.

![Horizontal Z = 595 mm section plane slicing the multi-layer showcase pavilion and tinting interior cut faces](../screenshots/tutorials/t06.png)

## How it works

`Document` is the single source of truth shared across the desktop window, WebAssembly canvas, CLI, and MCP server. Each added or imported `laika_rs` object (`BRep`, `NurbsSurface`, `NurbsCurve`, `Element`, `Mesh`, `PointCloud`, `Plane`) receives a monotonic 1-based `EntityId` paired with its `Session` GUID and `LayerId`. By default, `DisplaySettings::default()` opens in **flat unlit CAD colour** (`style: DisplayStyle::ShadedEdges`, `lighting: false`, `outlines: false`, `shadows: false`, `edl_strength: 0.25`) so layer and `TreeNode` engineering colour-coding (`#AD8D68` connectors, `#D4B288` timber) reads unambiguously without directional shadow darkening and with **zero idle AO/silhouette post-passes** (`uses_post_pass() == false`). Inside `sync.rs`, `build_scene_packet` forwards `FLAG_NODE_COLOR`, `FLAG_POINT_CLOUD`, and `(pc.point_size as f32).clamp(0.25, 16.0)` into `InstanceRow.point_size_px`, while `Document` separates **`geom_revision`** (bumped when topology/vertices change) from **`revision`** (`bump_instance_revision()`, bumped on `Xform` drags or flag toggles): `refresh_packet_instances` updates `InstanceRow.model`, `world_translations_mm`, and `solid_min_z_mm` in `O(records)` (`< 0.1 ms` across `654`-element timber pavilion drags!) without re-tessellating a single `BRep`. Before any mutating command runs, `undo.rs`'s `snapshot_for_undo()` serializes `Session::pb_dumps()` plus the `records` and `layers` tables into a bounded `64`-entry ring buffer, guaranteeing lossless `undo()` and `redo()`.

![Session-backed EntityId index, 64-step protobuf undo/redo ring, and ScenePacket extraction](../screenshots/tutorials/explain-06-document.png)

## Prerequisites and owned files

Requires [Tutorial 2](tutorial-two-geometry.md), [Tutorial 3](tutorial-three-mesh.md), and [Tutorial 5](tutorial-five-picking.md). Owns **11 files** in `crates/doc/` (every file `<= 280` lines):

1. `crates/doc/Cargo.toml`
2. `crates/doc/src/lib.rs`
3. `crates/doc/src/layer.rs`
4. `crates/doc/src/selection.rs`
5. `crates/doc/src/display.rs`
6. `crates/doc/src/clip_doc.rs`
7. `crates/doc/src/document.rs`
8. `crates/doc/src/bounds.rs`
9. `crates/doc/src/undo.rs`
10. `crates/doc/src/sync.rs`
11. `crates/doc/src/ext.rs`

### Append-only checkpoint slice (`Stage 06`)

Append `laika-viewer-doc` to root `Cargo.toml` and append `pub use laika_viewer_doc as doc;` to `src/lib.rs` (keeping all `L0..L1` entries intact):

```toml
# Append to [workspace].members in Cargo.toml:
    "crates/doc",

# Append to [workspace.dependencies]:
laika-viewer-doc = { path = "crates/doc" }

# Append to [dependencies]:
laika-viewer-doc.workspace = true
```

```rust
// Append to src/lib.rs:
pub use laika_viewer_doc as doc;
```

## Core code walkthrough

### Flat unlit CAD defaults & zero idle AO post-passes (`crates/doc/src/display.rs:87:115`)

```rust
--8<-- "laika_viewer/crates/doc/src/display.rs:87:115"
```

`DisplaySettings::default()` opens in `DisplayStyle::ShadedEdges` with `lighting: false`, `outlines: false`, `shadows: false`, `show_edges: true`, and `edl_strength: 0.25`: layer and `TreeNode` engineering colours (`#AD8D68` connectors, `#D4B288` timber) render at exact unshifted chromaticity on every orientation, and `uses_post_pass()` stays `false` until the user opts into `Arctic`, `Shadows`, or `Outlines`.

### Bounded 64-step protobuf `UndoStack` (`crates/doc/src/undo.rs:13:97`)

```rust
--8<-- "laika_viewer/crates/doc/src/undo.rs:13:97"
```

`snapshot_for_undo` caps `undo_stack` at `MAX_UNDO_STEPS = 64` (`AGENTS.md` bounded-memory rule) and clears `redo_stack` on new edits; `restore_entry` decodes `Session::pb_loads`, prunes any `SelectionState` IDs that no longer exist in the restored snapshot, and bumps `self.revision` + `self.geom_revision` so `SceneGpu` re-uploads automatically on the next frame.

### `FLAG_POINT_CLOUD`, `FLAG_NODE_COLOR` & `O(records)` drag sync (`crates/doc/src/sync.rs:88:108`)

```rust
--8<-- "laika_viewer/crates/doc/src/sync.rs:88:108"
```

During `build_scene_packet`, `sync.rs` tags inherited `TreeNode` sRGB tints with `FLAG_NODE_COLOR` and forwards `FLAG_POINT_CLOUD` alongside `(pc.point_size as f32).clamp(0.25, 16.0)` into `InstanceRow.point_size_px`.

### Separating `geom_revision` from `revision` on `Xform` drags (`crates/doc/src/bounds.rs:185:208`)

```rust
--8<-- "laika_viewer/crates/doc/src/bounds.rs:185:208"
```

When moving non-clipping entities, `transform_entities` calls `bump_instance_revision()` (leaving `geom_revision` untouched) so `refresh_packet_instances` (`undo.rs:199:243`) updates `InstanceRow.model`, `world_translations_mm`, and `solid_min_z_mm` in `< 0.1 ms` during `654`-element drags without re-running `extract_geometry`.

## Build

### Step 1 · `crates/doc/Cargo.toml`

- **What you're building:** Manifest for `L3` `laika-viewer-doc` linking `model`, `geometry`, `mesh`, `render`, `laika_rs`, and `serde`.
- **Key invariant:** Zero dependencies on `egui`, `eframe`, `winit`, `rfd`, `io`, or `engine`.
- **Watch out for:** Inherit `[lints] workspace = true` so every `Session` mutation handles empty/invalid geometry via `Result<EntityId>`.

```toml
--8<-- "laika_viewer/crates/doc/Cargo.toml"
```

### Step 2 · `crates/doc/src/lib.rs`

- **What you're building:** Crate root declaring all **9 submodules** (`bounds`, `clip_doc`, `display`, `document`, `ext`, `layer`, `selection`, `sync`, and `undo`) and re-exporting `Document`, `EntityRecord`, `Layer`, `SelectionMode`, `SelectionState`, `ControlNet`, `DisplaySettings`, `ClipMode`, and `MAX_UNDO_STEPS`.
- **Key invariant:** Splitting `document`, `bounds`, `clip_doc`, `ext`, `layer`, `selection`, `display`, `undo`, and `sync` by responsibility keeps **every module `<= 280` lines** (`document.rs` peaks at `271` lines).
- **Watch out for:** Re-export `SelectionMode` (`Object | Edge | Face | Controls`) so `L5` engine commands and `L6` UI toolbars share one canonical selection-granularity enum.

```rust
--8<-- "laika_viewer/crates/doc/src/lib.rs"
```

### Step 3 · `crates/doc/src/layer.rs`

- **What you're building:** Serializable CAD `Layer` record (`id`, `name`, `parent: Option<LayerId>`, `visible`, `locked`, `Rgba8` colour) plus `Document` hierarchy operations (`layer_depth`, `descendant_layers`, `set_layer_color_and_sync`, `delete_layer_tree`, and `duplicate_layer`).
- **Key invariant:** Hiding a parent layer (`layer.visible = false`) hides all descendants via `doc.is_layer_visible(child)` *without* overwriting any child layer's own `visible` lamp state.
- **Watch out for:** `delete_layer_tree` protects `LayerId::DEFAULT` (`0`) so every document retains at least one valid target layer.

```rust
--8<-- "laika_viewer/crates/doc/src/layer.rs"
```

### Step 4 · `crates/doc/src/selection.rs`

- **What you're building:** `SelectionMode` (`Object | Edge | Face | Controls`), `SubTarget`, `ControlNet` (`F10` control-polygon extraction & `move_control_point`), and `SelectionState` (`selected: Vec<EntityId>`, `hovered: Option<EntityId>`, `active_sub_id: Option<u32>`).
- **Key invariant:** `toggle(id)` supports `Shift`-click multi-selection cleanly without duplicating `EntityId`s, while `escape()` steps out of `lasso_armed` / `Controls` / sub-object mode before clearing object selection.
- **Watch out for:** `primary()` returns the active pivot entity (`selected.last().copied()`), aligning the 3D Gumball in `GizmoAlign::Object` mode to the most recently picked object.

```rust
--8<-- "laika_viewer/crates/doc/src/selection.rs"
```

### Step 5 · `crates/doc/src/display.rs`

- **What you're building:** `DisplaySettings` (`style: DisplayStyle::ShadedEdges`, `lighting: false`, `outlines: false`, `shadows: false`, `edl_strength: 0.25`, `point_size: 1.0`, `show_grid: true`, `layers_panel: false`, and `<= 6` `clip_planes`), `SNAP_*` bitmasks, and `to_render_options`.
- **Key invariant:** Opening in flat unlit `ShadedEdges` (`lighting: false`, `uses_post_pass() == false`) guarantees engineering layer/`TreeNode` colours (`#AD8D68` connectors, `#D4B288` timber) read identically on sunlit and back-turned faces with zero idle SSAO/outline GPU overhead, while `section_plane = Some([nx, ny, nz, d_mm])` keeps `nx*x + ny*y + nz*z + d_mm >= 0`.
- **Watch out for:** Default `layers_panel` to `false` so the viewer opens in its minimal full-canvas state until `Layers` / `Layers On` is invoked.

```rust
--8<-- "laika_viewer/crates/doc/src/display.rs"
```

### Step 6 · `crates/doc/src/document.rs`

- **What you're building:** Authoritative `Document` struct (`revision`, `geom_revision`, `bump_revision`, `bump_instance_revision`) with `add_brep`, `add_nurbs_surface`, `add_nurbs_curve`, `add_element`, and bounded layer-hierarchy queries.
- **Key invariant:** Separating `geom_revision` from `revision` lets pure `Xform` drags and selection changes skip CPU BRep tessellation and GPU VBO reallocation completely.
- **Watch out for:** `any_layer_ancestor` caps parent traversal at `32` hops (and `descendant_layers` caps BFS at `4,096` layers) so large multi-quarter assemblies traverse cleanly while cyclic `.laika` graphs still terminate in nanoseconds.

```rust
--8<-- "laika_viewer/crates/doc/src/document.rs"
```

### Step 7 · `crates/doc/src/undo.rs`

- **What you're building:** `MAX_UNDO_STEPS`, `UndoEntry`, `snapshot_for_undo`, `undo`, `redo`, `load_session` (mapping nested `Session` `TreeNode` groups into hierarchical sublayers such as `quarter_0..3` and `oculus`), and `refresh_packet_instances`.
- **Key invariant:** `refresh_packet_instances` updates `InstanceRow.model`, `world_translations_mm`, `solid_min_z_mm`, and selection/visibility flags in `O(records)` (`< 0.1 ms` across `654` timber elements) whenever `geom_revision` is unchanged.
- **Watch out for:** Always prune deleted `EntityId`s from `self.selection.selected` inside `restore_entry`.

```rust
--8<-- "laika_viewer/crates/doc/src/undo.rs"
```

### Step 8 · `crates/doc/src/sync.rs`

- **What you're building:** `Document::build_scene_packet` (inheriting `TreeNode` ancestor sRGB colours via `FLAG_NODE_COLOR` without double-gamma so `#AD8D68` connectors and `#D4B288` timber beams render accurately, forwarding `FLAG_POINT_CLOUD` + `pc.point_size` into `InstanceRow.point_size_px`, and respecting `!geo.is_visible()` on hidden Boolean cutters) plus empty-bounds and headless section-plane snapshot tests (`target/tutorial-06-section.png`).
- **Key invariant:** Hidden layers, hidden cutters (`!geo.is_visible()`), and empty-drawn batches (`!DisplayBatch::default().local_bounds.is_valid()`) set `FLAG_HIDDEN` or skip bounds/OSnap aggregation so `view.fit` never pulls the camera toward `(0, 0, 0)` or invisible cutters.
- **Watch out for:** Offset each object's `batch.indices` by `base_v = packet.vertices.len() as u32` when merging multiple `laika_rs` objects into one `ScenePacket`!

```rust
--8<-- "laika_viewer/crates/doc/src/sync.rs"
```

### Step 9 · `crates/doc/src/ext.rs`

- **What you're building:** Transactional `Document::run_atomic` undo rollback, in-place `replace_geometry`, fresh-GUID `add_geometry`, `is_entity_locked`, `entity_world_bounds` (`fast_local_bounds`), and `world_nurbs_curve`.
- **Key invariant:** `run_atomic` snapshots before a mutating command and restores both the pre-command `Session` and `redo_stack` if the command returns `Err`, so rejected edits never pollute the undo ring.
- **Watch out for:** Always call `refresh_guid()` inside `add_geometry` so duplicated or exploded entities never collide with their source GUIDs in `Session`.

```rust
--8<-- "laika_viewer/crates/doc/src/ext.rs"
```

### Step 10 · `crates/doc/src/bounds.rs`

- **What you're building:** `is_layer_visible`, `is_layer_locked`, `selection_or_scene_bounds`, `active_gizmo_with_packet` (`4 µs` Gumball placement from cached `ScenePacket.local_bounds`), `refresh_packet_flags`, and `transform_entities`.
- **Key invariant:** Transforming a selected `"Clipping Plane"` `Plane` entity automatically triggers `sync_clipping_planes()` and `bump_revision()` so dragging a clipping plane with the 3D Gumball updates solid section caps live, while non-clipping drags call `bump_instance_revision()`!

```rust
--8<-- "laika_viewer/crates/doc/src/bounds.rs"
```

### Step 11 · `crates/doc/src/clip_doc.rs`

- **What you're building:** `ClipMode` (`Normal | ThreePoint | Xy | Yz | Zx`), `clip_plane_from_mode`, `world_clip_equation`, and `Document::sync_clipping_planes` gathering up to `6` visible `"Clipping Plane"` `Plane` entities into `DisplaySettings.clip_planes`.
- **Key invariant:** Storing clipping planes as first-class `laika_rs::Plane` entities in `Session` gives them selection, Gumball transforms, layer visibility, undo/redo, and `.laika` serialization for free.

```rust
--8<-- "laika_viewer/crates/doc/src/clip_doc.rs"
```

## Run and observe

Lint, verify `wasm32`, and run all `4` `laika-viewer-doc` unit tests (plus the `lib.rs` doctest)—verifying lossless protobuf undo/redo, non-destructive parent-layer lamp inheritance, empty-batch bounds safety, AND a **section-clipped multi-layer `BRep` + `NurbsSurface` PNG**:

```sh
cargo clippy -p laika-viewer-doc --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-doc -- --nocapture
cargo check -p laika-viewer-doc --target wasm32-unknown-unknown
ls -lh target/tutorial-06-section.png
```

All `4` unit tests (`undo_and_redo_restore_exact_document_records_and_geometry`, `parent_lamp_hides_descendants_without_overwriting_child_lamp_state`, `object_drawn_empty_adds_no_bounds`, and `section_plane_clips_multi_layer_brep_and_nurbs_document_to_png`) pass; open `target/tutorial-06-section.png` to observe `BRep::create_block_with_hole` (`Solids` warm timber layer) and `Primitives::wave_surface` (`Shells` steel-blue layer) sliced cleanly at `Z = 165 mm` with terracotta interior cut faces!

## Predict and try

Before running the layer-hierarchy and undo tests below, predict two outcomes:

1. **Inherited lock & lamp semantics:** What does `doc.transform_entities(&[id], &Xform::translation(100.0, 0.0, 0.0))` return when `id` sits on an unlocked child layer whose *parent* layer has `locked = true`, and does toggling `parent.visible = false` overwrite `child.visible`?
2. **`geom_revision` vs `revision` during drags:** When `transform_entities` moves `654` unlocked timber elements (none named `"Clipping Plane"`), which of `(doc.revision, doc.geom_revision)` increments?

Verify with:

```sh
cargo xtest -p laika-viewer-doc -- parent_lamp_hides_descendants_without_overwriting_child_lamp_state --nocapture
cargo xtest -p laika-viewer-doc -- undo_and_redo_restore_exact_document_records_and_geometry --nocapture
```

- **Parent lock & lamp:** `is_layer_locked` walks up `layer.parent` (`32`-hop cap), so locking a parent locks every descendant—`transform_entities` returns `0` moved objects and leaves both `revision` and `geom_revision` untouched. Similarly, `parent.visible = false` makes `doc.is_layer_visible(child)` return `false` while keeping `doc.layer(child).unwrap().visible == true`.
- **Fast `O(records)` drag path:** Moving non-clipping entities calls `bump_instance_revision()`, incrementing *only* `doc.revision` so `refresh_packet_instances` updates `InstanceRow.model` and `world_translations_mm` in `< 0.1 ms` with zero `BRep` re-tessellation! Try setting `doc.display.section_plane = Some([1.0, 0.0, 0.0, 0.0])` (vertical `X >= 0` cut) in `sync.rs:235` and re-running `cargo xtest -p laika-viewer-doc -- section_plane_clips` to inspect a vertical architectural cross-section in `target/tutorial-06-section.png`.

## Question and answer

**Why does `any_layer_ancestor` cap parent traversal at `32` hops instead of looping `while let Some(parent) = layer.parent` unconditionally?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Consider loading a hand-edited or corrupted `.laika` JSON file where `LayerId(1)` sets `parent: Some(LayerId(2))` and `LayerId(2)` sets `parent: Some(LayerId(1))`.

    **The answer:** `AGENTS.md` requires treating every file and parameter input as hostile and capping every loop count. Bounding hierarchy traversal at `32` levels guarantees `is_layer_visible` and `is_layer_locked` always terminate in nanoseconds even on cyclic parent pointers.

## Validation

Verified via `cargo clippy -p laika-viewer-doc -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-doc` (`4/4` unit tests + `1/1` doctest passed + `target/tutorial-06-section.png` verified), `cargo check -p laika-viewer-doc --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 06`).

# Tutorial 6 · Session-backed Document, Layer tree and lossless Undo ring

## Goal

Create the `L3` `laika-viewer-doc` crate (`layer`, `selection`, `display`, `document`, `undo`, and `sync`) uniting `laika_rs::Session` geometry, hierarchical `Layer` visibility/locking, `SelectionState`, `DisplaySettings`, a bounded `64`-step lossless `UndoStack`, and `ScenePacket` synchronization.

![Horizontal Z = 595 mm section plane slicing the multi-layer showcase pavilion and tinting interior cut faces](../screenshots/tutorials/t06.png)

## How it works

`Document` is the single source of truth shared across the desktop window, WebAssembly canvas, CLI, and MCP server. Each added or imported `laika_rs` object (`BRep`, `NurbsSurface`, `NurbsCurve`, `Element`, `Mesh`, `PointCloud`) receives a monotonic 1-based `EntityId` paired with its `Session` GUID and `LayerId`. To make dragging hundreds of connected timber solids (`quarter_0` / `Select All`) instantaneous, `Document` separates **`geom_revision`** (bumped when topology/vertices change) from **`revision`** (`bump_instance_revision()`, bumped on `Xform` drags or flag toggles): `refresh_packet_instances` updates `InstanceRow.model` and `world_translations_mm` in `O(records)` (`~20 µs`) without re-tessellating a single `BRep`! Before any mutating command runs, `undo.rs`'s `snapshot_for_undo()` serializes `Session::pb_dumps()` plus the `records` and `layers` tables into a bounded `64`-entry ring buffer, guaranteeing lossless `undo()` and `redo()`.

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

### Bounded 64-step protobuf `UndoStack` (`crates/doc/src/undo.rs:13:97`)

```rust
--8<-- "laika_viewer/crates/doc/src/undo.rs:13:97"
```

`snapshot_for_undo` caps `undo_stack` at `MAX_UNDO_STEPS = 64` (`AGENTS.md` bounded-memory rule) and clears `redo_stack` on new edits; `restore_entry` decodes `Session::pb_loads`, prunes any `SelectionState` IDs that no longer exist in the restored snapshot, and bumps `self.revision` + `self.geom_revision` so `SceneGpu` re-uploads automatically on the next frame.

### `O(records)` multi-element `Xform` drag updates (`crates/doc/src/bounds.rs:185:208`)

```rust
--8<-- "laika_viewer/crates/doc/src/bounds.rs:185:208"
```

When moving non-clipping entities, `transform_entities` calls `bump_instance_revision()` (leaving `geom_revision` untouched) so `ViewportTarget::sync_packet` refreshes `InstanceRow` matrices in place without re-running `extract_geometry`.

## Build

### Step 1 · `crates/doc/Cargo.toml`

- **What you're building:** Manifest for `L3` `laika-viewer-doc` linking `model`, `geometry`, `mesh`, `render`, `laika_rs`, and `serde`.
- **Key invariant:** Zero dependencies on `egui`, `eframe`, `winit`, `rfd`, `io`, or `engine`.
- **Watch out for:** Inherit `[lints] workspace = true` so every `Session` mutation handles empty/invalid geometry via `Result<EntityId>`.

```toml
--8<-- "laika_viewer/crates/doc/Cargo.toml"
```

### Step 2 · `crates/doc/src/lib.rs`

- **What you're building:** Crate root exporting `Document`, `EntityRecord`, `Layer`, `SelectionMode`, `SelectionState`, `DisplaySettings`, and `MAX_UNDO_STEPS`.
- **Key invariant:** Splitting `document` (entity/layer mutations), `undo` (`pb_dumps` snapshots & `load_session`), and `sync` (`ScenePacket` & `AABB` assembly) keeps every module under `275` lines.
- **Watch out for:** Re-export `SelectionMode` so `L5` engine commands and `L6` UI toolbars share the exact same `Object | Edge | Face` enum.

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

- **What you're building:** `SelectionMode` and `SelectionState` (`selected: Vec<EntityId>`, `hovered: Option<EntityId>`, `sub_id: Option<u32>`).
- **Key invariant:** `toggle(id)` supports `Shift`-click multi-selection cleanly without duplicating `EntityId`s.
- **Watch out for:** `primary()` returns the first selected entity (`selected.first().copied()`), used by single-target commands like `solid.cut_plane`.

```rust
--8<-- "laika_viewer/crates/doc/src/selection.rs"
```

### Step 5 · `crates/doc/src/display.rs`

- **What you're building:** `DisplaySettings` (`DisplayStyle`, `show_grid`, `opacity`, `section_plane`, `outline_px`, `ground_shadow`, and `layers_panel` default `false`).
- **Key invariant:** `section_plane = Some([nx, ny, nz, d_mm])` keeps the half-space `nx*x + ny*y + nz*z + d_mm >= 0` in world millimetres (`[0, 0, -1, 595]` keeps `z <= 595 mm`).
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

- **What you're building:** `MAX_UNDO_STEPS`, `UndoEntry`, `snapshot_for_undo`, `undo`, `redo`, `load_session` (collapsing raw GUID wrapper nodes so imported Wood assemblies appear cleanly as `quarter_0..3` and `oculus`), and `refresh_packet_instances`.
- **Key invariant:** `refresh_packet_instances` updates `InstanceRow` matrices, `world_translations_mm`, and flags in `O(records)` whenever `geom_revision` is unchanged.
- **Watch out for:** Always prune deleted `EntityId`s from `self.selection.selected` inside `restore_entry`.

```rust
--8<-- "laika_viewer/crates/doc/src/undo.rs"
```

### Step 8 · `crates/doc/src/sync.rs`

- **What you're building:** `Document::build_scene_packet` (inheriting `TreeNode` ancestor sRGB colours via `FLAG_NODE_COLOR` without double-gamma so `#AD8D68` timber wedges render accurately, and respecting `!geo.is_visible()` on hidden Boolean cutters) plus a headless section-plane snapshot test (`target/tutorial-06-section.png`).
- **Key invariant:** Hidden layers and hidden cutters (`!geo.is_visible()`) set `FLAG_HIDDEN` on `InstanceRow.flags` and skip `scene_bounds` / `OSnap` aggregation so `view.fit` frames only visible geometry.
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
- **Key invariant:** Transforming a selected `ClippingPlane` `Plane` entity automatically triggers `sync_clipping_planes()` so dragging a clipping plane with the 3D Gumball updates solid section caps live!

```rust
--8<-- "laika_viewer/crates/doc/src/bounds.rs"
```

### Step 11 · `crates/doc/src/clip_doc.rs`

- **What you're building:** `ClipMode` (`XY | YZ | ZX | Normal | ThreePoint`), `build_clipping_plane`, and `Document::sync_clipping_planes` gathering up to `6` visible `"ClippingPlane*"` `Plane` entities into `DisplaySettings.clip_planes`.
- **Key invariant:** Storing clipping planes as first-class `laika_rs::Plane` entities in `Session` gives them selection, Gumball transforms, layer visibility, undo/redo, and `.laika` serialization for free.

```rust
--8<-- "laika_viewer/crates/doc/src/clip_doc.rs"
```

## Run and observe

Lint, verify `wasm32`, and run the `laika-viewer-doc` tests—which verify lossless protobuf undo/redo AND render a **section-clipped multi-layer `BRep` + `NurbsSurface` PNG**:

```sh
cargo clippy -p laika-viewer-doc --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-doc -- --nocapture
cargo check -p laika-viewer-doc --target wasm32-unknown-unknown
ls -lh target/tutorial-06-section.png
```

Open `target/tutorial-06-section.png` to observe `BRep::create_block_with_hole` (`Solids` warm timber layer) and `Primitives::wave_surface` (`Shells` steel-blue layer) sliced cleanly at `Z = 165 mm` with terracotta interior cut faces!

## Predict and try

Predict what `doc.transform_entities(&[id], &Xform::translation(100.0, 0.0, 0.0))` returns when `id` sits on a child layer whose *parent* layer has `locked = true`:

```sh
cargo xtest -p laika-viewer-doc -- undo_and_redo --nocapture
```

Because `is_layer_locked` walks up `layer.parent` (`32`-hop cap), locking a parent layer locks every child layer beneath it—`transform_entities` returns `0` moved objects and leaves `doc.revision` untouched. Try setting `doc.display.section_plane = Some([1.0, 0.0, 0.0, 0.0])` (vertical `X >= 0` cut!) in `sync.rs` and re-running `cargo xtest -p laika-viewer-doc` to see a vertical architectural cross-section in `target/tutorial-06-section.png`!

## Question and answer

**Why does `any_layer_ancestor` cap parent traversal at `32` hops instead of looping `while let Some(parent) = layer.parent` unconditionally?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Consider loading a hand-edited or corrupted `.laika` JSON file where `LayerId(1)` sets `parent: Some(LayerId(2))` and `LayerId(2)` sets `parent: Some(LayerId(1))`.

    **The answer:** `AGENTS.md` requires treating every file and parameter input as hostile and capping every loop count. Bounding hierarchy traversal at `32` levels guarantees `is_layer_visible` and `is_layer_locked` always terminate in nanoseconds even on cyclic parent pointers.

## Validation

Verified via `cargo clippy -p laika-viewer-doc -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-doc` (`2/2` passed + `target/tutorial-06-section.png` verified), `cargo check -p laika-viewer-doc --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 06`).

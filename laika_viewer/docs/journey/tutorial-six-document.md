# Tutorial 6 · CAD Document, Control Cages, Clipping Planes, and Lossless Undo

## Goal

Build `laika-viewer-doc` (`L3`, `13` files) to pair `laika_rs::Session` geometry with `O(1)` `id_index` / `guid_index` lookup tables, a `64 MiB` `Rc`-pinned `BatchCache`, hierarchical `Layer` lamps and locks, `ControlNet` cage editing, five-mode `ClipMode` half-spaces, an incremental `laika_rs::History` `Transaction`-backed `UndoStack`, and `RowSpan` `ScenePacket` synchronization.

![Horizontal Z = 595 mm section plane slicing the multi-layer showcase pavilion and tinting interior cut faces](../screenshots/tutorials/t06.png)

## How it works

`Document` owns the pure-CPU CAD state above `laika_rs::Session` with zero windowing or UI dependencies:

- **`document.rs`, `cache.rs`:** Registers every `Session` object under a 1-based `EntityId` with `O(1)` `id_index` and `guid_index` maps, `HashSet`-accelerated `delete_entities`, and a `64 MiB` (`≤ 4,096`-entry) `Rc`-pinned `BatchCache` (`_pin: Geometry` preventing `Rc::as_ptr` ABA aliasing).
- **`undo.rs`, `ext.rs`:** Replaces full-scene `pb_dumps()` copies with an incremental `64`-step / `256 MiB` `UndoStack` backed by `laika_rs::History` `Transaction`s (`UndoPayload::{Open, Tx, Wholesale}` + `Rc<[GraphEdge]>` reconciliation), giving `0` serialization spikes, `O(1)` transform-only `Ctrl+Z` (`bump_instance_revision()`), and `cancel_last_undo()` rollback inside `run_atomic`.
- **`session_load.rs`, `sync.rs`, `bounds.rs`:** Maps `TreeNode` hierarchies into `Layer`s in `load_session`, updates transforms in `O(records)` via `refresh_packet_instances`, records per-entity `RowSpan` slices and GPU `NurbsGpuTable` spans in `build_scene_packet`, and computes zero-tessellation `selection_or_scene_bounds` and `active_gizmo_with_packet`.
- **`layer.rs`, `selection.rs`, `display.rs`, `clip_doc.rs`:** Masks descendant visibility non-destructively across `32`-hop layer trees, edits local CVs via `world_xforms` inverses in `move_control_point`, and syncs up to `6` five-mode `ClipMode` half-spaces into `DisplaySettings`.

## Prerequisites and owned files

Requires [Tutorial 2](tutorial-two-geometry.md), [Tutorial 3](tutorial-three-mesh.md), and [Tutorial 5](tutorial-five-picking.md). Owns **13 files** in `crates/doc/`:

1. `crates/doc/Cargo.toml`
2. `crates/doc/src/lib.rs`
3. `crates/doc/src/cache.rs`
4. `crates/doc/src/layer.rs`
5. `crates/doc/src/selection.rs`
6. `crates/doc/src/display.rs`
7. `crates/doc/src/document.rs`
8. `crates/doc/src/session_load.rs`
9. `crates/doc/src/undo.rs`
10. `crates/doc/src/sync.rs`
11. `crates/doc/src/ext.rs`
12. `crates/doc/src/bounds.rs`
13. `crates/doc/src/clip_doc.rs`

### Append-only checkpoint slice (`Stage 06`)

Append `laika-viewer-doc` to root `Cargo.toml` and `src/lib.rs`:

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

### `64 MiB` `Rc`-pinned `BatchCache`, `O(1)` indices & zero-tessellation bounds (`crates/doc/src/cache.rs:15:96`, `123:158`, `crates/doc/src/session_load.rs:108:157`, `crates/doc/src/bounds.rs:72:154`)

![split_world_xform 3×3 f32 + f64 decomposition and Arvo O(1) affine AABB drag sync](../screenshots/tutorials/explain-06-document.png)

```rust
--8<-- "laika_viewer/crates/doc/src/cache.rs:15:96"
```

```rust
--8<-- "laika_viewer/crates/doc/src/cache.rs:123:158"
```

- **ABA-safe `Rc` caching (`BatchCache`):** Keys cached `DisplayBatch`es (`≤ 8 MiB` each, `64 MiB` / `65,536`-entry cap with incremental single-entry eviction) by `(tag, Rc::as_ptr(r) as usize, layer_rgba, edge_rgba, interactions)` while retaining `_pin: Geometry` inside `CacheVal` so freed heap addresses can never be reused behind a live key; `id_index` and `guid_index` resolve `row_of` and `record_by_guid` in `O(1)`.

```rust
--8<-- "laika_viewer/crates/doc/src/session_load.rs:108:157"
```

```rust
--8<-- "laika_viewer/crates/doc/src/bounds.rs:72:154"
```

- **Zero-tessellation drags & framing:** `transform_entities` (`bounds.rs:192:220`) calls `bump_instance_revision()`, allowing `refresh_packet_instances` to update `pkt.instances`, `world_translations_mm`, and Arvo `solid_min_z_mm` in `O(records)`, while `selection_or_scene_bounds` and `active_gizmo_with_packet` frame cameras and Gumballs with `0` `BRep`/NURBS tessellations.

### Incremental `Transaction`-backed `UndoStack` & `run_atomic` (`crates/doc/src/undo.rs:19:47`, `50:86`, `152:258`, `crates/doc/src/ext.rs:10:23`)

![5-mode ClipMode half-space normal construction and bounded 64-step undo_stack with run_atomic rollback](../screenshots/tutorials/explain-06-clip-undo.png)

```rust
--8<-- "laika_viewer/crates/doc/src/undo.rs:19:47"
```

```rust
--8<-- "laika_viewer/crates/doc/src/undo.rs:50:86"
```

```rust
--8<-- "laika_viewer/crates/doc/src/undo.rs:152:258"
```

```rust
--8<-- "laika_viewer/crates/doc/src/ext.rs:10:23"
```

- **Zero `pb_dumps()` spikes (`UndoPayload`):** `snapshot_for_undo` seals the prior open `laika_rs::history::Transaction` into `UndoPayload::Tx(tx)` (enforcing `MAX_UNDO_STEPS = 64` and `MAX_UNDO_BYTES = 256 MiB`) and opens a fresh `Transaction::new("doc")`, while `load_session` / `adopt_loaded` park whole-scene replacements in `UndoPayload::Wholesale`.
- **`O(1)` transform `Ctrl+Z` & `graph_edges`:** When every op in `tx.ops` has `kind() == "xform"` and `records`/`layers` match, `apply_meta` calls `bump_instance_revision()` instead of `bump_revision()` so `Ctrl+Z` / `Ctrl+Y` skips GPU geometry re-uploads, while reconciling `session.graph` against `Rc<[GraphEdge]>`; on `Err`, `run_atomic` rolls back via `cancel_last_undo()` and restores `saved_redo`.

### `ControlNet` cage editing and five-mode `ClipMode` half-spaces (`crates/doc/src/selection.rs:162:279`, `crates/doc/src/clip_doc.rs:47:150`)

![3D NURBS ControlNet cage editing via inverse world_xform and World/Object/CPlane GizmoAlign frames](../screenshots/tutorials/explain-06-control-net.png)

```rust
--8<-- "laika_viewer/crates/doc/src/selection.rs:162:279"
```

```rust
--8<-- "laika_viewer/crates/doc/src/clip_doc.rs:47:150"
```

- **Inverse-transform CV edits & kept-side half-spaces:** `move_control_point` maps world `w_mm` through `world_xform.inverse()` before mutating local `Point`/`Line`/`Polyline`/`NurbsCurve`/`NurbsSurface`/`Mesh` CVs in `edit_cv`, while `clip_plane_from_mode` (`Normal`, `ThreePoint`, `Xy`, `Yz`, `Zx`) and `world_clip_equation` orient `n = -unit(x × y)` (`n · p + d ≥ 0`) across up to `6` active planes.

### `RowSpan` slicing, GPU NURBS merging & translucency in `build_scene_packet` (`crates/doc/src/sync.rs:18:266`)

```rust
--8<-- "laika_viewer/crates/doc/src/sync.rs:18:266"
```

`build_scene_packet` pulls `Rc<DisplayBatch>` entries from `BatchCache`, resolves four-tier face colors (`rec.face_color` → `TreeNode`/ancestor group → `Layer.color` → `theme.surface_clay`), merges per-entity NURBS spans via `packet.nurbs.append_entity` + `finish_translucent_surfaces`, appends translucent mesh indices after `opaque_index_count`, and writes exact per-entity `RowSpan` `[start, end)` ranges (remapping `trans_row_idx` offsets once `opaque_idx` is known).

## Build

### Step 1 · `crates/doc/Cargo.toml`

Declare the `L3` `laika-viewer-doc` manifest linking `model`, `geometry`, `mesh`, `render`, `laika_rs`, and `serde` with zero UI or windowing dependencies.

```toml
--8<-- "laika_viewer/crates/doc/Cargo.toml"
```

### Step 2 · `crates/doc/src/lib.rs`

Export all `12` `doc` submodules (`cache` `pub(crate)`) and re-export the document, layer, selection, control-cage, clipping, and snap bitmask types.

```rust
--8<-- "laika_viewer/crates/doc/src/lib.rs"
```

### Step 3 · `crates/doc/src/cache.rs`

Implement the `64 MiB` `Rc`-pinned `BatchCache`, `O(1)` `id_index` / `guid_index` lookup methods (`row_of`, `record_by_guid`), `delete_entities`, and incremental undo/redo unit tests.

```rust
--8<-- "laika_viewer/crates/doc/src/cache.rs"
```

### Step 4 · `crates/doc/src/layer.rs`

Manage hierarchical `Layer` trees (`32`-hop ancestor cap, `4,096`-layer walk) with non-destructive parent visibility masking, color sync, subtree deletion, and duplication.

```rust
--8<-- "laika_viewer/crates/doc/src/layer.rs"
```

### Step 5 · `crates/doc/src/selection.rs`

Track multi-granularity `SelectionState`, three-stage `escape()` step-down, world-space `ControlNet` extraction, and inverse-transform local CV updates in `move_control_point`.

```rust
--8<-- "laika_viewer/crates/doc/src/selection.rs"
```

### Step 6 · `crates/doc/src/display.rs`

Store `DisplaySettings`, `SNAP_*` `OSnap` bitmasks, and `GizmoSettings`, merging up to six active clipping planes into `RenderOptions`.

```rust
--8<-- "laika_viewer/crates/doc/src/display.rs"
```

### Step 7 · `crates/doc/src/document.rs`

Define `Document` and `EntityRecord`, `O(1)` index maintenance in `register_object`, typed geometry insertion methods (`add_point` through `add_plane`), and two-tier revision counters.

```rust
--8<-- "laika_viewer/crates/doc/src/document.rs"
```

### Step 8 · `crates/doc/src/session_load.rs`

Index `TreeNode` hierarchies into `Layer`s in `load_session`, update transforms in `O(records)` via `refresh_packet_instances`, and test multi-layer BRep + GPU NURBS section rendering.

```rust
--8<-- "laika_viewer/crates/doc/src/session_load.rs"
```

### Step 9 · `crates/doc/src/undo.rs`

Implement the `64`-step / `256 MiB` `laika_rs::History` `Transaction`-backed `UndoStack`, `O(1)` transform-only `Ctrl+Z`, `Wholesale` session parking, and `graph_edges` reconciliation.

```rust
--8<-- "laika_viewer/crates/doc/src/undo.rs"
```

### Step 10 · `crates/doc/src/sync.rs`

Assemble `ScenePacket`, `RowSpan` per-entity slices, `NurbsGpuTable` spans, world `AABB`, `solid_min_z_mm`, `≤ 1,024` `SnapCandidate`s, and opaque-before-translucent buffers in `build_scene_packet`.

```rust
--8<-- "laika_viewer/crates/doc/src/sync.rs"
```

### Step 11 · `crates/doc/src/ext.rs`

Provide `run_atomic` (`cancel_last_undo`), lock and world-transform queries, `world_nurbs_curve` promotion, GUID-refreshed `add_geometry`, `append_session`, and `adopt_loaded`.

```rust
--8<-- "laika_viewer/crates/doc/src/ext.rs"
```

### Step 12 · `crates/doc/src/bounds.rs`

Compute zero-tessellation `selection_or_scene_bounds`, `O(selected)` `World`/`Object`/`CPlane` Gumball frames in `active_gizmo_with_packet`, and delta left-multiplication in `transform_entities`.

```rust
--8<-- "laika_viewer/crates/doc/src/bounds.rs"
```

### Step 13 · `crates/doc/src/clip_doc.rs`

Build five-mode `ClipMode` `laika_rs::Plane` widgets, compute kept-side `world_clip_equation` half-spaces, and sync up to six planes in `sync_clipping_planes`.

```rust
--8<-- "laika_viewer/crates/doc/src/clip_doc.rs"
```

## Run and observe

Lint `laika-viewer-doc`, run its unit tests and doctest, check `wasm32` compilation, and inspect `target/tutorial-06-section.png`:

```sh
cargo clippy -p laika-viewer-doc --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-doc -- --nocapture
cargo check -p laika-viewer-doc --target wasm32-unknown-unknown
ls -lh target/tutorial-06-section.png
```

`section_plane_clips_multi_layer_brep_and_nurbs_document_to_png` builds `BRep::create_block_with_hole` on `Solids` and GPU-evaluated `Primitives::wave_surface` on `Shells`, clips at `[0.0, 0.0, -1.0, 165.0]` (`Z ≤ 165 mm`), and writes `target/tutorial-06-section.png`.

## Predict and try

Predict how `geom_revision` and `layer` lamps behave across transform `undo()` and parent visibility edits, then run both tests:

1. **Transform-only `undo()` (`cache.rs:205:211`):** After `doc.snapshot_for_undo()` and `doc.transform_entities(&[id], &Xform::translation(50.0, 0.0, 0.0))`, does `doc.undo()` change `doc.geom_revision`?
2. **Parent lamp masking (`layer.rs:236:255`):** Hiding `Assembly` above `Beams` (`visible = true`) yields what values for `doc.layer(beams).unwrap().visible` and `doc.is_layer_visible(beams)`?

```sh
cargo xtest -p laika-viewer-doc -- undo_and_redo_restore_exact_document_records_and_geometry --nocapture
cargo xtest -p laika-viewer-doc -- parent_lamp_hides_descendants_without_overwriting_child_lamp_state --nocapture
```

- **Zero geometry invalidation on transform `Ctrl+Z`:** Because every recorded op in `Transaction` has `kind() == "xform"` and `records`/`layers` are unchanged, `doc.undo()` calls `bump_instance_revision()` and leaves `doc.geom_revision == r0`.
- **Non-destructive child lamp:** `doc.layer(beams).unwrap().visible` remains `true` while `doc.is_layer_visible(beams)` evaluates to `false`.

## Question and answer

**Why does `CacheVal` in `BatchCache` (`cache.rs`) store `_pin: Geometry` alongside `Rc<DisplayBatch>` when keying by `Rc::as_ptr(r) as usize`?**

??? tip "Answer"
    Without holding an `Rc` clone inside `CacheVal`, deleting a geometry object could free its heap allocation and allow a newly created object to reuse the exact same memory address (an ABA collision), returning stale triangles for different geometry. Keeping `_pin: Geometry` guarantees the address stays unique for the lifetime of the cache entry.

## Validation

`laika-viewer-doc` compiles warning-free on `x86_64` and `wasm32-unknown-unknown`, passes `BatchCache`, layer, bounds, incremental `Transaction` undo/redo, and headless section-cut tests, and imports zero UI, `io`, or `engine` crates (`L3`).

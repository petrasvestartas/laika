# Tutorial 6 · CAD Document, Control Cages, Clipping Planes, Ray Picking, and Undo

## Goal

Build `laika-viewer-doc` (`L3`, `31` files) to pair `laika_rs::Session` objects and instances with `O(1)` `id_index` / `guid_index` lookup tables, a `256 MiB` shape-keyed `BatchCache`, cached per-row world transforms, two-tier `geom_revision` / `revision` tracking, a dirty-row log that refreshes only changed instance rows, a GPU scene v2 packet whose instanced rows share one pooled mesh, instance arrays drawn as one row per copy, a per-layer row index, hierarchical `Layer` lamps and locks, `ControlNet` cage editing, five-mode `ClipMode` half-spaces, `L3` headless CPU ray picking, and a `Transaction`-backed `UndoStack`.

![Horizontal Z = 595 mm section plane slicing the multi-layer showcase pavilion and tinting interior cut faces](../screenshots/tutorials/t06.png)

## How it works

`Document` owns the pure-CPU CAD state above `laika_rs::Session` without windowing or UI dependencies:

- **Lookup tables, `BatchCache` & two-revision tracking (`document.rs`, `cache.rs`):** Every `Session` object and `InstanceRef` registers under a 1-based `EntityId` with `O(1)` `id_index` and `guid_index` maps. `BatchCache` maps each pinned geometry `Rc` to a shape id and each shape to its `DisplayBatch` (`256 MiB`), so copies and instances of one shape tessellate once. `bump_revision()` advances both `geom_revision` and `revision` when geometry or clipping changes, while `bump_instance_revision()` advances only `revision` during transforms, visibility toggles, and selection changes.
- **Incremental `UndoStack` & `O(tree_depth)` `world_xform` (`undo.rs`, `ext.rs`):** `UndoPayload::{Open, Tx(Transaction), Wholesale}` combines `laika_rs::History` `Transaction` deltas with `Rc<[EntityRecord]>`, `Rc<[Layer]>`, and `Rc<[GraphEdge]>` structural sharing (`MAX_UNDO_STEPS = 64`, `MAX_UNDO_BYTES = 256 MiB`), `run_atomic` rolls back failed commands via `cancel_last_undo()`, and `world_xform` walks `session.get_node(guid)` ancestors in `O(tree_depth)`.
- **World rows, packet sync, fast bounds & `L3` CPU ray picking (`world.rs`, `session_load.rs`, `sync.rs`, `bounds.rs`, `ray_pick.rs`):** `load_session` mirrors `TreeNode` groups into `Layer`s and adds one row per object and per instance, `WorldRows` caches every row's world transform against `Session::revision`, `build_scene_packet` merges cached batches, `NurbsGpuTable` spans, and per-entity `RowSpan` slices, `refresh_packet_instances` rewrites only the rows the dirty log names (`dirty.rs`, `refresh.rs`) and every row after an untracked edit, `selection_or_scene_bounds` and `active_gizmo_with_packet` frame cameras and Gumballs from control-hull bounds, `PoolSync` (`pool_sync.rs`) puts each opaque row's cached `DisplayBatch` into the packet's `MeshPool` once and records the row's mesh id, and `ray_pick_packet` intersects `RowSpan` triangles, strokes, markers, and NURBS spans on the CPU.
- **Instance arrays & the layer row index (`array*.rs`, `layer_rows.rs`):** An instance array is one record whose object is drawn at `N` copy transforms, with optional per-copy colours, hidden flags and names. Its copies become packet rows after every record row; they share the record's cached batch, carry tagged pick slots that resolve to `(EntityId, copy index)`, and a per-copy edit marks only that copy's row. `LayerRows` keeps every layer's record rows and arrays, appended as objects arrive, so a layer toggle marks that layer's rows without scanning every record.
- **Layers, control cages & clipping planes (`layer.rs`, `selection.rs`, `control_net.rs`, `display.rs`, `clip_doc.rs`):** Ancestor lamps mask descendant visibility non-destructively across `32`-hop layer trees, `control_net` and `move_control_point` inspect and edit local CVs through `world_xform.inverse()`, and `sync_clipping_planes` packs up to `6` five-mode `ClipMode` half-spaces into `DisplaySettings`.

## Prerequisites and owned files

Requires [Tutorial 2](tutorial-two-geometry.md), [Tutorial 3](tutorial-three-mesh.md), and [Tutorial 5](tutorial-five-picking.md). Owns **31 files** in `crates/doc/`:

1. `crates/doc/Cargo.toml`
2. `crates/doc/src/lib.rs`
3. `crates/doc/src/cache.rs`
4. `crates/doc/src/layer.rs`
5. `crates/doc/src/selection.rs`
6. `crates/doc/src/control_net.rs`
7. `crates/doc/src/display.rs`
8. `crates/doc/src/document.rs`
9. `crates/doc/src/session_load.rs`
10. `crates/doc/src/undo.rs`
11. `crates/doc/src/sync.rs`
12. `crates/doc/src/ext.rs`
13. `crates/doc/src/bounds.rs`
14. `crates/doc/src/clip_doc.rs`
15. `crates/doc/src/ray_pick.rs`
16. `crates/doc/src/world.rs`
17. `crates/doc/src/dirty.rs`
18. `crates/doc/src/refresh.rs`
19. `crates/doc/src/dirty_tests.rs`
20. `crates/doc/src/dirty_bench.rs`
21. `crates/doc/src/layer_rows.rs`
22. `crates/doc/src/array.rs`
23. `crates/doc/src/array_sync.rs`
24. `crates/doc/src/array_refresh.rs`
25. `crates/doc/src/array_convert.rs`
26. `crates/doc/src/array_tests.rs`
27. `crates/doc/src/array_gpu_tests.rs`
28. `crates/doc/src/array_bench.rs`
29. `crates/doc/src/pool_sync.rs`
30. `crates/doc/src/pool_sync_tests.rs`
31. `crates/doc/src/warm.rs`

### Append-only checkpoint slice (`Stage 06`)

Append `laika-viewer-doc` to root `Cargo.toml` and `src/lib.rs`:

```toml
# Append to [workspace].members in root Cargo.toml:
    "crates/doc",

# Append to [workspace.dependencies]:
laika-viewer-doc = { path = "crates/doc" }

# Append to [dependencies] in root Cargo.toml:
laika-viewer-doc.workspace = true
```

```rust
// Append to root src/lib.rs (not crates/*/src/lib.rs):
pub use laika_viewer_doc as doc;
```

## Core code walkthrough

Each code block below is a read-only excerpt that explains an idea. Type the full files in **Build**.

### Shape-keyed `BatchCache`, `O(tree_depth)` `world_xform` & two-revision sync (`crates/doc/src/cache.rs:16:147`, `crates/doc/src/ext.rs:20:69`, `crates/doc/src/bounds.rs:128:163`)

Dragging a 3D Gumball handle or toggling selection moves existing `Session` objects in world space without altering their local `BRep`, `Mesh`, or NURBS definitions. Separating `geom_revision` from `revision` lets `Document` cache local `DisplayBatch`es per shape and refresh per-row matrices without re-tessellating.

![split_world_xform 3×3 f32 + f64 decomposition and Arvo O(1) affine AABB drag sync](../screenshots/tutorials/explain-06-document.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 16–147 of `crates/doc/src/cache.rs`. Type the full file in [Step 3 · `cache.rs`](#step-3-cratesdocsrccachers).

```rust
--8<-- "laika_viewer/crates/doc/src/cache.rs:16:147"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 20–69 of `crates/doc/src/ext.rs`. Type the full file in [Step 12 · `ext.rs`](#step-12-cratesdocsrcextrs).

```rust
--8<-- "laika_viewer/crates/doc/src/ext.rs:20:69"
```

- **Shape-keyed caching (`BatchCache`):** `shapes` maps `(tag, Rc::as_ptr)` to a shape id and keeps `pin: Geometry` so a freed address cannot alias new geometry; `batches` keys `DisplayBatch`es (`≤ 8 MiB` each, `256 MiB` total) by `(shape, layer_rgba, edge_rgba, features)`. `add_geometry` and `duplicate_layer` give a copy its source's shape (`share`), and an instance row draws its definition's `Rc`, so `N` placements of one shape tessellate once. A full cache does not evict in a scan: an amortised `room` sweep drops only shapes nothing else holds and batches unused for a whole build, and a batch that still does not fit is drawn uncached.
- **Prepare in slices (`warm.rs`):** Turning solids into triangles is the slow part of opening a scene. `prepare_shapes(first_row, has_time)` stops when `has_time()` returns `false` and returns the row to continue from, so [Tutorial 13](tutorial-twelve-web.md) spreads the work over many frames. `build_scene_packet` then finds every shape in the cache.
- **Element features are hidden by default:** An `Element` can carry the outlines of its joints, cuts and drills. `Element Features` switches `DisplaySettings::element_interactions`; while it is off, the outlines are skipped, and switching it on only adds them to the cached solids, so nothing is tessellated again.
- **`O(tree_depth)` `world_xform` (`ext.rs`):** Single-entity queries (`control_net`, `move_control_point`, `active_gizmo`, `entity_world_bounds`) walk `session.get_node(guid)` parent links up to `64` levels directly from `session.xforms`.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 128–163 of `crates/doc/src/bounds.rs`. Type the full file in [Step 13 · `bounds.rs`](#step-13-cratesdocsrcboundsrs).

```rust
--8<-- "laika_viewer/crates/doc/src/bounds.rs:128:163"
```

- **Instance-only revision updates:** `transform_entities` (`bounds.rs`) marks its moved rows and bumps only `revision` whenever no clipping plane moves, so `refresh_packet_instances` updates `pkt.instances`, `world_translations_mm`, and `solid_min_z_mm` from `WorldRows` while `SceneGpu::upload` rewrites only rows of `instance_buf` and `translation_buf` (see the dirty-row section below). `active_gizmo_with_packet` resolves `World`, `Object`, and `CPlane` Gumball frames in `O(selected)` from `pkt.row_world_bounds`.

### Cached world rows, undo-free drag previews & session instances (`crates/doc/src/world.rs:11:28`, `crates/doc/src/dirty.rs:122:181`)

A transform-only refresh runs every drag frame, so it must not rebuild a guid-keyed world-transform map for the whole session: at `100,000` rows that map alone costs about `95 ms`. `WorldRows` keeps one world `Xform` per record row, keyed by `(geom_revision, Session::revision, rows)`.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 11–28 of `crates/doc/src/world.rs`. Type the full file in [Step 16 · `world.rs`](#step-16-cratesdocsrcworldrs).

```rust
--8<-- "laika_viewer/crates/doc/src/world.rs:11:28"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 122–181 of `crates/doc/src/dirty.rs`. Type the full file in [Step 17 · `dirty.rs`](#step-17-cratesdocsrcdirtyrs).

```rust
--8<-- "laika_viewer/crates/doc/src/dirty.rs:122:181"
```

- **Exact incremental updates:** `put_local_xform` (`dirty.rs`) writes a row's LOCAL matrix in place and, when the row is a tree leaf, its world matrix as `parent * local`, then re-stamps the key with the new `Session::revision`. A row with children, or a group moved by `place_node_xform`, recomputes the world matrices of its subtree top-down with the same products. Any other `Session` edit (undo, a command calling `set_xform`) leaves the key stale, and the next `world_rows()` recomputes every row in one memoised tree pass.
- **Undo-free previews:** `place_xforms(delta, bases, false)` sets `delta * base` without recording a `History` op, so a Gumball drag records only its first and final pose. Each call marks the rows it moved in the dirty log, so the next refresh rewrites only those.
- **Instances:** `row_guids` lists `Session::order()` objects and then `InstanceRef`s; `row_geometry` resolves an instance row to its definition, so the instance draws, picks, selects, and transforms like an object while its batch comes from the definition's single cached tessellation. Its world transform is its placement composed with its tree parents, and `FLAG_COLOR` / `FLAG_HIDDEN` override colour and visibility.

### Dirty rows: refresh and upload only what changed (`crates/doc/src/dirty.rs:99:120`, `183:223`, `crates/doc/src/refresh.rs:37:97`, `120:169`)

Dragging one object in a `1,000,000`-row scene used to rewrite and upload every `112 B` instance row and `16 B` translation, `67 ms` of CPU and `122 MiB` per frame. The document now keeps a log of the rows an edit changed, and the refresh rewrites only those.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 99–120 of `crates/doc/src/dirty.rs`. Type the full file in [Step 17 · `dirty.rs`](#step-17-cratesdocsrcdirtyrs).

```rust
--8<-- "laika_viewer/crates/doc/src/dirty.rs:99:120"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 183–223 of `crates/doc/src/dirty.rs`. Type the full file in [Step 17 · `dirty.rs`](#step-17-cratesdocsrcdirtyrs).

```rust
--8<-- "laika_viewer/crates/doc/src/dirty.rs:183:223"
```

- **Marking (`dirty.rs`):** `touch_rows(change, rows)` and `touch_entities` mark hidden or recoloured rows and bump `revision`; `touch_flags()` only bumps it, because the refresh compares selection, hover and the effective layer lamps with the state the packet last showed. `mark_subtree` walks the session tree below a moved group and marks every row it reaches. More rows than `dirty_row_cap(n) = max(n / 8, 64)`, `bump_instance_revision()` and `Session` edits that bypass these calls (checked against `Session::revision`) refresh every row.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 37–97 of `crates/doc/src/refresh.rs`. Type the full file in [Step 18 · `refresh.rs`](#step-18-cratesdocsrcrefreshrs).

```rust
--8<-- "laika_viewer/crates/doc/src/refresh.rs:37:97"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 120–169 of `crates/doc/src/refresh.rs`. Type the full file in [Step 18 · `refresh.rs`](#step-18-cratesdocsrcrefreshrs).

```rust
--8<-- "laika_viewer/crates/doc/src/refresh.rs:120:169"
```

- **Refresh (`refresh.rs`):** `plan_rows` accepts the log only when the packet is the one the previous refresh produced (same document, revision, geometry revision and session revision); it adds the rows whose selection or hover changed and the rows of layers whose lamp flipped. `write_row` is the same per-row code for one row or all of them, so an incremental packet equals a rebuilt one byte for byte (`dirty_tests.rs` checks this after random edits, undo and redo). `SolidBlocks` keeps the visible solid box exact through moves that shrink it, `placement_revision` advances only when a row moved or changed visibility, and `dirty_rows` / `dirty_base` tell `SceneGpu::upload` which byte ranges to write ([Tutorial 4](tutorial-four-render.md)).

### `Transaction`-backed `UndoStack` & `Rc` structural sharing (`crates/doc/src/undo.rs:19:48`, `51:87`, `153:260`)

Most CAD commands mutate a handful of transforms, geometry pointers, or layer attributes. Recording `laika_rs::History` `Transaction` deltas alongside reference-counted `Rc<[EntityRecord]>`, `Rc<[Layer]>`, and `Rc<[GraphEdge]>` slices keeps undo/redo bounded and fast while still supporting whole-scene file opens.

![5-mode ClipMode half-space normal construction and bounded 64-step undo_stack with run_atomic rollback](../screenshots/tutorials/explain-06-clip-undo.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 19–48 of `crates/doc/src/undo.rs`. Type the full file in [Step 10 · `undo.rs`](#step-10-cratesdocsrcundors).

```rust
--8<-- "laika_viewer/crates/doc/src/undo.rs:19:48"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 51–87 of `crates/doc/src/undo.rs`. Type the full file in [Step 10 · `undo.rs`](#step-10-cratesdocsrcundors).

```rust
--8<-- "laika_viewer/crates/doc/src/undo.rs:51:87"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 153–260 of `crates/doc/src/undo.rs`. Type the full file in [Step 10 · `undo.rs`](#step-10-cratesdocsrcundors).

```rust
--8<-- "laika_viewer/crates/doc/src/undo.rs:153:260"
```

- **Three-state `UndoPayload`:** `snapshot_for_undo` seals any open `Transaction` into `UndoPayload::Tx(tx)` (trimming oldest steps past `MAX_UNDO_STEPS = 64` or `MAX_UNDO_BYTES = 256 MiB`) and opens a fresh `Transaction::new("doc")` under `UndoPayload::Open`, whereas `load_session` and `adopt_loaded` park whole-scene replacements in `UndoPayload::Wholesale(Box<Session>)`.
- **Transform `Ctrl+Z` & atomic rollback:** When every op in `tx.ops` has `kind() == "xform"` and `records`/`layers` match (`same_meta`), `apply_meta` calls `bump_instance_revision()` so `Ctrl+Z` and `Ctrl+Y` reuse cached GPU geometry buffers, while reconciling `session.graph` against `Rc<[GraphEdge]>`. Inside `run_atomic`, any `Err` calls `cancel_last_undo()` and restores `redo_stack`.

### `ControlNet` cage editing & five-mode `ClipMode` half-spaces (`crates/doc/src/control_net.rs:95:174`, `crates/doc/src/clip_doc.rs:47:144`)

`Controls` (`F10`) mode exposes the underlying control polygon of curves, surfaces, polylines, and meshes in world millimetres, while `ClipMode` constructs interactive `laika_rs::Plane` widgets whose world transforms drive GPU section planes.

![3D NURBS ControlNet cage editing via inverse world_xform and World/Object/CPlane GizmoAlign frames](../screenshots/tutorials/explain-06-control-net.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 95–174 of `crates/doc/src/control_net.rs`. Type the full file in [Step 6 · `control_net.rs`](#step-6-cratesdocsrccontrol_netrs).

```rust
--8<-- "laika_viewer/crates/doc/src/control_net.rs:95:174"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 47–144 of `crates/doc/src/clip_doc.rs`. Type the full file in [Step 14 · `clip_doc.rs`](#step-14-cratesdocsrcclip_docrs).

```rust
--8<-- "laika_viewer/crates/doc/src/clip_doc.rs:47:144"
```

- **Homogeneous control cages & inverse-transform edits (`control_net.rs`):** `control_net` projects 4D rational CVs `(wx, wy, wz, w)` via `euclid_4d` (`≤ 4,096` points) and connects curve/UV lattice links; `move_control_point` maps target world coordinates through `world_xform.inverse()` before replacing the local `Point`, `Line`, `Polyline`, `NurbsCurve`, `NurbsSurface`, or `Mesh` vertex in `edit_cv`.
- **Kept-side half-spaces (`clip_doc.rs`):** `clip_plane_from_mode` (`Normal`, `ThreePoint`, `Xy`, `Yz`, `Zx`) and `world_clip_equation` orient `n = -unit(x × y)` (`n · p + d ≥ 0`) across up to `6` visible `"Clipping Plane"` entities.

### `RowSpan` `ScenePacket` assembly & `L3` headless CPU ray picking (`crates/doc/src/sync.rs:20:265`, `crates/doc/src/ray_pick.rs:17:119`)

Interactive viewports pick via `Rg32Uint` GPU tiles ([Tutorial 5](tutorial-five-picking.md)), while headless CLI and MCP tools often query object hits without opening a GPU adapter. Storing exact per-entity `RowSpan` ranges inside `ScenePacket` lets `ray_pick.rs` intersect triangles, strokes, markers, and `NurbsGpuTable` spans directly on the CPU.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 20–265 of `crates/doc/src/sync.rs`. Type the full file in [Step 11 · `sync.rs`](#step-11-cratesdocsrcsyncrs).

```rust
--8<-- "laika_viewer/crates/doc/src/sync.rs:20:265"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 17–119 of `crates/doc/src/ray_pick.rs`. Type the full file in [Step 15 · `ray_pick.rs`](#step-15-cratesdocsrcray_pickrs).

```rust
--8<-- "laika_viewer/crates/doc/src/ray_pick.rs:17:119"
```

- **`build_scene_packet` (`sync.rs`):** Pulls `Rc<DisplayBatch>` entries from `BatchCache` (an instance row uses its definition's), places them with `WorldRows`, resolves face colours (`rec.face_color` → instance `FLAG_COLOR` → `TreeNode`/ancestor group → `Layer.color` → `theme.surface_clay`), merges per-entity NURBS spans via `packet.nurbs.append_entity` + `finish_translucent_surfaces`, places translucent mesh indices after `opaque_index_count`, and records per-entity `RowSpan` `[start, end)` slices.
- **`ray_pick_packet` & `screen_ray_pick` (`ray_pick.rs`):** Unprojects viewport pixels via `OrbitCamera::screen_ray_mm`, culls each visible row's `row_world_bounds` AABB (`ray_hits_aabb`), tests Möller–Trumbore triangles (`ray_triangle_t`), stroke/marker segments (`ray_segment_hit`), and sampled `NurbsGpuTable` curves/surfaces (`pick_nurbs_row`), and filters hits against active `clip_planes`.

### Instance arrays: one record, `N` copy rows, tagged pick slots & the layer row index (`crates/doc/src/array.rs:85:113`, `crates/doc/src/array_sync.rs:106:122`, `187:199`, `crates/doc/src/array_refresh.rs:125:175`, `crates/doc/src/layer_rows.rs:57:84`)

A wall of `100,000` identical bricks as plain objects costs `100,000` records, session objects and guids. An instance array keeps one record and one session object, and a list of copy transforms (`InstanceArray`, [Tutorial 1](tutorial-one-model.md)). The packet still needs one row per copy so the GPU can place, colour, hide and pick each copy alone, so copies get rows after all record rows: `packet_row_count()` is `records.len()` plus every array's copy count, and `array_rows()` lays the arrays out in record order.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 85–113 of `crates/doc/src/array.rs`. Type the full file in [Step 22 · `array.rs`](#step-22-cratesdocsrcarrayrs).

```rust
--8<-- "laika_viewer/crates/doc/src/array.rs:85:113"
```

`append_array_rows` runs at the end of `build_scene_packet`, through one hook in `sync.rs`. Each copy takes the array's cached batch (one tessellation for every copy, like copies of one shape), places it at `world(record) · transforms[k]`, styles it with `copy_style` (its own colour, else the record's), and writes `copy_slot(row)` as the pick slot. The array's own record row stays an empty hidden placeholder.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 106–122 of `crates/doc/src/array_sync.rs`. Type the full file in [Step 23 · `array_sync.rs`](#step-23-cratesdocsrcarray_syncrs).

```rust
--8<-- "laika_viewer/crates/doc/src/array_sync.rs:106:122"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 187–199 of `crates/doc/src/array_sync.rs`. Type the full file in [Step 23 · `array_sync.rs`](#step-23-cratesdocsrcarray_syncrs).

```rust
--8<-- "laika_viewer/crates/doc/src/array_sync.rs:187:199"
```

`set_copy_xform`, `set_copy_color` and `set_copy_visible` mark only the copy's row; a move of the whole array marks its record row, and `extend_copy_rows` adds that array's copy rows to the refresh. Selection and hover of single copies (`SelectionState::copies`, `hovered_copy`) are compared with what the packet last showed, like record selection.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 125–175 of `crates/doc/src/array_refresh.rs`. Type the full file in [Step 24 · `array_refresh.rs`](#step-24-cratesdocsrcarray_refreshrs).

```rust
--8<-- "laika_viewer/crates/doc/src/array_refresh.rs:125:175"
```

A layer toggle used to scan every record for the layer's rows (`7.7 ms` at `1,000,000` rows). `LayerRows` keeps each layer's record rows as coalesced ranges and its arrays; `register_object` appends a new row without a rebuild, and other structure changes rebuild it once on the next query.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 57–84 of `crates/doc/src/layer_rows.rs`. Type the full file in [Step 21 · `layer_rows.rs`](#step-21-cratesdocsrclayer_rowsrs).

```rust
--8<-- "laika_viewer/crates/doc/src/layer_rows.rs:57:84"
```

- **Persistence:** `.laika` archives store arrays in their own `instance_arrays` field (record guid plus the copy columns); the session protobuf holds the geometry once. No `laika_proto` change is needed. OBJ export writes every shown copy.
- **Convert and explode (`array_convert.rs`):** `convert_to_instance_array` accepts copies that share a geometry `Rc` or encode to the same bytes, on one layer with the same lock, edge colour, alpha and text; `explode_instance_array` gives back plain copies with their names, colours, visibility and world placements, so explode after convert restores the records.

### GPU scene v2 packets: one pooled mesh per cached batch (`crates/doc/src/pool_sync.rs:57:140`)

`BatchCache` already tessellates a shape once, but v1 `build_scene_packet` still copied that batch's vertices and indices once per row. Unless `Document::gpu_scene_v2` is `SceneV2::Off`, `PoolSync` keys the packet's `MeshPool` by the cached `Rc<DisplayBatch>`, so `240,000` instances of a brick add `240,000` mesh ids and one brick.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 57–140 of `crates/doc/src/pool_sync.rs`. Type the full file in [Step 29 · `pool_sync.rs`](#step-29-cratesdocsrcpool_syncrs).

```rust
--8<-- "laika_viewer/crates/doc/src/pool_sync.rs:57:140"
```

- **What stays indexed (`row_geometry`):** Shown translucent rows keep their v1 vertices and indices after `opaque_index_count`, so blending order and v1 frustum culling are unchanged for them. Opaque rows, hidden translucent rows and every other row whose batch has triangles return empty slices once their batch is in the pool; strokes, markers and NURBS spans are untouched.
- **Key and lifetime:** The map holds an `Rc` clone of each batch for the pass, so a batch pointer cannot be freed and reused for another batch while `build_scene_packet` runs (the same ABA guard as `BatchCache`'s `pin`).
- **Fallback (`finish`):** Rows without a mesh get `NO_MESH`. When the pool, the `32 B` per-row cull records or the culling scratch would exceed one `128 MiB` storage binding, `unpool` turns the packet back into a v1 packet, so a scene never fails to draw. The default `SceneV2::Auto` also unpools when per-frame GPU culling would not pay (`chain_pays`: under `2²⁰` indices, or under `32` indices per `(row, cluster)` pair), because v1 measured as fast or faster there ([performance patterns](../performance-patterns.md#gpu-scene-v2-pooled-meshes-and-cluster-culling)); `LAIKA_SCENE_V2=1` forces `SceneV2::On` and `LAIKA_SCENE_V2=0` `SceneV2::Off`.
- **Moves stay `O(changed rows)`:** A move rewrites the row's `InstanceRow` and translation as before and the row's `32 B` `InstanceCull`; the pooled vertices are never uploaded again ([Tutorial 4](tutorial-four-render.md)).

## Build

### Step 1 · `crates/doc/Cargo.toml`

Declares the `L3` `laika-viewer-doc` manifest linking `model`, `geometry`, `mesh`, `render`, `laika_rs`, and `serde` without UI or windowing dependencies.

```toml
--8<-- "laika_viewer/crates/doc/Cargo.toml"
```

### Step 2 · `crates/doc/src/lib.rs`

Exports all `14` `doc` submodules (`cache` `pub(crate)`) and re-exports the document, layer, selection, `ControlNet`, clipping, `ray_pick`, and snap bitmask types.

```rust
--8<-- "laika_viewer/crates/doc/src/lib.rs"
```

### Step 3 · `crates/doc/src/cache.rs`

Implements the `256 MiB` shape-keyed `BatchCache` (shared by copies and instances), `O(1)` `id_index` / `guid_index` lookup methods (`row_of`, `record_by_guid`), `delete_entities`, and undo/redo unit tests.

```rust
--8<-- "laika_viewer/crates/doc/src/cache.rs"
```

### Step 4 · `crates/doc/src/layer.rs`

Manages hierarchical `Layer` trees (`32`-hop ancestor cap, `4,096`-layer walk) with non-destructive parent visibility masking, colour sync, subtree deletion, and duplication.

```rust
--8<-- "laika_viewer/crates/doc/src/layer.rs"
```

### Step 5 · `crates/doc/src/selection.rs`

Defines multi-granularity `SelectionMode` (`Object`, `Edge`, `Face`, `Controls`), `SubTarget`, `SelectionState`, and three-stage `escape()` step-down.

```rust
--8<-- "laika_viewer/crates/doc/src/selection.rs"
```

### Step 6 · `crates/doc/src/control_net.rs`

Extracts world-space `ControlNet` cages (`ControlId`, `control_net`) across CAD primitives and applies inverse-transform local CV edits in `move_control_point`.

```rust
--8<-- "laika_viewer/crates/doc/src/control_net.rs"
```

### Step 7 · `crates/doc/src/display.rs`

Stores `DisplaySettings`, `SNAP_*` `OSnap` bitmasks, and `GizmoSettings`, merging up to six active clipping planes into `RenderOptions`.

```rust
--8<-- "laika_viewer/crates/doc/src/display.rs"
```

### Step 8 · `crates/doc/src/document.rs`

Defines `Document` and `EntityRecord`, `O(1)` index maintenance in `register_object`, typed geometry insertion methods (`add_point` through `add_plane`), and `revision` / `geom_revision` counters.

```rust
--8<-- "laika_viewer/crates/doc/src/document.rs"
```

### Step 9 · `crates/doc/src/session_load.rs`

Maps `TreeNode` hierarchies into `Layer`s in `load_session` (objects and instances) and tests multi-layer section rendering.

```rust
--8<-- "laika_viewer/crates/doc/src/session_load.rs"
```

### Step 10 · `crates/doc/src/undo.rs`

Implements the `64`-step / `256 MiB` `Transaction`-backed `UndoStack` (`UndoPayload::{Open, Tx, Wholesale}`), `Rc` metadata sharing, and `graph_edges` reconciliation.

```rust
--8<-- "laika_viewer/crates/doc/src/undo.rs"
```

### Step 11 · `crates/doc/src/sync.rs`

Assembles `ScenePacket`, per-entity `RowSpan` slices, `NurbsGpuTable` spans, world `AABB`, `solid_min_z_mm`, `≤ 1,024` `SnapCandidate`s, and opaque-before-translucent buffers in `build_scene_packet`.

```rust
--8<-- "laika_viewer/crates/doc/src/sync.rs"
```

### Step 12 · `crates/doc/src/ext.rs`

Provides `run_atomic` (`cancel_last_undo`), `O(tree_depth)` `world_xform`, `clear_transient`, `world_nurbs_curve`, GUID-refreshed, batch-sharing `add_geometry`, `append_session`, and `adopt_loaded`.

```rust
--8<-- "laika_viewer/crates/doc/src/ext.rs"
```

### Step 13 · `crates/doc/src/bounds.rs`

Computes control-hull `selection_or_scene_bounds`, `O(selected)` `World`/`Object`/`CPlane` Gumball frames in `active_gizmo_with_packet`, and left-multiplied `transform_entities`.

```rust
--8<-- "laika_viewer/crates/doc/src/bounds.rs"
```

### Step 14 · `crates/doc/src/clip_doc.rs`

Builds five-mode `ClipMode` `laika_rs::Plane` widgets, computes kept-side `world_clip_equation` half-spaces, and syncs up to six planes in `sync_clipping_planes`.

```rust
--8<-- "laika_viewer/crates/doc/src/clip_doc.rs"
```

### Step 15 · `crates/doc/src/ray_pick.rs`

Implements pure-CPU `L3` ray picking (`screen_ray_pick`, `ray_pick_packet`) over `RowSpan` AABBs, Möller–Trumbore triangles, segments, and `NurbsGpuTable` spans, with solid-hole and curve tests.

```rust
--8<-- "laika_viewer/crates/doc/src/ray_pick.rs"
```

### Step 16 · `crates/doc/src/world.rs`

Caches per-row world transforms (`WorldRows`) and resolves `InstanceRef` rows to their definitions.

```rust
--8<-- "laika_viewer/crates/doc/src/world.rs"
```

### Step 17 · `crates/doc/src/dirty.rs`

Defines `RowChange` and the dirty-row log, the `touch_rows` / `touch_entities` / `touch_flags` marking calls, and the tracked `place_xforms` and `place_node_xform` that keep `WorldRows` exact while marking moved subtrees.

```rust
--8<-- "laika_viewer/crates/doc/src/dirty.rs"
```

### Step 18 · `crates/doc/src/refresh.rs`

Rewrites only the dirty rows of a packet (every row after an untracked edit), keeps `SolidBlocks`, `solid_min_z_mm` and `placement_revision` exact, and hands the changed row ranges to `SceneGpu::upload`.

```rust
--8<-- "laika_viewer/crates/doc/src/refresh.rs"
```

### Step 19 · `crates/doc/src/dirty_tests.rs`

Applies seeded random moves, hides, layer toggles, selection, hover, colour, group moves, undo and redo, and checks every incremental packet against a rebuilt one row for row, plus the subtree, cap and placement-revision rules.

```rust
--8<-- "laika_viewer/crates/doc/src/dirty_tests.rs"
```

### Step 20 · `crates/doc/src/dirty_bench.rs`

Times edits, refreshes, uploads and whole `1920×1080` drag frames on `100,000` and `1,000,000` instance rows and reports the bytes uploaded (`--ignored`).

```rust
--8<-- "laika_viewer/crates/doc/src/dirty_bench.rs"
```

### Step 21 · `crates/doc/src/layer_rows.rs`

Keeps each layer's record rows and arrays (`LayerRows`), appended as objects arrive and rebuilt after other structure changes, and answers a layer toggle's rows without a record scan.

```rust
--8<-- "laika_viewer/crates/doc/src/layer_rows.rs"
```

### Step 22 · `crates/doc/src/array.rs`

Stores instance arrays beside the records (`ArrayStore`), lays their copies out after the record rows (`array_rows`), and gets or sets one copy's transform, colour and visibility, marking only that copy's row.

```rust
--8<-- "laika_viewer/crates/doc/src/array.rs"
```

### Step 23 · `crates/doc/src/array_sync.rs`

Appends one packet row per copy at the end of `build_scene_packet`: the array's cached batch at `world · transforms[k]`, the copy's style and a tagged pick slot.

```rust
--8<-- "laika_viewer/crates/doc/src/array_sync.rs"
```

### Step 24 · `crates/doc/src/array_refresh.rs`

Rewrites copy rows in an incremental refresh, adds the rows of moved arrays and of copies whose selection or hover changed, and refreshes hover flags on the fast path.

```rust
--8<-- "laika_viewer/crates/doc/src/array_refresh.rs"
```

### Step 25 · `crates/doc/src/array_convert.rs`

Converts identical plain copies into one array and explodes an array back, and gives the rows, bounds and export placements of selected arrays and copies.

```rust
--8<-- "laika_viewer/crates/doc/src/array_convert.rs"
```

### Step 26 · `crates/doc/src/array_tests.rs`

Checks copy rows, pick slots and the shared batch, explode after convert, per-copy dirty rows and highlight, undo, and a layer toggle that marks only its rows; also holds the random copy edits of the dirty-row property test.

```rust
--8<-- "laika_viewer/crates/doc/src/array_tests.rs"
```

### Step 27 · `crates/doc/src/array_gpu_tests.rs`

On a shared label-free GPU device (skipped without an adapter): picks every copy of a grid as `(array, index)`, checks that a selected copy is the only highlighted one, and compares an array's pixels with its exploded copies.

```rust
--8<-- "laika_viewer/crates/doc/src/array_gpu_tests.rs"
```

### Step 28 · `crates/doc/src/array_bench.rs`

Times load, packet build, memory, selecting and moving one copy for plain copies against one array, and a layer toggle with and without the layer row index (`--ignored`).

```rust
--8<-- "laika_viewer/crates/doc/src/array_bench.rs"
```

### Step 29 · `crates/doc/src/pool_sync.rs`

Builds GPU scene v2 packets: `PoolSync` inserts each opaque row's cached `DisplayBatch` into the packet's `MeshPool` once, records the row's mesh id, and falls back to a v1 packet when the pool would not fit one storage binding or, in the default `SceneV2::Auto`, when GPU culling would not pay.

```rust
--8<-- "laika_viewer/crates/doc/src/pool_sync.rs"
```

### Step 30 · `crates/doc/src/pool_sync_tests.rs`

Checks that the copies of an instance array share one pool mesh under `SceneV2::On`, that `SceneV2::Auto` keeps the small grid a v1 packet, and on the shared array test device (skipped without an adapter) that the pooled array draws the v1 pixels and picks every copy as `(array, index)` through the pulled pick draw.

```rust
--8<-- "laika_viewer/crates/doc/src/pool_sync_tests.rs"
```

### Step 31 · `crates/doc/src/warm.rs`

Fills the `BatchCache` a few rows at a time (`prepare_shapes`) and adds element features to cached solids when `DisplaySettings::element_interactions` is on (`BatchCache::extract`).

```rust
--8<-- "laika_viewer/crates/doc/src/warm.rs"
```

## Run and observe

Lint `laika-viewer-doc`, run its twenty-four unit tests and doctest, check `wasm32` compilation, and inspect `target/tutorial-06-section.png`:

```sh
cargo clippy -p laika-viewer-doc --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-doc -- --nocapture
cargo check -p laika-viewer-doc --target wasm32-unknown-unknown
ls -lh target/tutorial-06-section.png
```

All twenty-four unit tests (`prepared_slices_build_the_same_packet_without_more_tessellation`, `element_features_are_hidden_until_switched_on`, `undo_and_redo_restore_exact_document_records_and_geometry`, `parent_lamp_hides_descendants_without_overwriting_child_lamp_state`, `layer_delete_and_duplicate_keep_o1_record_indexes_exact`, `headless_ray_and_screen_pick_resolve_solids_holes_and_curves`, `object_drawn_empty_adds_no_bounds`, `section_plane_clips_multi_layer_brep_and_nurbs_document_to_png`, `session_instances_draw_one_cached_batch_at_their_world_placement_and_pick`, `previews_keep_world_rows_exact_and_copies_share_one_batch`, `random_edits_refresh_to_the_same_rows_as_a_rebuild`, `group_move_marks_only_its_subtree_and_keeps_world_rows_exact`, `more_dirty_rows_than_the_cap_refresh_the_whole_packet`, `selection_and_colour_keep_the_placement_revision_and_moves_bump_it`, `layer_index_follows_appends_reassignments_and_arrays`, `copies_draw_after_the_records_share_one_batch_and_resolve_picks`, `explode_after_convert_restores_records_placements_colours_and_layers`, `per_copy_edits_mark_only_their_rows_and_whole_array_moves_mark_all`, `undo_restores_copy_edits_and_layer_toggle_marks_only_that_layers_rows`, and the three GPU tests `gpu_pick_returns_the_array_and_copy_index_for_every_copy_of_a_grid`, `selecting_one_copy_highlights_only_that_copy`, `an_array_draws_the_same_pixels_as_its_exploded_plain_copies`, `array_copies_share_one_pool_mesh_and_auto_keeps_small_scenes_v1` and `pooled_array_draws_the_v1_pixels_and_picks_every_copy`; the GPU tests return early without a GPU adapter) plus the `lib.rs` doc-test pass. The ignored `rows_benchmark` prints the dirty-row table of [`performance-patterns.md`](../performance-patterns.md#dirty-instance-rows), and the ignored `array_bench` tests print the instance-array table of [`performance-patterns.md`](../performance-patterns.md#instance-arrays).

## Predict and try

Predict how `geom_revision`, `layer` lamps, and `ray_pick_packet` behave across transform `undo()`, parent visibility edits, and perforated solids, then run the filters:

1. **Transform-only `undo()` (`cache.rs:264:268`):** After `doc.snapshot_for_undo()` and `doc.transform_entities(&[id], &Xform::translation(50.0, 0.0, 0.0))`, does `doc.undo()` change `doc.geom_revision`?
2. **Perforated `BRep` hole ray (`ray_pick.rs:250:263`):** Shooting a vertical `-Z` ray from `[0.0, 0.0, 500.0]` through the axial hole of `BRep::create_block_with_hole(240.0, 240.0, 80.0, 60.0)` returns what `Option<EntityId>`?

```sh
cargo xtest -p laika-viewer-doc -- undo_and_redo_restore_exact_document_records_and_geometry --nocapture
cargo xtest -p laika-viewer-doc -- parent_lamp_hides_descendants_without_overwriting_child_lamp_state --nocapture
cargo xtest -p laika-viewer-doc -- headless_ray_and_screen_pick_resolve_solids_holes_and_curves --nocapture
```

- **Preserved `geom_revision` on transform `Ctrl+Z`:** Because every recorded op in `Transaction` has `kind() == "xform"` and `records`/`layers` are unchanged, `doc.undo()` calls `bump_instance_revision()` and leaves `doc.geom_revision == r0`.
- **Exact hole pass-through & parent lamp masking:** The central ray `[0.0, 0.0, 500.0]` passes cleanly through the `r = 60 mm` bore (`None`) while `[90.0, 0.0, 500.0]` hits `Some(id)`, and hiding `Assembly` leaves child `visible == true` while `is_layer_visible` returns `false`.

## Question and answer

**Why does `Shape` in `BatchCache` (`cache.rs`) store `pin: Geometry` when keying shapes by `Rc::as_ptr(r) as usize`?**

??? tip "Answer"
    Without holding an `Rc` clone inside `Shape`, deleting a geometry object could free its heap allocation and allow a newly created object to reuse the exact same memory address (an ABA collision), returning stale triangles for different geometry. Keeping `pin: Geometry` guarantees the address stays unique while the shape entry lives; the sweep drops an entry only when `pin` is the last reference.

## Validation

`laika-viewer-doc` compiles warning-free on `x86_64` and `wasm32-unknown-unknown`, passes `BatchCache`, layer, bounds, `Transaction` undo/redo, CPU `ray_pick`, session-instance, world-row, dirty-row, and headless section-cut tests, and imports zero UI, `io`, or `engine` crates (`L3`). An instance row draws its definition only: per-instance `features` are not drawn, and geometry-editing commands (copy, explode, trim) skip instance rows.

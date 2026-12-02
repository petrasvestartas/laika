# Tutorial 6 · CAD Document, Control Cages, Clipping Planes, and Lossless Undo

## Goal

Build the `L3` `laika-viewer-doc` crate (`bounds`, `clip_doc`, `display`, `document`, `ext`, `layer`, `selection`, `sync`, and `undo`) uniting `laika_rs::Session` geometry, hierarchical `Layer` visibility and locking, multi-granularity `SelectionState` and 3D NURBS `ControlNet` cage editing, five-mode `ClipMode` half-space sectioning, a bounded `64`-step transactional `undo_stack`, and two-tier `ScenePacket` synchronization.

![Horizontal Z = 595 mm section plane slicing the multi-layer showcase pavilion and tinting interior cut faces](../screenshots/tutorials/t06.png)

## How it works

A CAD application serves interactive viewports, command-line scripts, file importers, and headless automation from a single in-memory model. `laika-viewer-doc` defines that model as `Document`: a pure CPU state machine with zero windowing or UI dependencies that pairs an analytical `laika_rs::Session` kernel graph with viewer-level organization (`EntityRecord`, hierarchical `Layer` trees, `SelectionState`, `OrbitCamera`, `CPlane`, `SnapConfig`, `GizmoSettings`, `DisplaySettings`, and `ThemeTokens`). Every geometry object inserted into `Session` (`Point`, `Line`, `Polyline`, `NurbsCurve`, `NurbsSurface`, `Mesh`, `BRep`, `Element`, `PointCloud`, or `Plane`) receives a stable 1-based `EntityId` linked to its kernel GUID and owning `LayerId`.

To keep large timber and BRep assemblies responsive during interactive drags, `Document` separates **`geom_revision`** from **`revision`**. Adding, deleting, replacing, or recoloring geometry calls `bump_revision()`, advancing both counters so the renderer rebuilds vertex and stroke buffers via `build_scene_packet`. Pure rigid/affine object drags and selection changes call `bump_instance_revision()`, advancing only `revision`: `refresh_packet_instances` then decomposes each object's 4×4 `f64` world matrix via `split_world_xform` into a 3×3 `f32` rotation-scale matrix (`InstanceRow.model`) plus an exact `[f64; 3]` millimetre translation (`world_translations_mm`), updates visibility and selection bitflags, and recomputes the scene's lowest solid elevation (`solid_min_z_mm`) via Arvo's `O(1)` affine bounding-box formula (`row_world_bounds`) without re-tessellating a single surface.

Sub-object inspection and direct cage modeling run through `SelectionState` and `ControlNet`: pressing `F10` (`SelectionMode::Controls`) extracts world-space control vertices and cage edges across curves, tensor-product NURBS surfaces, meshes, polylines, and BReps, while `move_control_point` inverts the entity's world `Xform` to apply world-space drags back to local control vertices. Arbitrary sectioning stores `"Clipping Plane"` `laika_rs::Plane` entities directly inside `Session` and packs up to `6` world half-space equations (`n · p + d >= 0`) into `DisplaySettings`. Finally, `Document`'s `undo_stack` (`Vec<UndoEntry>`) captures binary `Session::pb_dumps()` payloads alongside document tables in a bounded `64`-entry history with atomic rollback (`run_atomic`) whenever a mutating operation fails partway through.

## Prerequisites and owned files

Requires [Tutorial 2](tutorial-two-geometry.md), [Tutorial 3](tutorial-three-mesh.md), and [Tutorial 5](tutorial-five-picking.md). Owns **11 files** in `crates/doc/`:

1. `crates/doc/Cargo.toml`
2. `crates/doc/src/lib.rs`
3. `crates/doc/src/layer.rs`
4. `crates/doc/src/selection.rs`
5. `crates/doc/src/display.rs`
6. `crates/doc/src/document.rs`
7. `crates/doc/src/undo.rs`
8. `crates/doc/src/sync.rs`
9. `crates/doc/src/ext.rs`
10. `crates/doc/src/bounds.rs`
11. `crates/doc/src/clip_doc.rs`

### Append-only checkpoint slice (`Stage 06`)

Append `laika-viewer-doc` to root `Cargo.toml` and append `pub use laika_viewer_doc as doc;` to `src/lib.rs` (keeping all `L0..L2` entries intact):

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

### Two-tier revisions, `split_world_xform`, and Arvo `O(1)` drag sync (`crates/doc/src/undo.rs:197:243`)

![split_world_xform 3×3 f32 + f64 decomposition and Arvo O(1) affine AABB drag sync](../screenshots/tutorials/explain-06-document.png)

```rust
--8<-- "laika_viewer/crates/doc/src/undo.rs:197:243"
```

When `transform_entities` (`bounds.rs:185:208`) moves unlocked non-clipping objects, it multiplies `delta * current` onto each entity's `Session` transform and calls `bump_instance_revision()`, incrementing `doc.revision` while leaving `doc.geom_revision` untouched. On the next frame, `refresh_packet_instances` verifies that `pkt.instances`, `pkt.world_translations_mm`, and `pkt.local_bounds` still align 1-to-1 with `self.records`, then updates every row in `O(records)` time:

- `split_world_xform(&xf)` splits the 4×4 column-major `f64` matrix into a 3×3 `f32` linear block (`InstanceRow.model`, zeroing translation slots `12..=14`) and a full-precision `[f64; 3]` translation vector (`world_translations_mm`) so camera-relative GPU rebasing preserves sub-millimetre accuracy far from the origin.
- `FLAG_SELECTED`, `FLAG_HOVERED`, and `FLAG_HIDDEN` are recomputed in place from `is_layer_visible(rec.layer)`, kernel `Geometry::is_visible`, and `rec.visible`.
- For every visible solid row, `pkt.row_world_bounds(row)` transforms the cached local AABB `([x0, y0, z0], [x1, y1, z1])` into world space in `O(1)` operations via Arvo's interval rule (`lo[k] = min(m_kx·x0, m_kx·x1) + min(m_ky·y0, m_ky·y1) + min(m_kz·z0, m_kz·z1) + t[k]`), updating `solid_min_z_mm` for the ground-shadow receiver plane without touching `pkt.vertices` or re-tessellating any `BRep`.

### `ControlNet` cage editing via inverse `world_xform` and 3-frame Gumball alignment (`crates/doc/src/selection.rs:162:279`)

![3D NURBS ControlNet cage editing via inverse world_xform and World/Object/CPlane GizmoAlign frames](../screenshots/tutorials/explain-06-control-net.png)

```rust
--8<-- "laika_viewer/crates/doc/src/selection.rs:162:279"
```

In `SelectionMode::Controls` (`F10`), `Document::control_net` transforms local control vertices by the entity's `world_xforms()` matrix (`<= 4,096` finite points) and records cage connectivity `links`—chaining sequential `ControlId::CurvePoint { curve, point }` vertices along NURBS curves and wiring 2D `(u, v)` grid neighbors (`ControlId::SurfaceUv { surface, u, v }`) across NURBS surfaces. When the user drags a control handle to a snapped world position `w_mm`, `move_control_point` refuses edits on locked layers, computes `inv = world_xform.inverse()`, maps `w_mm` back into local object space (`lp = Point(w_mm).transformed(&inv)`), and delegates to `edit_cv` (`Polyline::set_point`, `NurbsCurve::set_cv`, `NurbsSurface::set_cv`, `Line` endpoint reconstruction preserving stroke width, color, and arrowheads, or `Mesh` vertex table mutation) before swapping the updated geometry into `Session` via `session.replace(&guid, g)`.

For whole-object manipulation, `active_gizmo_with_packet` (`bounds.rs:90:147`) places the 13-handle Gumball at `custom_pivot_mm` (if set) or at the exact world AABB center of the selected rows using `pkt.row_world_bounds(row)`, and resolves its orthonormal axes according to `GizmoAlign`: global `World` `(X, Y, Z)`, `Object` (Gram–Schmidt orthonormalizing columns 0 and 1 of the primary `selected.last()` row's `InstanceRow.model`), or the active construction plane `CPlane`.

### Five-mode `ClipMode` half-spaces and bounded `64`-step transactional `undo_stack` (`crates/doc/src/clip_doc.rs:47:150`)

![5-mode ClipMode half-space normal construction and bounded 64-step undo_stack with run_atomic rollback](../screenshots/tutorials/explain-06-clip-undo.png)

```rust
--8<-- "laika_viewer/crates/doc/src/clip_doc.rs:47:150"
```

Clipping planes live inside `Session` as ordinary `laika_rs::Plane` entities named `"Clipping Plane"` (`CLIPPING_PLANE_NAME`), so they inherit viewport picking, layer lamps, Gumball transforms, and undo snapshots automatically. `clip_plane_from_mode` constructs the plane frame across all five `ClipMode` variants:

- `ClipMode::Normal` (`2` points): builds a perpendicular frame at `pts[0]` whose `+Z` axis points toward `pts[1]`.
- `ClipMode::ThreePoint` (`3` points): Gram–Schmidt orthonormalizes `a = pts[1] - o` and `b = pts[2] - o` into `ux = unit(a)`, `uz = unit(a × b)`, `uy = uz × ux`, rejecting collinear triples.
- `ClipMode::Xy`, `ClipMode::Yz`, `ClipMode::Zx` (`1` point): cyclic right-handed coordinate frames at `pts[0]`, scaling `x_axis` and `y_axis` by `half_mm.clamp(80.0, 1.0e8)` for viewport widget display.

`world_clip_equation` transforms `origin`, `x_axis`, and `y_axis` by the entity's world `Xform`, forms the cut-side cross product `cut = x × y`, negates its unit vector to obtain the kept-side inward normal `n = -unit(cut)`, and sets `d = -(n · o)` so world points satisfying `n · p + d >= 0` survive fragment clipping. `sync_clipping_planes` collects up to `MAX_CLIP_PLANES` (`6`) visible `"Clipping Plane"` entities on visible layers into `DisplaySettings.clip_planes`.

To make every multi-step edit atomic, `Document::run_atomic` (`ext.rs:9:22`) clones `redo_stack`, pushes a pre-command `UndoEntry` (`Session::pb_dumps()` + `records` + `layers` + `active_layer` + `gizmo` + ID counters, capped at `MAX_UNDO_STEPS = 64`), and runs the mutating closure:

```rust
--8<-- "laika_viewer/crates/doc/src/ext.rs:9:22"
```

If the closure returns `Err`, `run_atomic` calls `self.undo()` to restore the exact pre-command `Session` and reinstates `saved_redo`—guaranteeing that rejected commands leave zero partial mutations in `Document` and never erase the user's redo branch.

### Color precedence and back-to-front translucency in `build_scene_packet` (`crates/doc/src/sync.rs:18:199`)

```rust
--8<-- "laika_viewer/crates/doc/src/sync.rs:18:199"
```

When `geom_revision` advances, `build_scene_packet` tessellates each entity once in local space and encodes `InstanceRow` shading attributes according to a four-tier color hierarchy: per-entity `rec.face_color` (`FLAG_FACE_OVERRIDE` in `tint_rgba`) overrides inherited `Session` `TreeNode` or ancestor group colors (`FLAG_NODE_COLOR`), which in turn override `Layer.color`, falling back to `theme.surface_clay`. Per-object `rec.edge_color` sets `FLAG_EDGE_OVERRIDE` in `reserved[1..4]`, `PointCloud` entities set `FLAG_POINT_CLOUD` with `point_size_px = (pc.point_size as f32).clamp(0.25, 16.0)`, and `rec.alpha` sets `FLAG_ALPHA_OVERRIDE` in `reserved[0]`: `alpha <= 0.001` switches the instance to `FLAG_WIREFRAME_ONLY`, whereas `0.001 < alpha < 0.999` routes its triangle indices into `trans_indices` appended after `opaque_index_count` so opaque solids write depth before translucent shells blend over them.

## Build

### Step 1 · `crates/doc/Cargo.toml`

Declare the `L3` `laika-viewer-doc` manifest linking `model`, `geometry`, `mesh`, `render`, `laika_rs`, and `serde`, keeping the crate free of UI, windowing, filesystem-dialog, or command-engine dependencies.

```toml
--8<-- "laika_viewer/crates/doc/Cargo.toml"
```

### Step 2 · `crates/doc/src/lib.rs`

Expose the nine submodules (`bounds`, `clip_doc`, `display`, `document`, `ext`, `layer`, `selection`, `sync`, `undo`) and re-export the core document, layer, selection, control-cage, clipping, and snap bitmask types consumed by `io`, `engine`, and `ui-egui`.

```rust
--8<-- "laika_viewer/crates/doc/src/lib.rs"
```

### Step 3 · `crates/doc/src/layer.rs`

`Layer` models a hierarchical CAD layer row (`id`, `name`, `parent: Option<LayerId>`, independent `visible` lamp, `locked` flag, and `Rgba8` swatch). Hierarchy queries bound every traversal against malformed parent graphs: `layer_depth` caps upward hops at `32`, and `descendant_layers` runs an explicit stack pre-order walk capped at `4,096` layers. Hiding a parent layer (`parent.visible = false`) makes `is_layer_visible(child)` evaluate to `false` without mutating `child.visible`, so re-enabling the parent restores each child layer's individual lamp memory.

Three mutating hierarchy operations complete the table: `set_layer_color_and_sync` updates `layer.color` and clears `TreeNode` color overrides (`session.set_node_color(&node, None)`) across all objects on `descendant_layers(id)` so imported `.pb` solids immediately adopt the chosen layer swatch; `delete_layer_tree` refuses to delete `LayerId::DEFAULT`, removes all descendant layers and their `Session` objects, prunes deleted IDs from `SelectionState`, falls `active_layer` back to `parent` (or `DEFAULT`), and re-syncs clipping planes; and `duplicate_layer` clones the entire layer subtree (unlocking the copies and appending `" Copy"` to the root layer and entity names) while cloning each underlying `Geometry` under a fresh GUID with its world `Xform` preserved.

```rust
--8<-- "laika_viewer/crates/doc/src/layer.rs"
```

### Step 4 · `crates/doc/src/selection.rs`

`SelectionState` tracks the viewport's picking granularity (`SelectionMode::{Object, Edge, Face, Controls}`), the ordered `selected: Vec<EntityId>` vector (where `primary()` returns `selected.last().copied()` as the active Gumball pivot), `hovered`, `active_sub_id`, `sub_target: Option<SubTarget>`, and `lasso_armed`. `SelectionState::escape()` implements a three-stage CAD step-down: first disarming `lasso_armed` if active, next dropping out of `sub_target` or non-`Object` `SelectionMode` back to `SelectionMode::Object` while keeping the object selected, and finally clearing `selected` on the third press.

Below `SelectionState`, `ControlNet` and `Document::control_net` extract editable control cages (`ControlId::{Vertex, CurvePoint, SurfaceUv}`) transformed into world millimetres for points, lines, polylines, NURBS curves, tensor-product NURBS surfaces (connecting both row and column isoparametric neighbors in `links`), meshes, BRep vertices, and mesh-backed `Element`s. `Document::move_control_point` and `edit_cv` invert the object's world `Xform` to update individual local control points in place and bump `revision` + `geom_revision`.

```rust
--8<-- "laika_viewer/crates/doc/src/selection.rs"
```

### Step 5 · `crates/doc/src/display.rs`

`DisplaySettings` stores all viewport presentation flags persisted inside `.laika` archives, alongside the six `SNAP_*` `OSnap` bitmasks (`SNAP_END`, `SNAP_MID`, `SNAP_CENTER`, `SNAP_VERTEX`, `SNAP_NEAR`, `SNAP_PERP`, `SNAP_ALL = 0x3F`) and `GizmoSettings` (`GizmoAlign` plus optional `custom_pivot_mm`). `DisplaySettings::default()` opens in flat unlit `DisplayStyle::ShadedEdges` (`lighting: false`, `outlines: false`, `shadows: false`, `show_edges: true`, `edl_strength: 0.25`, `layers_panel: false`) so authored layer and tree-node colors render at unshifted chromaticity on every face orientation while `uses_post_pass()` remains `false` until `Arctic`, `shadows`, or `outlines` is enabled. `to_render_options` merges up to `MAX_CLIP_PLANES` (`6`) active `clip_planes` with any horizontal `section_plane` into the `RenderOptions` struct consumed by `laika-viewer-render`.

```rust
--8<-- "laika_viewer/crates/doc/src/display.rs"
```

### Step 6 · `crates/doc/src/document.rs`

`Document` owns the authoritative `laika_rs::Session`, `records: Vec<EntityRecord>`, `layers: Vec<Layer>`, `active_layer`, `selection`, `camera`, `cplane`, `snap`, `gizmo`, `display`, `theme`, the two revision counters (`revision` and `geom_revision`), monotonic `next_entity` / `next_layer` allocators, and the private `undo_stack` / `redo_stack` vectors. Typed insertion methods (`add_point`, `add_line`, `add_polyline`, `add_nurbs_curve`, `add_nurbs_surface`, `add_mesh`, `add_brep`, `add_element`, `add_point_cloud`, `add_plane`) assign the object's kernel name, validate non-empty topology via `reg_opt`, allocate an `EntityRecord` on `active_layer`, trigger `sync_clipping_planes()` whenever a `"Clipping Plane"` `Plane` is added, and bump both revisions. `delete_entities` skips locked entities and objects on locked ancestor layers, removes unlocked targets from both `records` and `session`, prunes `selection.selected`, and resynchronizes clipping planes if any `"Clipping Plane"` was removed.

```rust
--8<-- "laika_viewer/crates/doc/src/document.rs"
```

### Step 7 · `crates/doc/src/undo.rs`

`undo.rs` implements three core `Document` workflows:

1. **Bounded `64`-step `undo_stack`:** `snapshot_for_undo` captures `Session::pb_dumps()` together with `records`, `layers`, `active_layer`, `gizmo`, `next_entity`, and `next_layer` into an `UndoEntry`, evicting the oldest entry once `undo_stack.len() >= MAX_UNDO_STEPS` (`64`) and clearing `redo_stack`. `undo` and `redo` swap the current state onto the opposite stack before calling `restore_entry` (which decodes `Session::pb_loads`, prunes stale `EntityId`s from `selection.selected`, re-syncs clipping planes, and bumps revisions), whereas `cancel_last_undo` pops and restores the last `UndoEntry` without touching `redo_stack`.
2. **Hierarchical `load_session` indexing:** When opening a `.pb`, `.json`, or YAML scene `Session`, `load_session` iterates `session.order()`, walks each object's `TreeNode` ancestors from the root's child downward (`ancestors.iter().rev().skip(1)`), extracts human-readable group names and `[0, 1]` sRGB `TreeNode` colors, and materializes nested `Layer` subtrees keyed by slash-delimited paths (reusing existing `(name, parent)` layers across reloads so user visibility toggles survive). Each object's initial `rec.visible` inherits `geo.is_visible()` so hidden Boolean cutters stay hidden.
3. **Fast `refresh_packet_instances`:** Updates per-instance transforms, visibility/selection flags, and Arvo `O(1)` `solid_min_z_mm` bounds in `O(records)` when only `revision` has changed.

```rust
--8<-- "laika_viewer/crates/doc/src/undo.rs"
```

### Step 8 · `crates/doc/src/sync.rs`

`Document::build_scene_packet` converts the current `Session` and `records` into a GPU-ready `(ScenePacket, AABB, Vec<SnapCandidate>)` tuple. For each record, it splits the world `Xform`, resolves `TreeNode` / ancestor vs `Layer` colors, strips `Element.features` joint polylines when `display.element_interactions` is `false`, runs `extract_geometry`, composes `InstanceRow.flags` (`FLAG_NODE_COLOR`, `FLAG_POINT_CLOUD`, `FLAG_CLIPPING_PLANE`, `FLAG_CLOSED_SOLID`, `FLAG_HIDDEN`, `FLAG_SELECTED`, `FLAG_HOVERED`, `FLAG_FACE_OVERRIDE`, `FLAG_EDGE_OVERRIDE`, `FLAG_ALPHA_OVERRIDE`, `FLAG_WIREFRAME_ONLY`), merges visible `local_bounds` into `scene_bounds` and `solid_min_z_mm`, collects up to `1,024` `Center` and `Endpoint` `SnapCandidate`s, offsets each object's triangle indices by `base_v = packet.vertices.len() as u32`, and appends `trans_indices` after `opaque_index_count` for back-to-front alpha compositing. Only selected `text` entities emit point `markers`, keeping 3D text anchor dots invisible when unselected.

```rust
--8<-- "laika_viewer/crates/doc/src/sync.rs"
```

### Step 9 · `crates/doc/src/ext.rs`

`ext.rs` supplies the transactional and geometry-editing primitives called by `laika-viewer-io` and `laika-viewer-engine`: `run_atomic` (rolling back `undo_stack` and restoring `saved_redo` on `Err`), `is_entity_locked`, `world_xform`, `entity_world_bounds`, `world_nurbs_curve` (promoting any `Line`, deduplicated `Polyline`, or clamped periodic `NurbsCurve` into a `[0, 1]` world-space `NurbsCurve` for surfacing and splitting commands), `replace_geometry` (swapping an unlocked entity's `Geometry` in place under the same GUID and world `Xform`), `add_geometry` (calling `refresh_guid()` on every cloned variant before insertion so copies and exploded parts never collide in `Session`), `append_session` (grafting an imported `Session` onto `layer` via `Session::graft` while indexing only newly added GUIDs), and `adopt_loaded` (adopting a loaded `.laika` `Document` while preserving the caller's undo stack).

```rust
--8<-- "laika_viewer/crates/doc/src/ext.rs"
```

### Step 10 · `crates/doc/src/bounds.rs`

`bounds.rs` implements `is_layer_visible` and `is_layer_locked` via `any_layer_ancestor` (`32`-hop cycle guard), `refresh_packet_flags` for hover/selection-only updates, `selection_or_scene_bounds` and `fast_local_bounds` (computing `Point`, `Line`, `Polyline`, and `Mesh` AABBs directly from vertex coordinates without full display extraction), `active_gizmo_with_packet` and fallback `active_gizmo` (`World`, `Object`, and `CPlane` 13-handle Gumball frames), and `transform_entities`—which left-multiplies `delta` onto each unlocked entity's local `Session` transform, calling `sync_clipping_planes()` + `bump_revision()` when a `"Clipping Plane"` moves and `bump_instance_revision()` on all other drags.

```rust
--8<-- "laika_viewer/crates/doc/src/bounds.rs"
```

### Step 11 · `crates/doc/src/clip_doc.rs`

`clip_doc.rs` implements `ClipMode` (`Normal`, `ThreePoint`, `Xy`, `Yz`, `Zx`), `clip_plane_from_mode`, `world_clip_equation` (`cut = x × y`, `n = -unit(cut)`, `d = -(n · o)`), and `Document::sync_clipping_planes`, scanning `records` in order to populate up to `6` active world-space half-space equations on `DisplaySettings`.

```rust
--8<-- "laika_viewer/crates/doc/src/clip_doc.rs"
```

## Run and observe

Lint `laika-viewer-doc`, run its unit tests and doctest, check `wasm32` compilation, and inspect the headless section-cut PNG written by `sync.rs`:

```sh
cargo clippy -p laika-viewer-doc --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-doc -- --nocapture
cargo check -p laika-viewer-doc --target wasm32-unknown-unknown
ls -lh target/tutorial-06-section.png
```

`section_plane_clips_multi_layer_brep_and_nurbs_document_to_png` builds a two-layer document (`BRep::create_block_with_hole` on `Solids` and `Primitives::wave_surface` on `Shells`), activates a horizontal cut plane `[0.0, 0.0, -1.0, 165.0]` (`Z <= 165 mm`), frames the camera to `build_scene_packet` bounds, and renders `target/tutorial-06-section.png` showing the sliced perforated plinth and capped interior cut face.

## Predict and try

Before running the two targeted tests below, predict both outcomes from the invariants in `layer.rs`, `bounds.rs`, and `ext.rs`:

1. **Non-destructive parent lamp and inherited lock:** Suppose `BeamA` sits on an unlocked `Beams` sublayer (`visible = true`) beneath `Assembly`. If you set `Assembly.visible = false`, what are `doc.layer(beams).unwrap().visible` and `doc.is_layer_visible(beams)`? And if `Assembly.locked = true`, how many entities does `doc.transform_entities(&[beam_a], &Xform::translation(100.0, 0.0, 0.0))` move, and do `(doc.revision, doc.geom_revision)` change?
2. **Atomic rollback vs redo preservation:** Suppose the user undoes one action (leaving `1` entry on `redo_stack`), and then invokes `doc.run_atomic(|_| Err(Error::invalid("bad input")))`. How many entries remain on `redo_stack` after the failed atomic command returns `Err`?

Verify with:

```sh
cargo xtest -p laika-viewer-doc -- parent_lamp_hides_descendants_without_overwriting_child_lamp_state --nocapture
cargo xtest -p laika-viewer-doc -- undo_and_redo_restore_exact_document_records_and_geometry --nocapture
```

- **Parent lamp and lock:** `doc.layer(beams).unwrap().visible` stays `true` while `doc.is_layer_visible(beams)` evaluates to `false`, so re-illuminating `Assembly` restores every child's independent lamp state. When `Assembly.locked` is `true`, `is_layer_locked(beams)` returns `true`, `transform_entities` moves `0` entities, and both `(revision, geom_revision)` remain unchanged.
- **Redo preservation on `Err`:** `snapshot_for_undo` inside `run_atomic` clears `redo_stack`, but the `Err` branch immediately runs `self.undo()` and restores `self.redo_stack = saved_redo`, leaving the `1` redo entry intact.

## Question and answer

**Why does `move_control_point` multiply the world target point `w_mm` by `world_xform.inverse()` instead of writing `w_mm` directly into `NurbsSurface::set_cv` or `Polyline::set_point`?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Trace how `build_scene_packet` and `control_net` map a local control vertex `p_local` to screen space when an entity carries a non-identity `Session` transform `M` (for instance, a roof vault translated by `(0, 0, 600)` mm and rotated `45°` around `Z`).

    **The answer:** `Session` stores every entity's geometry in local coordinates and applies `M = world_xform` at display and picking time (`p_world = M · p_local`). If `move_control_point` wrote `w_mm` directly into local CVs without multiplying by `M⁻¹`, the subsequent render pass would apply `M` a second time (`M · w_mm`), causing the dragged control vertex to jump away from the cursor by the object's translation, rotation, and scale. Computing `lp = M⁻¹ · w_mm` ensures `M · lp = w_mm` to floating-point precision.

## Validation

`laika-viewer-doc` compiles warning-free on both native `x86_64` and `wasm32-unknown-unknown`, passes its layer-inheritance, empty-batch bounds, lossless protobuf undo/redo, and headless GPU section-cut tests, and enforces strict `L3` dependency isolation (zero `egui`, `winit`, `io`, or `engine` imports). Control-point editing in `edit_cv` intentionally scopes direct CV mutation to `Point`, `Line`, `Polyline`, single-curve `NurbsCurve`, single-patch `NurbsSurface`, and `Mesh` vertices; analytical `BRep` solids expose vertex cages for inspection and snapping in `control_net`, while topological solid edits go through kernel commands in [Tutorial 8](tutorial-eight-commands.md).

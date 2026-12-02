# Tutorial 6 · CAD Document, Control Cages, Clipping Planes, and Lossless Undo

## Goal

Build `laika-viewer-doc` (`L3`) to pair `laika_rs::Session` geometry with `EntityRecord` tables, hierarchical `Layer` lamps and locks, `ControlNet` cage editing, five-mode `ClipMode` half-spaces, a 64-step `undo_stack`, and two-tier `ScenePacket` synchronization.

![Horizontal Z = 595 mm section plane slicing the multi-layer showcase pavilion and tinting interior cut faces](../screenshots/tutorials/t06.png)

## How it works

`Document` owns the pure-CPU CAD state above `laika_rs::Session` with zero windowing or UI dependencies:

- `document.rs` registers every `Session` object under a 1-based `EntityId` in `records` alongside `layers`, `selection`, `camera`, `cplane`, `snap`, `gizmo`, `display`, `theme`, `revision`, and `geom_revision`.
- `layer.rs` manages nested `Layer` trees (`32`-hop parent guard, `4,096`-layer walk) where hiding an ancestor masks descendants without overwriting child `visible` flags.
- `selection.rs` tracks `SelectionMode::{Object, Edge, Face, Controls}`, extracts world-space `ControlNet` cages (`≤ 4,096` vertices), and inverts `world_xforms` in `move_control_point` to edit local CVs.
- `display.rs` stores `DisplaySettings`, `SNAP_*` `OSnap` bitmasks (`SNAP_ALL = 0x3F`), and `GizmoSettings`, defaulting to flat unlit `DisplayStyle::ShadedEdges`.
- `undo.rs` maintains a `64`-entry `undo_stack` of `Session::pb_dumps()` snapshots, maps `TreeNode` groups into layers in `load_session`, and updates transforms in `O(records)` via `refresh_packet_instances`.
- `sync.rs` tessellates local geometry in `build_scene_packet`, resolves four-tier face colors, collects `≤ 1,024` `SnapCandidate`s, and appends translucent triangles after `opaque_index_count`.
- `ext.rs` provides `run_atomic` rollback, lock checks, `world_nurbs_curve` promotion, GUID-refreshed `add_geometry`, and `Session::graft` imports in `append_session`.
- `bounds.rs` computes fast local AABBs, resolves `World`/`Object`/`CPlane` Gumball frames in `active_gizmo_with_packet`, and updates drags in `transform_entities` via `bump_instance_revision`.
- `clip_doc.rs` builds named `"Clipping Plane"` `laika_rs::Plane` entities across five `ClipMode` variants and syncs up to `6` world half-spaces (`n · p + d ≥ 0`) into `DisplaySettings`.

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

### Two-tier revisions, `split_world_xform`, and Arvo `O(1)` drag sync (`crates/doc/src/undo.rs:197:243`)

![split_world_xform 3×3 f32 + f64 decomposition and Arvo O(1) affine AABB drag sync](../screenshots/tutorials/explain-06-document.png)

```rust
--8<-- "laika_viewer/crates/doc/src/undo.rs:197:243"
```

- `transform_entities` (`bounds.rs:185:208`) left-multiplies `delta` onto unlocked non-clipping transforms and calls `bump_instance_revision()`, advancing `revision` while leaving `geom_revision` unchanged.
- `split_world_xform(&xf)` splits each 4×4 column-major `f64` matrix into a 3×3 `f32` linear block (`InstanceRow.model`, zeroing slots `12..=14`) and an `[f64; 3]` translation (`world_translations_mm`) for camera-relative GPU rebasing.
- `pkt.row_world_bounds(row)` transforms cached `local_bounds` (`[x0, y0, z0]`, `[x1, y1, z1]`) in `O(1)` via Arvo's interval sum `lo[k] = min(m_kx·x0, m_kx·x1) + min(m_ky·y0, m_ky·y1) + min(m_kz·z0, m_kz·z1) + t[k]`, updating `solid_min_z_mm` without re-tessellating any `BRep` or `NurbsSurface`.

### `ControlNet` cage editing and 3-frame Gumball alignment (`crates/doc/src/selection.rs:162:279`)

![3D NURBS ControlNet cage editing via inverse world_xform and World/Object/CPlane GizmoAlign frames](../screenshots/tutorials/explain-06-control-net.png)

```rust
--8<-- "laika_viewer/crates/doc/src/selection.rs:162:279"
```

`Document::control_net` transforms local control vertices by `world_xforms()` (`≤ 4,096` finite points) and records cage `links` along `ControlId::CurvePoint` chains and 2D `(u, v)` `ControlId::SurfaceUv` grids. `move_control_point` rejects locked layers, maps world target `w_mm` into local space via `lp = Point::new(w_mm[0], w_mm[1], w_mm[2]).transformed(&inv)`, mutates the local vertex in `edit_cv`, and replaces the object via `session.replace(&guid, g)`. For whole-object drags, `active_gizmo_with_packet` (`bounds.rs:90:147`) places the 13-handle Gumball at `custom_pivot_mm` or the selected world AABB center and aligns its axes to `World`, Gram–Schmidt orthonormalized `Object` columns of `selected.last()`, or `CPlane`.

### Five-mode `ClipMode` half-spaces and `run_atomic` rollback (`crates/doc/src/clip_doc.rs:47:150`, `crates/doc/src/ext.rs:9:22`)

![5-mode ClipMode half-space normal construction and bounded 64-step undo_stack with run_atomic rollback](../screenshots/tutorials/explain-06-clip-undo.png)

```rust
--8<-- "laika_viewer/crates/doc/src/clip_doc.rs:47:150"
```

- `ClipMode::Normal` (`2` points) aligns `+Z` from `pts[0]` toward `pts[1]`; `ClipMode::ThreePoint` (`3` points) orthonormalizes `a = pts[1] - o` and `b = pts[2] - o` into `(ux, uz × ux, uz)`; `Xy`, `Yz`, and `Zx` (`1` point) build cyclic frames scaled by `half_mm.clamp(80.0, 1.0e8)`.
- `world_clip_equation` transforms `origin`, `x_axis`, and `y_axis` by `place`, negates `cut = x × y` into inward normal `n = -unit(cut)`, and sets `d = -(n · o)` so kept points satisfy `n · p + d ≥ 0`.
- `sync_clipping_planes` packs up to `MAX_CLIP_PLANES = 6` visible `"Clipping Plane"` entities on visible layers into `display.clip_planes`.

```rust
--8<-- "laika_viewer/crates/doc/src/ext.rs:9:22"
```

`run_atomic` clones `redo_stack`, pushes a pre-command `UndoEntry` (`Session::pb_dumps()` plus document tables, capped at `MAX_UNDO_STEPS = 64`), and invokes `f(self)`. On `Err`, `self.undo()` restores the pre-command `Session` and reinstates `saved_redo`.

### Color precedence and translucency ordering in `build_scene_packet` (`crates/doc/src/sync.rs:18:199`)

```rust
--8<-- "laika_viewer/crates/doc/src/sync.rs:18:199"
```

`build_scene_packet` tessellates each entity in local space and resolves a four-tier face color hierarchy: `rec.face_color` (`FLAG_FACE_OVERRIDE`) overrides `TreeNode` or ancestor group colors (`FLAG_NODE_COLOR`), which override `Layer.color`, falling back to `theme.surface_clay`. `rec.edge_color` sets `FLAG_EDGE_OVERRIDE` in `reserved[1..4]`, `PointCloud` sets `FLAG_POINT_CLOUD` with `point_size_px` clamped to `[0.25, 16.0]`, and unselected `rec.text` anchors omit point `markers`. When `rec.alpha` is set (`FLAG_ALPHA_OVERRIDE` in `reserved[0]`), `alpha ≤ 0.001` sets `FLAG_WIREFRAME_ONLY` while `0.001 < alpha < 0.999` routes triangle indices into `trans_indices` after `opaque_index_count`.

## Build

### Step 1 · `crates/doc/Cargo.toml`

Declare the `L3` `laika-viewer-doc` manifest linking `model`, `geometry`, `mesh`, `render`, `laika_rs`, and `serde` with zero UI or windowing dependencies.

```toml
--8<-- "laika_viewer/crates/doc/Cargo.toml"
```

### Step 2 · `crates/doc/src/lib.rs`

Export the nine `doc` submodules and re-export the document, layer, selection, control-cage, clipping, and snap bitmask types.

```rust
--8<-- "laika_viewer/crates/doc/src/lib.rs"
```

### Step 3 · `crates/doc/src/layer.rs`

Manage hierarchical `Layer` trees (`32`-hop ancestor cap, `4,096`-layer walk) with non-destructive parent visibility masking, color sync, subtree deletion, and duplication.

```rust
--8<-- "laika_viewer/crates/doc/src/layer.rs"
```

### Step 4 · `crates/doc/src/selection.rs`

Track multi-granularity `SelectionState`, three-stage `escape()` step-down, world-space `ControlNet` extraction, and inverse-transform local CV updates in `move_control_point`.

```rust
--8<-- "laika_viewer/crates/doc/src/selection.rs"
```

### Step 5 · `crates/doc/src/display.rs`

Store `DisplaySettings`, `SNAP_*` `OSnap` bitmasks, and `GizmoSettings`, merging up to six active clipping planes into `RenderOptions`.

```rust
--8<-- "laika_viewer/crates/doc/src/display.rs"
```

### Step 6 · `crates/doc/src/document.rs`

Define `Document` and `EntityRecord`, typed geometry insertion methods (`add_point` through `add_plane`), lock-aware `delete_entities`, and revision counter helpers.

```rust
--8<-- "laika_viewer/crates/doc/src/document.rs"
```

### Step 7 · `crates/doc/src/undo.rs`

Implement the `64`-step `Session::pb_dumps` `undo_stack`, `TreeNode`-to-`Layer` indexing in `load_session`, and `O(records)` transform updates in `refresh_packet_instances`.

```rust
--8<-- "laika_viewer/crates/doc/src/undo.rs"
```

### Step 8 · `crates/doc/src/sync.rs`

Assemble `ScenePacket`, world `AABB`, `solid_min_z_mm`, `≤ 1,024` `SnapCandidate`s, and opaque-before-translucent index buffers in `build_scene_packet`.

```rust
--8<-- "laika_viewer/crates/doc/src/sync.rs"
```

### Step 9 · `crates/doc/src/ext.rs`

Provide `run_atomic` rollback, lock and world-transform queries, `world_nurbs_curve` promotion, GUID-refreshed `add_geometry`, and `Session::graft` imports in `append_session`.

```rust
--8<-- "laika_viewer/crates/doc/src/ext.rs"
```

### Step 10 · `crates/doc/src/bounds.rs`

Compute fast local AABBs, `World`/`Object`/`CPlane` 13-handle Gumball frames in `active_gizmo_with_packet`, and delta left-multiplication in `transform_entities`.

```rust
--8<-- "laika_viewer/crates/doc/src/bounds.rs"
```

### Step 11 · `crates/doc/src/clip_doc.rs`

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

`section_plane_clips_multi_layer_brep_and_nurbs_document_to_png` builds `BRep::create_block_with_hole` on `Solids` and `Primitives::wave_surface` on `Shells`, clips at `[0.0, 0.0, -1.0, 165.0]` (`Z ≤ 165 mm`), and writes `target/tutorial-06-section.png`.

## Predict and try

Predict two outcomes from `layer.rs`, `bounds.rs`, and `ext.rs`:

1. **Parent lamp and inherited lock:** `BeamA` sits on unlocked child layer `Beams` (`visible = true`) under `Assembly`. Setting `Assembly.visible = false` yields what values for `doc.layer(beams).unwrap().visible` and `doc.is_layer_visible(beams)`, and setting `Assembly.locked = true` moves how many entities in `doc.transform_entities(&[beam_a], &Xform::translation(100.0, 0.0, 0.0))`?
2. **Rollback redo preservation:** After one `undo()` (`redo_stack.len() == 1`), how many entries remain on `redo_stack` when `doc.run_atomic(|_| Err(Error::invalid("bad input")))` returns `Err`?

```sh
cargo xtest -p laika-viewer-doc -- parent_lamp_hides_descendants_without_overwriting_child_lamp_state --nocapture
cargo xtest -p laika-viewer-doc -- undo_and_redo_restore_exact_document_records_and_geometry --nocapture
```

- `doc.layer(beams).unwrap().visible` stays `true` while `doc.is_layer_visible(beams)` returns `false`; `Assembly.locked = true` makes `transform_entities` move `0` entities without changing `(revision, geom_revision)`.
- `run_atomic` restores the pre-command `Session` via `self.undo()` and reinstates `saved_redo`, keeping `redo_stack.len() == 1`.

## Question and answer

**Why does `move_control_point` multiply `w_mm` by `world_xform.inverse()` before calling `NurbsSurface::set_cv` or `Polyline::set_point`?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Trace how `build_scene_packet` and `control_net` map a local control vertex `p_local` when an entity carries world transform `M`.

    **The answer:** `Session` stores local coordinates and applies `M = world_xform` at display and picking time (`p_world = M · p_local`). Writing `w_mm` directly into local CVs would apply `M` twice (`M · w_mm`); multiplying by `M⁻¹` (`lp = M⁻¹ · w_mm`) satisfies `M · lp = w_mm`.

## Validation

`laika-viewer-doc` compiles warning-free on `x86_64` and `wasm32-unknown-unknown`, passes layer, bounds, protobuf undo/redo, and headless section-cut tests, and imports zero UI, `io`, or `engine` crates (`L3`). Direct CV mutation in `edit_cv` covers `Point`, `Line`, `Polyline`, `NurbsCurve`, `NurbsSurface`, and `Mesh` vertices, whereas topological `BRep` edits run through [Tutorial 8](tutorial-eight-commands.md).

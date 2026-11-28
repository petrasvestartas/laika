# Tutorial 6 · Session-backed Document, Layer tree and lossless Undo ring

## Goal

Create the `L3` `laika-viewer-doc` crate (`layer`, `selection`, `display`, `document`, and `sync`) uniting `laika_rs::Session` geometry, hierarchical `Layer` visibility/locking, `SelectionState`, `DisplaySettings`, `ScenePacket` synchronization, and a bounded `64`-step lossless `UndoStack`.

![Horizontal Z = 595 mm section plane slicing the multi-layer showcase pavilion and tinting interior cut faces](../screenshots/tutorials/t06.png)

## How it works

`Document` is the single source of truth shared across the desktop window, WebAssembly canvas, CLI, and MCP server. Each added or imported `laika_rs` object (`BRep`, `NurbsSurface`, `NurbsCurve`, `Element`, `Mesh`, `PointCloud`) receives a monotonic 1-based `EntityId` paired with its `Session` GUID and `LayerId`. Before any mutating command runs, `snapshot_for_undo()` serializes `Session::pb_dumps()` plus the `records` and `layers` tables into a bounded `64`-entry ring buffer, guaranteeing that `undo()` and `redo()` restore exact rational NURBS weights, trimmed BRep topology, `ElementFeature` outlines, and `Xform` placements without drift.

![Session-backed EntityId index, 64-step protobuf undo/redo ring, and ScenePacket extraction](../screenshots/tutorials/explain-06-document.png)

## Prerequisites and owned files

Requires [Tutorial 2](tutorial-two-geometry.md), [Tutorial 3](tutorial-three-mesh.md), and [Tutorial 5](tutorial-five-picking.md). Owns **7 files** in `crates/doc/`:

1. `crates/doc/Cargo.toml`
2. `crates/doc/src/lib.rs`
3. `crates/doc/src/layer.rs`
4. `crates/doc/src/selection.rs`
5. `crates/doc/src/display.rs`
6. `crates/doc/src/document.rs`
7. `crates/doc/src/sync.rs`

### Compilable checkpoint slice (`Stage 06`)

Add `laika-viewer-doc` to root `Cargo.toml` and re-export `doc` in `src/lib.rs`:

```toml
# In root Cargo.toml:
# 1) Append "crates/doc" to [workspace].members
# 2) Append to [workspace.dependencies]:
laika-viewer-doc = { path = "crates/doc" }

# 3) In [dependencies], laika-viewer-doc transitively pulls L0..L1:
laika-viewer-doc.workspace = true
```

```rust
// Root src/lib.rs at Stage 06:
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
pub use laika_viewer_doc as doc;
```

## Core code walkthrough

### Bounded 64-step protobuf `UndoStack` (`crates/doc/src/document.rs:88:148`)

```rust
--8<-- "laika_viewer/crates/doc/src/document.rs:88:148"
```

`snapshot_for_undo` caps `undo_stack` at `MAX_UNDO_STEPS = 64` (`AGENTS.md` bounded-memory rule) and clears `redo_stack` on new edits; `restore_entry` decodes `Session::pb_loads`, prunes any `SelectionState` IDs that no longer exist in the restored snapshot, and bumps `self.revision` so `SceneGpu` re-uploads automatically on the next frame.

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
- **Key invariant:** Separating `document` (state & undo mutations) from `sync` (`ScenePacket` & `AABB` assembly) keeps both modules concise and independent.
- **Watch out for:** Re-export `SelectionMode` so `L5` engine commands and `L6` UI toolbars share the exact same `Object | Edge | Face` enum.

```rust
--8<-- "laika_viewer/crates/doc/src/lib.rs"
```

### Step 3 · `crates/doc/src/layer.rs`

- **What you're building:** Serializable CAD `Layer` record (`id`, `name`, optional `parent`, `visible`, `locked`, and `Rgba8` colour).
- **Key invariant:** `Layer::default_root(&theme)` seeds `LayerId::DEFAULT` (`0`) using `theme.surface_clay` so newly added solids inherit a warm architectural clay tint out of the box.
- **Watch out for:** Optional `parent: Option<LayerId>` enables nested layer trees while keeping storage flat inside `Vec<Layer>`.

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

- **What you're building:** `DisplaySettings` (`DisplayStyle`, `show_grid`, `opacity`, and optional world `section_plane: Option<[f64; 4]>`).
- **Key invariant:** `section_plane = Some([nx, ny, nz, d_mm])` keeps the half-space `nx*x + ny*y + nz*z + d_mm >= 0` in world millimetres (`[0, 0, -1, 595]` keeps `z <= 595 mm`).
- **Watch out for:** Default `opacity` to `1.0` and `style` to `DisplayStyle::ShadedEdges`.

```rust
--8<-- "laika_viewer/crates/doc/src/display.rs"
```

### Step 6 · `crates/doc/src/document.rs`

- **What you're building:** Authoritative `Document` struct with `add_brep`, `add_nurbs_surface`, `add_nurbs_curve`, `add_element`, `transform_entities`, `delete_entities`, layer-hierarchy queries, and `64`-step protobuf `undo`/`redo`.
- **Key invariant:** `transform_entities` pre-multiplies `delta * &current` so world-space Gumball translations and pivot-conjugated rotations move already-transformed objects along true world/CPlane axes.
- **Watch out for:** Both `is_layer_visible` and `is_layer_locked` cap parent traversal at `depth < 32` so cyclic `.laika` layer graphs can never loop infinitely.

```rust
--8<-- "laika_viewer/crates/doc/src/document.rs"
```

### Step 7 · `crates/doc/src/sync.rs`

- **What you're building:** `Document::build_scene_packet` and `selection_or_scene_bounds` plus a headless multi-layer section-plane snapshot test (`target/tutorial-06-section.png`).
- **Key invariant:** Hidden layers set `FLAG_HIDDEN` on `InstanceRow.flags` and skip `scene_bounds` / `OSnap` aggregation so `view.fit` frames only visible geometry.
- **Watch out for:** Offset each object's `batch.indices` by `base_v = packet.vertices.len() as u32` when merging multiple `laika_rs` objects into one `ScenePacket`!

```rust
--8<-- "laika_viewer/crates/doc/src/sync.rs"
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

Because `is_layer_locked` walks up `layer.parent` (`depth < 32`), locking a parent layer locks every child layer beneath it—`transform_entities` returns `0` moved objects and leaves `doc.revision` untouched. Try setting `doc.display.section_plane = Some([1.0, 0.0, 0.0, 0.0])` (vertical `X >= 0` cut!) in `sync.rs` and re-running `cargo xtest -p laika-viewer-doc` to see a vertical architectural cross-section in `target/tutorial-06-section.png`!

## Question and answer

**Why does `is_layer_visible` cap parent traversal at `depth < 32` instead of looping `while let Some(parent) = layer.parent` unconditionally?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Consider loading a hand-edited or corrupted `.laika` JSON file where `LayerId(1)` sets `parent: Some(LayerId(2))` and `LayerId(2)` sets `parent: Some(LayerId(1))`.

    **The answer:** `AGENTS.md` requires treating every file and parameter input as hostile and capping every loop count. Bounding hierarchy traversal at `32` levels guarantees `is_layer_visible` and `is_layer_locked` always terminate in nanoseconds even on cyclic parent pointers.

## Validation

Verified via `cargo clippy -p laika-viewer-doc -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-doc` (`2/2` passed + `target/tutorial-06-section.png` verified), `cargo check -p laika-viewer-doc --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 06`).

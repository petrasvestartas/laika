# Tutorial 6 · Session-backed Document, Layer tree and lossless Undo ring

## Goal

Create the `L3` `laika-viewer-doc` crate (`layer`, `selection`, `display`, and `document`) uniting `laika_rs::Session` geometry, hierarchical `Layer` visibility/locking, `SelectionState`, `DisplaySettings`, and a bounded `64`-step lossless `UndoStack`.

![Horizontal Z = 560 mm section plane slicing the showcase pavilion and tinting interior cut faces](../screenshots/tutorials/t06.png)

## How it works

`Document` is the single source of truth shared across the desktop window, WebAssembly canvas, CLI, and MCP server. Each added or imported `laika_rs` object receives a monotonic 1-based `EntityId` paired with its `Session` GUID and `LayerId`. Before any mutating command runs, `snapshot_for_undo()` serializes `Session::pb_dumps()` plus the `records` and `layers` tables into a bounded `64`-entry ring buffer, guaranteeing that `undo()` and `redo()` restore exact NURBS weights, BRep topology, `ElementFeature` outlines, and `Xform` placements without drift.

![Session-backed EntityId index, 64-step protobuf undo/redo ring, and ScenePacket extraction](../screenshots/tutorials/explain-06-document.png)

## Prerequisites and owned files

Requires [Tutorial 2](tutorial-two-geometry.md), [Tutorial 3](tutorial-three-mesh.md), and [Tutorial 5](tutorial-five-picking.md). Owns **6 files** in `crates/doc/`:

1. `crates/doc/Cargo.toml`
2. `crates/doc/src/lib.rs`
3. `crates/doc/src/layer.rs`
4. `crates/doc/src/selection.rs`
5. `crates/doc/src/display.rs`
6. `crates/doc/src/document.rs`

### Compilable checkpoint slice (`Stage 06`)

Append `"crates/doc"` to `[workspace].members` in `Cargo.toml` and `pub use laika_viewer_doc as doc;` to `src/lib.rs`.

## Core code walkthrough

### Bounded 64-step protobuf `UndoStack` (`crates/doc/src/document.rs:93:153`)

```rust
--8<-- "laika_viewer/crates/doc/src/document.rs:93:153"
```

`snapshot_for_undo` caps `undo_stack` at `MAX_UNDO_STEPS = 64` (`AGENTS.md` bounded-memory rule) and clears `redo_stack` on new edits; `restore_entry` decodes `Session::pb_loads`, prunes any `SelectionState` IDs that no longer exist in the restored snapshot, and bumps `self.revision` so `SceneGpu` re-uploads automatically on the next frame.

## Build

### Step 1 · `crates/doc/Cargo.toml` and `src/lib.rs`

Create `crates/doc/Cargo.toml` and `crates/doc/src/lib.rs` (zero `egui`/`winit` dependencies):

```toml
--8<-- "laika_viewer/crates/doc/Cargo.toml"
```

```rust
--8<-- "laika_viewer/crates/doc/src/lib.rs"
```

### Step 2 · `crates/doc/src/layer.rs`, `selection.rs`, and `display.rs`

Type the three compact value modules (`Layer`, `SelectionState`, and `DisplaySettings`):

```rust
--8<-- "laika_viewer/crates/doc/src/layer.rs"
```

```rust
--8<-- "laika_viewer/crates/doc/src/selection.rs"
```

```rust
--8<-- "laika_viewer/crates/doc/src/display.rs"
```

### Step 3 · `crates/doc/src/document.rs`

Type `crates/doc/src/document.rs` implementing object registration, locked-layer guards, `transform_entities`, `delete_entities`, `undo`/`redo`, and `build_scene_packet`.

```rust
--8<-- "laika_viewer/crates/doc/src/document.rs"
```

## Run and observe

Compile and run the `laika-viewer-doc` unit tests:

```sh
cargo clippy -p laika-viewer-doc --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-doc
cargo check -p laika-viewer-doc --target wasm32-unknown-unknown
```

`undo_and_redo_restore_exact_document_records_and_geometry` verifies round-trip creation, undo deletion, and redo restoration of `EntityId(1)`.

## Predict and try

Predict what `doc.transform_entities(&[id], &Xform::translation(100.0, 0.0, 0.0))` returns when `id` belongs to a `Layer` with `locked = true`. Because `is_layer_locked` walks up the `parent` chain (capped at `32` hops to prevent cycle hangs) and skips locked layers, `transform_entities` returns `0` moved objects and leaves `doc.revision` unchanged.

## Question and answer

**Why does `is_layer_visible` cap parent traversal at `depth < 32` instead of looping `while let Some(parent) = layer.parent` unconditionally?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Consider loading a hand-edited or corrupted `.laika` JSON file where `LayerId(1)` sets `parent: Some(LayerId(2))` and `LayerId(2)` sets `parent: Some(LayerId(1))`.

    **The answer:** `AGENTS.md` requires treating every file and parameter input as hostile and capping every loop count. Bounding hierarchy traversal at `32` levels guarantees `is_layer_visible` and `is_layer_locked` always terminate in nanoseconds even on cyclic parent pointers.

## Validation

Verified via `cargo clippy -p laika-viewer-doc -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-doc` (`1/1` passed), `cargo check -p laika-viewer-doc --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 06`).

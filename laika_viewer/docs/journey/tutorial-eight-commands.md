# Tutorial 8 · Dotted lowercase engine commands and Session Viewer / Rhino3D grammar

## Goal

Create the `L5` `laika-viewer-engine` crate registering **`84` dotted lowercase `<area>.<thing>` commands** with full multi-word Session Viewer & Rhino3D command-vocabulary parity (`Nurbs Surface Loft`, `Orient 3 Points`, `Select By Name`, `Length BoundingBox`, `Quad Sphere`, `Project To Plane`, `arctic`, `bbox`, `Copy 200 0 0`, `Trim 0.2 0.8`, ...), backed strictly by the `laika_rs` `BRep`, rational `NURBS`, `Mesh`, `Element`, and `split` kernels.

![Parametric CAD catalog row — BRep box, perforated block-with-hole, selected cylinder with Gumball, revolved NURBS vessel, BRep torus, and rational NURBS arch](../screenshots/tutorials/t08.png)

## How it works

Following `AGENTS.md`, every user-visible action is a deterministic `CommandSpec` in `COMMANDS`:

- **Analytical BRep, Platonic & Welded Solids (`commands_solids.rs`, `commands_solids_ext.rs`):** `solid.{box,block_with_hole,cylinder,sphere,cone,torus,cut_plane,pyramid,tetrahedron,octahedron,dodecahedron,icosahedron,quad_sphere,capsule}`.
- **Rational NURBS Curves, Surfacing & Annotations (`commands_nurbs.rs`, `commands_curves_ext.rs`, `surfacing_ext.rs`, `commands_surfaces_ext.rs`):** `curve.{point,line,arrow,arc,polyline,nurbs,close,circle,ellipse,parabola}`, `edit.arrowhead`, and `surface.{extrude,wave,revolve,loft,sweep1,sweep2,network,four_points}`.
- **Timber Elements, Topology, Transforms & Relational Graph (`commands_scene.rs`, `commands_edit.rs`, `commands_edit_ext.rs`, `commands_explode_ext.rs`, `commands_split_ext.rs`, `commands_project_ext.rs`):** `element.{box,attributes,interactions}`, `transform.{move,copy,rotate,scale,orient3,delete}`, `edit.{explode,trim,extend,split,project}`, `group.add`, `graph.add_edge`, and `doc.{demo_scene,undo,redo,clear}`.
- **Selection Filters, Locking, OSnap, Views & Exact Quadrature (`commands_view.rs`, `commands_measure_ext.rs`, `commands_query_ext.rs`):** `select.{all,by_id,by_name,small,lock,unlock,clear,mode,hide,show}`, `snap.{mode,grid}`, `view.{fit,standard,projection,display_mode,arctic,shadows,outline,opacity,grid,section_plane,cplane}`, and `measure.{distance,length,area,volume,bounding_box,length_bbox}`.

Programmatic calls never open modal dialogs, `run_by_id` wraps every mutating command in `Document::run_atomic` so failed commands never pollute `undo_stack`, and `aliases::resolve_command_head` + `run_command_line` accept JSON payloads, dotted IDs, and case-insensitive multi-word Session Viewer phrases.

![Self-describing command registry, CAD shorthand + JSON parser, and BRep/NURBS/measurement verbs](../screenshots/tutorials/explain-08-commands.png)

## Prerequisites and owned files

Requires [Tutorial 6](tutorial-six-document.md) and [Tutorial 7](tutorial-seven-formats.md). Owns **23 files** in `crates/engine/` (every file `<= 280` lines):

1. `crates/engine/Cargo.toml`
2. `crates/engine/src/lib.rs`
3. `crates/engine/src/spec.rs`
4. `crates/engine/src/commands_solids.rs`
5. `crates/engine/src/commands_solids_ext.rs`
6. `crates/engine/src/commands_nurbs.rs`
7. `crates/engine/src/commands_curves_ext.rs`
8. `crates/engine/src/surfacing_ext.rs`
9. `crates/engine/src/commands_surfaces_ext.rs`
10. `crates/engine/src/commands_scene.rs`
11. `crates/engine/src/commands_edit.rs`
12. `crates/engine/src/commands_edit_ext.rs`
13. `crates/engine/src/commands_explode_ext.rs`
14. `crates/engine/src/commands_split_ext.rs`
15. `crates/engine/src/commands_project_ext.rs`
16. `crates/engine/src/commands_view.rs`
17. `crates/engine/src/commands_measure_ext.rs`
18. `crates/engine/src/commands_query_ext.rs`
19. `crates/engine/src/aliases.rs`
20. `crates/engine/src/registry.rs`
21. `crates/engine/src/parse.rs`
22. `crates/engine/src/tests_modeling.rs`
23. `crates/engine/src/tests_edit_query.rs`

### Append-only checkpoint slice (`Stage 08`)

Append `laika-viewer-engine` to root `Cargo.toml` and append `pub use laika_viewer_engine as engine;` to `src/lib.rs`:

```toml
# Append to [workspace].members in Cargo.toml:
    "crates/engine",

# Append to [workspace.dependencies]:
laika-viewer-engine = { path = "crates/engine" }

# Append to [dependencies]:
laika-viewer-engine.workspace = true
```

```rust
// Append to src/lib.rs:
pub use laika_viewer_engine as engine;
```

## Core code walkthrough

### Multi-word Session Viewer grammar, JSON, and `CPlane`-aware parser (`crates/engine/src/parse.rs:15:125`)

```rust
--8<-- "laika_viewer/crates/engine/src/parse.rs:15:125"
```

`resolve_command_head` matches the longest compact phrase in `PHRASE_ALIASES` before falling back to dotted `<area>.<thing>` IDs; `run_command_line` then handles JSON payloads, `rest` text tails (`Select By Name`), 3-scalar offsets (`Copy 200 0 0`), and `CPlane`-resolved coordinates.

### Analytical `BRep::cut_by_plane` half-space trim (`crates/engine/src/commands_solids.rs:162:199`)

```rust
--8<-- "laika_viewer/crates/engine/src/commands_solids.rs:162:199"
```

`cmd_solid_cut_plane` bakes the selected solid's world `Xform` into a cloned `BRep` and slices it with `Plane::from_point_normal(origin, unit_normal, Some(true))`.

## Build

### Step 1 · `crates/engine/Cargo.toml`

- **What you're building:** `L5` engine manifest linking `model`, `geometry`, `render`, `doc`, `laika_rs`, `serde`, and `serde_json`.
- **Key invariant:** Zero dependencies on `egui`, `eframe`, `winit`, `rfd`, or `laika-viewer-mcp`.

```toml
--8<-- "laika_viewer/crates/engine/Cargo.toml"
```

### Step 2 · `crates/engine/src/lib.rs`

- **What you're building:** Crate exports for `COMMANDS`, `CommandSpec`, `ParamSpec`, `CommandOutput`, `find_command`, `matching_commands`, `run_by_id`, and `run_command_line`.
- **Key invariant:** Every submodule stays focused and `<= 280` lines.

```rust
--8<-- "laika_viewer/crates/engine/src/lib.rs"
```

### Step 3 · `crates/engine/src/spec.rs`

- **What you're building:** `ParamSpec` (`req`, `opt`), `CommandOutput`, and `CommandSpec` (`new`, `json_schema`).

```rust
--8<-- "laika_viewer/crates/engine/src/spec.rs"
```

### Step 4 · `crates/engine/src/commands_solids.rs`

- **What you're building:** Core analytical `BRep` solids (`solid.{box,block_with_hole,cylinder,sphere,cone,torus,cut_plane}`) and bounded millimetre validators.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_solids.rs"
```

### Step 5 · `crates/engine/src/commands_solids_ext.rs`

- **What you're building:** `solid.{pyramid,tetrahedron,octahedron,dodecahedron,icosahedron,quad_sphere,capsule}` using non-singular `BRep::from_polylines` planar faces and vertex-welded `Primitives::quad_sphere` / `capsule_mesh`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_solids_ext.rs"
```

### Step 6 · `crates/engine/src/commands_nurbs.rs`

- **What you're building:** `curve.{point,line,arc,polyline,circle}` and `surface.{extrude,wave,revolve}`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_nurbs.rs"
```

### Step 7 · `crates/engine/src/commands_curves_ext.rs`

- **What you're building:** `curve.{nurbs,close,ellipse,parabola,arrow}` and `edit.arrowhead`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_curves_ext.rs"
```

### Step 8 · `crates/engine/src/surfacing_ext.rs`

- **What you're building:** Pure `laika_rs` section alignment, `align_and_loft`, frame-preserving `sweep1`, rail-oriented `sweep2`, and Coons/bipartite `network_surface`.

```rust
--8<-- "laika_viewer/crates/engine/src/surfacing_ext.rs"
```

### Step 9 · `crates/engine/src/commands_surfaces_ext.rs`

- **What you're building:** `surface.{loft,sweep1,sweep2,network,four_points}` plus selected-profile `surface.revolve`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_surfaces_ext.rs"
```

### Step 10 · `crates/engine/src/commands_scene.rs`

- **What you're building:** `element.{box,attributes,interactions}`, `doc.demo_scene`, and `doc.{undo,redo,clear}`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_scene.rs"
```

### Step 11 · `crates/engine/src/commands_edit.rs`

- **What you're building:** `transform.{move,rotate,scale,delete}`, `select.{all,by_id,clear,mode,hide,show}`, and `layer.{create,set_visible}`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_edit.rs"
```

### Step 12 · `crates/engine/src/commands_edit_ext.rs`

- **What you're building:** `transform.{copy,orient3}` and normalized/distance curve interval edits `edit.{trim,extend}`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_edit_ext.rs"
```

### Step 13 · `crates/engine/src/commands_explode_ext.rs`

- **What you're building:** `edit.explode` decomposing polylines into lines, BReps into trimmed single-face BReps, meshes into faces, and point clouds into points.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_explode_ext.rs"
```

### Step 14 · `crates/engine/src/commands_split_ext.rs`

- **What you're building:** `edit.split` across cutter curves (`laika_rs::split`), analytical planes, and curve parameters.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_split_ext.rs"
```

### Step 15 · `crates/engine/src/commands_project_ext.rs`

- **What you're building:** `edit.project` (`XY | YZ | ZX | CPlane | 3Point`), `group.add` (`Session.tree`), and `graph.add_edge` (`Session.graph`).

```rust
--8<-- "laika_viewer/crates/engine/src/commands_project_ext.rs"
```

### Step 16 · `crates/engine/src/commands_view.rs`

- **What you're building:** `view.{fit,standard,projection,display_mode,arctic,shadows,opacity,grid,section_plane,cplane}` and SI `measure.{distance,volume,bounding_box}`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_view.rs"
```

### Step 17 · `crates/engine/src/commands_measure_ext.rs`

- **What you're building:** Exact curve `measure.length`, 8x8 Gauss-Legendre NURBS & signed-fan mesh/BRep `measure.area`, and `measure.length_bbox`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_measure_ext.rs"
```

### Step 18 · `crates/engine/src/commands_query_ext.rs`

- **What you're building:** `select.{by_name,small,lock,unlock}`, `snap.{mode,grid}`, and `view.outline`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_query_ext.rs"
```

### Step 19 · `crates/engine/src/aliases.rs`

- **What you're building:** Case-insensitive longest-compact-prefix resolver (`PHRASE_ALIASES`, `resolve_command_head`) covering all multi-word Session Viewer & Rhino3D verbs.

```rust
--8<-- "laika_viewer/crates/engine/src/aliases.rs"
```

### Step 20 · `crates/engine/src/registry.rs`

- **What you're building:** Declarative `commands_table!` static `COMMANDS` slice (`84` entries), multi-word `matching_commands`, and transactional `run_by_id`.

```rust
--8<-- "laika_viewer/crates/engine/src/registry.rs"
```

### Step 21 · `crates/engine/src/parse.rs`

- **What you're building:** `run_command_line` parser plus unit & headless PNG tests (`target/tutorial-08-commands.png`).

```rust
--8<-- "laika_viewer/crates/engine/src/parse.rs"
```

### Step 22 · `crates/engine/src/tests_modeling.rs`

- **What you're building:** Headless unit tests for all extended curve, Platonic/mesh solid, and NURBS surfacing commands plus hostile input rejection.

```rust
--8<-- "laika_viewer/crates/engine/src/tests_modeling.rs"
```

### Step 23 · `crates/engine/src/tests_edit_query.rs`

- **What you're building:** Headless unit tests for copy, 3-point orientation, explode, trim, extend, split, planar projection, groups, graph edges, exact area/length quadrature, locking, and atomic undo/redo.

```rust
--8<-- "laika_viewer/crates/engine/src/tests_edit_query.rs"
```

## Run and observe

Lint, check `wasm32`, and run the `laika-viewer-engine` tests—verifying all `84` command IDs, multi-word Session Viewer grammar, hostile input bounds, exact NURBS Gauss-Legendre area quadrature, atomic undo rollback, and `target/tutorial-08-commands.png`:

```sh
cargo clippy -p laika-viewer-engine --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-engine -- --nocapture
cargo check -p laika-viewer-engine --target wasm32-unknown-unknown
ls -lh target/tutorial-08-commands.png
```

## Predict and try

Predict the exact SI volume (`m^3`) reported by `measure.volume` after creating a `300 × 300 × 100 mm` perforated block with a `R = 50 mm` cylindrical through-hole (`Block With Hole 300 300 100 50`):

```sh
cargo xtest -p laika-viewer-engine -- shorthand_arctic_toggle_aliases --nocapture
```

- Solid outer block volume: `300 × 300 × 100 = 9,000,000 mm^3` (`0.009 m^3`).
- Subtracted cylindrical bore: `\pi × 50^2 × 100 ≈ 785,398 mm^3` (`0.000785 m^3`), leaving `~0.008215 m^3`!

## Question and answer

**Why does `AGENTS.md` forbid opening file pickers or modal dialogs inside engine commands?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Trace what happens when `laika-viewer-cli exec --cmd "solid.box 120 240 600"` or an autonomous MCP agent invokes `run_by_id` on a headless Linux CI container with no display server.

    **The answer:** Engine commands are called identically by the `egui` workbench, batch CLI scripts, headless tests, and MCP JSON-RPC clients. Keeping every engine command a pure `(Document, JSON) -> Result<CommandOutput>` transition guarantees deterministic, non-blocking execution everywhere.

## Validation

Verified via `cargo clippy -p laika-viewer-engine -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-engine` (`8/8` passed + `target/tutorial-08-commands.png` verified), `cargo check -p laika-viewer-engine --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 08`).

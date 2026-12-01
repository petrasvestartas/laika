# Tutorial 8 · Dotted lowercase engine commands and dual shorthand/JSON parser

## Goal

Create the `L5` `laika-viewer-engine` crate (`spec`, `commands_solids`, `commands_nurbs`, `commands_scene`, `commands_edit`, `commands_view`, `commands_file`, `registry`, and `parse`) registering **`50` dotted lowercase `<area>.<thing>` commands** plus Rhino3D/Session Viewer single-word command aliases (`arctic`, `shadows`, `opacity`, `bbox`, `save`, `open`, `import`, `export`, `screenshot`, `box`, ...), backed by `laika_rs` `BRep`, rational `NURBS`, and `Element` kernels.

![Parametric CAD catalog row — BRep box, perforated block-with-hole, selected cylinder with Gumball, revolved NURBS vessel, BRep torus, and rational NURBS arch](../screenshots/tutorials/t08.png)

## How it works

Following `AGENTS.md`, every user-visible action is a deterministic `CommandSpec` in `COMMANDS`:

- **Analytical BRep Solids (`commands_solids.rs`):** `solid.box`, `solid.block_with_hole` (`BRep::create_block_with_hole`), `solid.cylinder`, `solid.sphere`, `solid.cone`, `solid.torus`, and `solid.cut_plane` (`BRep::cut_by_plane`).
- **Rational NURBS Curves & Surfaces (`commands_nurbs.rs`):** `curve.{point,line,arc,polyline,circle}` and `surface.{extrude,wave,revolve}` (`Primitives::{arc, circle, create_extrusion, wave_surface, create_revolve}`).
- **Timber Elements & Document Scenes (`commands_scene.rs`):** `element.box` (timber `Element` with cross-lap `ElementFeature` pockets), `doc.demo_scene` (three-arch `Primitives::create_loft` pavilion), and `doc.{undo,redo,clear}`.
- **Transforms, Selection, Layers, Arctic Shadows & SI Mass Properties (`commands_edit.rs`, `commands_view.rs`):** `transform.{move,rotate,scale,delete}`, `select.{all,by_id,clear,mode,hide,show}`, `layer.{create,set_visible}`, `view.{fit,standard,projection,display_mode,arctic,shadows,opacity,grid,section_plane,cplane}`, and `measure.{distance,volume,bounding_box}`.

Programmatic calls never open modal dialogs, `run_by_id` automatically snapshots `UndoStack` whenever `spec.mutates_doc` is `true`, and `run_command_line` accepts JSON (`solid.box {"dx":120,"dy":240,"dz":600}`), dotted `<area>.<thing>` commands, and **Rhino3D single-word shorthand**—so typing **`arctic`** in the command line immediately toggles GTAO & ground-contact shadows ON/OFF without moving the camera or changing selection!

![Self-describing 45-command registry, CAD shorthand + JSON parser, and BRep/NURBS/measurement verbs](../screenshots/tutorials/explain-08-commands.png)

## Prerequisites and owned files

Requires [Tutorial 6](tutorial-six-document.md) and [Tutorial 7](tutorial-seven-formats.md). Owns **11 files** in `crates/engine/` (every file `<= 280` lines):

1. `crates/engine/Cargo.toml`
2. `crates/engine/src/lib.rs`
3. `crates/engine/src/spec.rs`
4. `crates/engine/src/commands_solids.rs`
5. `crates/engine/src/commands_nurbs.rs`
6. `crates/engine/src/commands_scene.rs`
7. `crates/engine/src/commands_edit.rs`
8. `crates/engine/src/commands_view.rs`
9. `crates/engine/src/commands_file.rs`
10. `crates/engine/src/registry.rs`
11. `crates/engine/src/parse.rs`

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

### Dual JSON, Rhino3D alias, and `CPlane`-aware shorthand parser (`crates/engine/src/parse.rs:12:85`)

```rust
--8<-- "laika_viewer/crates/engine/src/parse.rs:12:85"
```

When the argument tail starts with `{`, `run_command_line` parses `serde_json::Value` directly; otherwise it walks `spec.params` in order, skipping optional `vec3` origin parameters when the user supplies scalar dimensions (`solid.box 120 240 600`) and resolving coordinate tokens (`w`, `@`, polar `r<deg`) through `doc.cplane`.

### Analytical `BRep::cut_by_plane` half-space trim (`crates/engine/src/commands_solids.rs:162:199`)

```rust
--8<-- "laika_viewer/crates/engine/src/commands_solids.rs:162:199"
```

`cmd_solid_cut_plane` bakes the selected solid's world `Xform` into a cloned `BRep` and slices it with `Plane::from_point_normal(origin, unit_normal, Some(true))`—where `laika_rs::BRep::cut_by_plane` retains the half-space the plane normal points *toward* (`nz < 0` keeps the base below the cut plane).

## Build

### Step 1 · `crates/engine/Cargo.toml`

- **What you're building:** `L5` engine manifest linking `model`, `geometry`, `render`, `doc`, `laika_rs`, `serde`, and `serde_json`.
- **Key invariant:** Zero dependencies on `egui`, `eframe`, `winit`, `rfd`, or `laika-viewer-mcp`.
- **Watch out for:** Inherit `[lints] workspace = true` so every command handler validates user/agent arguments via `Result<CommandOutput>`.

```toml
--8<-- "laika_viewer/crates/engine/Cargo.toml"
```

### Step 2 · `crates/engine/src/lib.rs`

- **What you're building:** Module exports for `COMMANDS`, `CommandSpec`, `ParamSpec`, `CommandOutput`, `find_command`, `matching_commands`, `run_by_id`, and `run_command_line`.
- **Key invariant:** Splitting `commands_solids`, `commands_nurbs`, `commands_scene`, `commands_edit`, and `commands_view` keeps each command family focused and under `255` lines.
- **Watch out for:** Keep `COMMANDS` `pub static` so `ui-egui`, `cli`, and `mcp` introspect the exact same slice at zero runtime cost.

```rust
--8<-- "laika_viewer/crates/engine/src/lib.rs"
```

### Step 3 · `crates/engine/src/spec.rs`

- **What you're building:** `ParamSpec` (`req`, `opt`), `CommandOutput`, and `CommandSpec` (`new`, `json_schema`).
- **Key invariant:** `json_schema()` maps `"vec3"` to a `3`-item numeric JSON array and `"f64"`/`"u64"`/`"bool"`/`"string"` to standard JSON Schema draft types consumed directly by MCP `tools/list`.
- **Watch out for:** `const fn` constructors (`ParamSpec::req`, `CommandSpec::new`) let static tables stay compact and `100%` allocation-free.

```rust
--8<-- "laika_viewer/crates/engine/src/spec.rs"
```

### Step 4 · `crates/engine/src/commands_solids.rs`

- **What you're building:** `solid.{box,block_with_hole,cylinder,sphere,cone,torus,cut_plane}` and bounded parameter validators (`pos_f64`, `req_vec3`, `opt_vec3`).
- **Key invariant:** `cmd_solid_block_with_hole` enforces `2 * hole_radius < 0.96 * min(dx, dy)` so the cylindrical bore never breaches the outer BRep walls.
- **Watch out for:** `BRep::create_box(dx, dy, dz)` centers local `Z` on `[-dz/2, +dz/2]`; `place_origin` shifts `Z` by `+dz * 0.5` so `solid.box 0,0,0 200 200 400` rests cleanly on the `Z = 0` floor!

```rust
--8<-- "laika_viewer/crates/engine/src/commands_solids.rs"
```

### Step 5 · `crates/engine/src/commands_nurbs.rs`

- **What you're building:** `curve.{point,line,arc,polyline,circle}` and `surface.{extrude,wave,revolve}`.
- **Key invariant:** `cmd_surface_revolve` revolves a 3-point rational quadratic `Primitives::arc` `360°` (`TAU`) around `+Z` via `Primitives::create_revolve`, producing an exact smooth NURBS shell.
- **Watch out for:** Validate curve vertex counts (`2..=100_000`) and finite coordinates before constructing `Polyline` or `NurbsCurve`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_nurbs.rs"
```

### Step 6 · `crates/engine/src/commands_scene.rs`

- **What you're building:** `element.box`, `doc.demo_scene`, and `doc.{undo,redo,clear}`.
- **Key invariant:** `cmd_doc_demo_scene` lofts three vertical `YZ`-plane rational quadratic NURBS arches (`x = -500, 0, +500 mm`) via `Primitives::create_loft(&[...], 2)`, forming a self-intersection-free double-curved barrel vault above the `PrimaryBeam` timber elements.
- **Watch out for:** Orient exterior `PrimaryBeam` cross-lap notches with outward `±Y` Newell normals (`s`) so `ribbon.wgsl` culls back-facing joinery cleanly.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_scene.rs"
```

### Step 7 · `crates/engine/src/commands_edit.rs`

- **What you're building:** `transform.{move,rotate,scale,delete}`, `select.{all,by_id,clear,mode}`, and `layer.{create,set_visible}`.
- **Key invariant:** `cmd_transform_rotate` and `cmd_transform_scale` conjugate around `doc.selection_or_scene_bounds().center()` via `Gizmo::centred_about`, so objects spin and scale in place rather than flying around `(0, 0, 0)`.
- **Watch out for:** Clamp `scale` `factor` to `[1e-4, 1e4]` so `0.0` or negative factors cannot singularize `InstanceRow.model`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_edit.rs"
```

### Step 8 · `crates/engine/src/commands_view.rs`

- **What you're building:** `view.{fit,standard,projection,display_mode,section_plane,cplane}` and SI `measure.{distance,volume}`.
- **Key invariant:** `cmd_measure_volume` queries `b.volume().abs()`, `m.volume().abs()`, and `e.element_geometry_brep().volume().abs()`, converting `mm^3` to SI `m^3` through `VolumeM3::from_mm3`.
- **Watch out for:** `view.section_plane` sets `[0.0, 0.0, -1.0, z_mm]` so `-z + z_mm >= 0` keeps the lower architectural plan below `z_mm`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_view.rs"
```

### Step 9 · `crates/engine/src/commands_file.rs`

- **What you're building:** `file.{save,open,import,export_obj}` and `view.screenshot` handlers working headlessly with `path`/`content` arguments in CLI & MCP while emitting structured `ui_action` descriptors for browser file pickers and Blob downloads when invoked without `path`.
- **Key invariant:** `file.import` grafts `.pb`/`.pb.gz`/`.json`/`.obj`/`.xyz` payloads into `doc.active_layer` after a single `doc.snapshot_for_undo()` without clearing existing objects.
- **Watch out for:** Validate file existence and payload syntax before mutating `doc` so failed opens never corrupt the current scene.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_file.rs"
```

### Step 10 · `crates/engine/src/registry.rs`

- **What you're building:** Declarative `commands_table!` static `COMMANDS` slice (`50` entries), fuzzy `matching_commands` autocomplete, and `run_by_id`.
- **Key invariant:** `every_registered_command_obeys_dotted_lowercase_convention` asserts `COMMANDS.len() == 50` and validates every ID via `CommandId::parse`.
- **Watch out for:** Keep `mutates_doc: false` on pure camera/selection/measurement/save commands (`view.*`, `select.*`, `measure.*`, `file.save`, `file.export_obj`, `doc.undo`, `doc.redo`) so inspecting or saving a model never wipes the `redo_stack`!

```rust
--8<-- "laika_viewer/crates/engine/src/registry.rs"
```

### Step 11 · `crates/engine/src/parse.rs`

- **What you're building:** `run_command_line` parser plus unit & headless PNG tests (`target/tutorial-08-commands.png`).
- **Key invariant:** Optional `vec3` origin parameters are skipped automatically when a token lacks `,`, so both `solid.box 120 240 600` and `solid.box 0,0,0 120 240 600` work identically.
- **Watch out for:** Support `key=value` overrides (`view.section_plane enabled=true z_mm=580`) alongside positional shorthand.

```rust
--8<-- "laika_viewer/crates/engine/src/parse.rs"
```

## Run and observe

Lint, check `wasm32`, and run the `laika-viewer-engine` tests—which verify all `45` command IDs, `"arctic"` toggle preservation of camera & selection, SI `0.01728 m^3` box volume, `bbox`, `hide`/`show`, undo round-tripping, and render `target/tutorial-08-commands.png`:

```sh
cargo clippy -p laika-viewer-engine --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-engine -- --nocapture
cargo check -p laika-viewer-engine --target wasm32-unknown-unknown
ls -lh target/tutorial-08-commands.png
```

Open `target/tutorial-08-commands.png` to inspect the full `doc.demo_scene` pavilion alongside a foreground `BRep` column bevel-sliced via `solid.cut_plane`!

## Predict and try

Predict the exact SI volume (`m^3`) reported by `measure.volume` after creating a `300 × 300 × 100 mm` perforated block with a `R = 50 mm` cylindrical through-hole (`solid.block_with_hole 300 300 100 50`):

```sh
cargo xtest -p laika-viewer-engine -- shorthand_arctic_toggle_aliases --nocapture
```

- Solid outer block volume: `300 × 300 × 100 = 9,000,000 mm^3` (`0.009 m^3`).
- Subtracted cylindrical bore: `\pi × 50^2 × 100 ≈ 785,398 mm^3` (`0.000785 m^3`), leaving `~0.008215 m^3`! Try calling `run_command_line(&mut doc, "solid.block_with_hole 300 300 100 50")` in `parse::tests` and printing `out.data["volume_m3"]`.

## Question and answer

**Why does `AGENTS.md` forbid opening file pickers or modal dialogs inside engine commands?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Trace what happens when `laika-viewer-cli exec --cmd "solid.box 120 240 600"` or an autonomous MCP agent invokes `run_by_id` on a headless Linux CI container with no display server.

    **The answer:** Engine commands are called identically by the `egui` workbench, batch CLI scripts, headless tests, and MCP JSON-RPC clients. Keeping every engine command a pure `(Document, JSON) -> Result<CommandOutput>` transition guarantees deterministic, non-blocking execution everywhere.

## Validation

Verified via `cargo clippy -p laika-viewer-engine -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-engine` (`3/3` passed + `target/tutorial-08-commands.png` verified), `cargo check -p laika-viewer-engine --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 08`).

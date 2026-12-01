# Tutorial 8 · 114 dotted engine commands, EDL, clipping and Session aliases

## Goal

Build the `L5` `laika-viewer-engine` crate registering **`114` dotted lowercase `<area>.<thing>` commands** plus multi-word Session Viewer & Rhino3D command aliases (`EDL`, `View EDL`, `Lighting`, `Arctic`, `Layers`, `Layers On`, `Layers Off`, `Layers All`, `Nurbs Surface Loft`, `Sweep1`, `Sweep2`, `Clipping Plane`, `Orient 3 Points`, `Select Lasso`, `Text`, `View Names`, ...), backed by `laika_rs` `BRep`, rational `NURBS`, `PointCloud`, and `Element` kernels.

![Parametric CAD catalog row — BRep box, perforated block-with-hole, selected cylinder with Gumball, revolved NURBS vessel, BRep torus, and rational NURBS arch](../screenshots/tutorials/t08.png)

## How it works

Following `AGENTS.md`, every user-visible action is a deterministic `CommandSpec` in `COMMANDS`:

- **Analytical BRep Solids (`commands_solids.rs`):** `solid.box`, `solid.block_with_hole` (`BRep::create_block_with_hole`), `solid.cylinder`, `solid.sphere`, `solid.cone`, `solid.torus`, and `solid.cut_plane` (`BRep::cut_by_plane`).
- **Rational NURBS Curves & Surfaces (`commands_nurbs.rs`):** `curve.{point,line,arc,polyline,circle}` and `surface.{extrude,wave,revolve}` (`Primitives::{arc, circle, create_extrusion, wave_surface, create_revolve}`).
- **Timber Elements & Document Scenes (`commands_scene.rs`):** `element.box` (timber `Element` with cross-lap `ElementFeature` pockets), `doc.demo_scene` (three-arch `Primitives::create_loft` pavilion with nested `Solids -> Timber Beams` sublayer), and `doc.{undo,redo,clear}`.
- **Transforms, Selection, Layers, Flat/Lit/Arctic Shading, Potree EDL & SI Mass Properties (`commands_edit.rs`, `commands_layers.rs`, `commands_view.rs`, `commands_render.rs`):** `transform.{move,rotate,scale,delete}`, `select.{all,by_id,clear,mode,hide,show}`, `layer.{panel,create,create_sublayer,rename,delete,duplicate,set_visible,set_locked,set_color,set_current}`, `view.{fit,standard,projection,display_mode,lighting,edl,point_size,outline,backfaces,edges,arctic,shadows,opacity,grid,section_plane,cplane}`, and `measure.{distance,volume,bounding_box}`.

Programmatic calls never open modal dialogs, `run_by_id` automatically snapshots `UndoStack` whenever `spec.mutates_doc` is `true`, and `run_command_line` accepts JSON (`solid.box {"dx":120,"dy":240,"dz":600}`), dotted `<area>.<thing>` commands (`view.edl 0.45`, `view.lighting true`), and **Session Viewer / Rhino3D shorthand** (`EDL`, `Lighting`, `Arctic`, `Layers On`, `Layers All`, `View Isometric`).

![Self-describing command registry, CAD shorthand + JSON parser, and BRep/NURBS/measurement verbs](../screenshots/tutorials/explain-08-commands.png)

## Prerequisites and owned files

Requires [Tutorial 6](tutorial-six-document.md) and [Tutorial 7](tutorial-seven-formats.md). Owns **29 files** in `crates/engine/` (every file `<= 280` lines):

1. `crates/engine/Cargo.toml`
2. `crates/engine/src/lib.rs`
3. `crates/engine/src/spec.rs`
4. `crates/engine/src/commands_solids.rs`
5. `crates/engine/src/commands_nurbs.rs`
6. `crates/engine/src/commands_scene.rs`
7. `crates/engine/src/commands_edit.rs`
8. `crates/engine/src/commands_layers.rs`
9. `crates/engine/src/commands_view.rs`
10. `crates/engine/src/registry.rs`
11. `crates/engine/src/aliases.rs`
12. `crates/engine/src/parse.rs`
13. `crates/engine/src/commands_solids_ext.rs`
14. `crates/engine/src/commands_curves_ext.rs`
15. `crates/engine/src/surfacing_ext.rs`
16. `crates/engine/src/commands_surfaces_ext.rs`
17. `crates/engine/src/commands_edit_ext.rs`
18. `crates/engine/src/commands_explode_ext.rs`
19. `crates/engine/src/commands_split_ext.rs`
20. `crates/engine/src/commands_project_ext.rs`
21. `crates/engine/src/commands_measure_ext.rs`
22. `crates/engine/src/commands_query_ext.rs`
23. `crates/engine/src/commands_gumball.rs`
24. `crates/engine/src/commands_clip.rs`
25. `crates/engine/src/commands_render.rs`
26. `crates/engine/src/commands_file.rs`
27. `crates/engine/src/commands_text.rs`
28. `crates/engine/src/tests_modeling.rs`
29. `crates/engine/src/tests_edit_query.rs`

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

### Dual JSON, Session Viewer / Rhino3D alias, and `CPlane`-aware shorthand parser (`crates/engine/src/parse.rs:16:147`)

```rust
--8<-- "laika_viewer/crates/engine/src/parse.rs:16:147"
```

When the argument tail starts with `{`, `run_command_line` parses `serde_json::Value` directly; otherwise it resolves multi-word phrases (`Layers On`, `Layers All`, `Select All`) and single-word aliases, walks `spec.params` in order, skips optional `vec3` origin parameters when scalar dimensions are supplied (`solid.box 120 240 600`), and resolves coordinate tokens (`w`, `@`, polar `r<deg`) through `doc.cplane`.

### Analytical `BRep::cut_by_plane` half-space trim (`crates/engine/src/commands_solids.rs:162:199`)

```rust
--8<-- "laika_viewer/crates/engine/src/commands_solids.rs:162:199"
```

`cmd_solid_cut_plane` bakes the selected solid's world `Xform` into a cloned `BRep` and slices it with `Plane::from_point_normal(origin, unit_normal, Some(true))`.

### Flat-color default, optional Studio `view.lighting`, and Potree `view.edl` (`crates/engine/src/commands_render.rs:49:136`)

```rust
--8<-- "laika_viewer/crates/engine/src/commands_render.rs:49:136"
```

Because `Document::new()` opens with `lighting: false` (pure flat CAD colour) and `edl_strength: 0.25` (Session Viewer Reverse-Z Eye-Dome Lighting for `PointCloud` splats), `view.lighting` (`Lighting`) toggles directional Blinn-Phong shading on demand while `view.edl` (`EDL [0..4|on|off]`) tunes or toggles PointCloud silhouette contrast alongside `view.point_size`.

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
- **Key invariant:** Splitting `commands_solids`, `commands_nurbs`, `commands_scene`, `commands_edit`, `commands_layers`, `commands_view`, and `aliases` keeps each file focused and `<= 280` lines.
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
- **Key invariant:** `cmd_doc_demo_scene` lofts three vertical `YZ`-plane rational quadratic NURBS arches (`x = -500, 0, +500 mm`) via `Primitives::create_loft(&[...], 2)`, placing `PrimaryBeam` elements on a `Timber Beams` sublayer beneath `Solids`.
- **Watch out for:** Preserve `doc.display.layers_panel` across `doc.demo_scene` reloads so an open `Layers` panel remains open.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_scene.rs"
```

### Step 7 · `crates/engine/src/commands_edit.rs`

- **What you're building:** `transform.{move,rotate,scale,delete}` and `select.{all,by_id,clear,mode,hide,show}`.
- **Key invariant:** `cmd_transform_rotate` and `cmd_transform_scale` conjugate around `doc.selection_or_scene_bounds().center()` via `Gizmo::centred_about`.
- **Watch out for:** Clamp `scale` `factor` to `[1e-4, 1e4]` so `0.0` or negative factors cannot singularize `InstanceRow.model`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_edit.rs"
```

### Step 8 · `crates/engine/src/commands_layers.rs`

- **What you're building:** All `10` hierarchical `layer.*` commands (`layer.panel`, `layer.create`, `layer.create_sublayer`, `layer.rename`, `layer.delete`, `layer.duplicate`, `layer.set_visible`, `layer.set_locked`, `layer.set_color`, `layer.set_current`).
- **Key invariant:** `layer.set_visible` toggles only the target layer's own `visible` lamp while descendants inherit visibility dynamically via `doc.is_layer_visible`.
- **Watch out for:** `layer.set_locked` prunes newly locked objects from `doc.selection.selected` so locked geometry cannot be transformed.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_layers.rs"
```

### Step 9 · `crates/engine/src/commands_view.rs`

- **What you're building:** `view.{fit,standard,projection,display_mode,arctic,shadows,opacity,grid,section_plane,cplane}` and SI `measure.{distance,volume,bounding_box}`.
- **Key invariant:** `cmd_measure_volume` queries `b.volume().abs()`, `m.volume().abs()`, and `e.element_geometry_brep().volume().abs()`, converting `mm^3` to SI `m^3` through `VolumeM3::from_mm3`.
- **Watch out for:** `view.section_plane` sets `[0.0, 0.0, -1.0, z_mm]` so `-z + z_mm >= 0` keeps the lower architectural plan below `z_mm`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_view.rs"
```

### Step 10 · `crates/engine/src/registry.rs`

- **What you're building:** Declarative `commands_table!` static `COMMANDS` slice (`113` entries), fuzzy `matching_commands` autocomplete, and `run_by_id`.
- **Key invariant:** `every_registered_command_obeys_dotted_lowercase_convention` asserts `COMMANDS.len() == 113` and validates every ID via `CommandId::parse`.
- **Watch out for:** Keep `mutates_doc: false` on pure camera/selection/panel/measurement commands so inspecting a model never wipes the `redo_stack`!

```rust
--8<-- "laika_viewer/crates/engine/src/registry.rs"
```

### Step 11 · `crates/engine/src/aliases.rs`

- **What you're building:** Session Viewer & Rhino3D phrase (`Layers On`, `Layers Off`, `Layers All`, `Select All`, `View Isometric`) and single-word (`Arctic`, `Box`, `Fit`, `Hide`, `Show`, `Opacity`) alias tables.
- **Key invariant:** Pure static table lookups keep command resolution deterministic and zero-allocation.
- **Watch out for:** Map both `Layers` and `Layer` to `layer.panel` so typing `Layers` toggles the right-side panel immediately.

```rust
--8<-- "laika_viewer/crates/engine/src/aliases.rs"
```

### Step 12 · `crates/engine/src/parse.rs`

- **What you're building:** `run_command_line` parser handling JSON payloads, multi-word Session Viewer phrases, `Clipping Plane` / `Gumball` shorthand, `key=value` overrides, and trailing `rest` strings (`Text 0,0,500 $F_{ji} = q_{ij}\ell_{ij}$`).
- **Key invariant:** Optional `vec3` and `f64` parameters are skipped automatically when tokens do not match their kind, so both `solid.box 120 240 600` and `solid.box 0,0,0 120 240 600` work identically.

```rust
--8<-- "laika_viewer/crates/engine/src/parse.rs"
```

### Step 13 · `crates/engine/src/commands_solids_ext.rs`

- **What you're building:** `solid.{pyramid,tetrahedron,octahedron,dodecahedron,icosahedron,quad_sphere,capsule}` supporting both analytical `BRep` and welded `Mesh` output (`mesh=true|false`).
- **Key invariant:** Every Platonic and quad-sphere generator validates positive finite radii and rests cleanly on or around the requested `CPlane` origin.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_solids_ext.rs"
```

### Step 14 · `crates/engine/src/commands_curves_ext.rs`

- **What you're building:** `curve.{arrow,nurbs,close,ellipse,parabola}` and `edit.arrowhead` (`none | start | end | both`).
- **Key invariant:** `curve.nurbs` constructs clamped or periodic `NurbsCurve` splines from `>= 2` 3D control points.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_curves_ext.rs"
```

### Step 15 · `crates/engine/src/surfacing_ext.rs`

- **What you're building:** Pure surfacing kernels (`loft_curves`, `sweep1_rail`, `sweep2_rails`, `network_surface`, `four_point_surface`) wrapping `laika_rs::Primitives` and Coons/Gordon bilinear blending.
- **Key invariant:** Normalizes input curve domains to `[0, 1]` in world space before lofting or sweeping so mixed `Line`, `Polyline`, and `NurbsCurve` profiles combine seamlessly.

```rust
--8<-- "laika_viewer/crates/engine/src/surfacing_ext.rs"
```

### Step 16 · `crates/engine/src/commands_surfaces_ext.rs`

- **What you're building:** `surface.{revolve,loft,sweep1,sweep2,network,four_points}` CAD commands driving `surfacing_ext`.
- **Key invariant:** `surface.revolve` revolves either the currently selected profile curve(s) around a 2-point axis or falls back to a parametric 3-point arc when nothing is selected.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_surfaces_ext.rs"
```

### Step 17 · `crates/engine/src/commands_edit_ext.rs`

- **What you're building:** `transform.{copy,orient3}` (3-point rigid orthonormal frame alignment) and `edit.{trim,extend}` on curves and lines.
- **Key invariant:** `transform.orient3` builds source and target Gram–Schmidt frames so assembly parts snap rigidly between 3 reference landmarks without shear.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_edit_ext.rs"
```

### Step 18 · `crates/engine/src/commands_explode_ext.rs`

- **What you're building:** `edit.explode` decomposing polylines into lines, `BRep`s and `Mesh`es into individual faces, `Element`s into constituent geometry, and `PointCloud`s into points.
- **Key invariant:** Preserves world transforms and layer assignments on every exploded child entity while removing the parent atomically.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_explode_ext.rs"
```

### Step 19 · `crates/engine/src/commands_split_ext.rs`

- **What you're building:** `edit.split` splitting curves, surfaces, and `BRep` solids by cutting planes, curve intersections, or normalized parameters.
- **Key invariant:** Rejects locked entities and rolls back cleanly via `Document::run_atomic` when a cutter misses the target.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_split_ext.rs"
```

### Step 20 · `crates/engine/src/commands_project_ext.rs`

- **What you're building:** `edit.project` (`XY | YZ | ZX | CPlane | 3Point`), `group.add` (`Session.tree` hierarchy), and `graph.add_edge` (`Session.graph` topological connectivity).
- **Key invariant:** `graph.add_edge` connects two distinct unlocked entities in `Session.graph`, immediately populating the collapsible `Graph · N edges` table in the `Layers` panel!

```rust
--8<-- "laika_viewer/crates/engine/src/commands_project_ext.rs"
```

### Step 21 · `crates/engine/src/commands_measure_ext.rs`

- **What you're building:** Exact SI/mm `measure.{distance,length,area,bounding_box,length_bbox}` using `8×8` Gauss–Legendre tensor-product quadrature on `NurbsSurface` spans and signed triangle-fan integration on `Mesh`/`BRep` faces.
- **Key invariant:** Reports both CAD millimetres (`mm`, `mm^2`) and SI metres (`m`, `m^2`).

```rust
--8<-- "laika_viewer/crates/engine/src/commands_measure_ext.rs"
```

### Step 22 · `crates/engine/src/commands_query_ext.rs`

- **What you're building:** `select.{by_name,small,lock,unlock}`, `snap.mode` (`End | Mid | Center | Vertex | Near | Perp`), and `snap.grid`.
- **Key invariant:** `select.lock` removes locked objects from `SelectionState` immediately so subsequent transforms skip them.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_query_ext.rs"
```

### Step 23 · `crates/engine/src/commands_gumball.rs`

- **What you're building:** `gumball.{align,pivot,reset}` (`World | Object | CPlane` alignment and custom `[x, y, z]` mm pivot relocation) plus `Gumball` shorthand parsing.
- **Key invariant:** Persists `GizmoSettings` on `Document` so `.laika` project archives round-trip custom Gumball pivots.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_gumball.rs"
```

### Step 24 · `crates/engine/src/commands_clip.rs`

- **What you're building:** `clip.{add,flip,toggle,clear}` and `Clipping Plane [XY|YZ|ZX|Normal|3Point|Flip|On|Off|Fill]` phrase rewriting (`<= 6` simultaneous active planes).
- **Key invariant:** Creates selectable `ClippingPlane` `Plane` objects synchronized automatically with `SectionPass` solid section caps.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_clip.rs"
```

### Step 25 · `crates/engine/src/commands_render.rs`

- **What you're building:** `view.{outline,lighting,backfaces,edges,point_size,edl}` and per-object `edit.{color,alpha}` (`face_color`, `edge_color`, and `[0.0, 1.0]` translucency overrides).
- **Key invariant:** `view.lighting` switches cleanly between default flat unlit CAD colour and Studio headlight shading; `view.edl` validates `[0.0, 4.0]` / `on` / `off`; and passing `reset` clears per-object overrides so layer swatch colors shine through again.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_render.rs"
```

### Step 26 · `crates/engine/src/commands_file.rs`

- **What you're building:** Headless-safe `file.{save,open,import,export_obj}` and `view.screenshot` commands emitting structured `ui_action` intents when paths are omitted in interactive UI shells.
- **Key invariant:** `cmd_view_screenshot` passes `&doc.display.to_render_options()` directly into `render_scene_with_options`, preserving `lighting`, `edl_strength`, `point_size`, `outlines`, and all `<= 6` `clip_planes` on headless servers.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_file.rs"
```

### Step 27 · `crates/engine/src/commands_text.rs`

- **What you're building:** `text.add` (`Text [x,y,z] [size] <prose or $TeX$>`) and `view.names` (`View Names On|Off`) 3D viewport annotation commands.
- **Key invariant:** Stores 3D text on `EntityRecord` backed by a `laika_rs::Point` in `Session` so equations participate in layers, selection, Gumball moves, undo/redo, and `.laika` archives!

```rust
--8<-- "laika_viewer/crates/engine/src/commands_text.rs"
```

### Step 28 · `crates/engine/src/tests_modeling.rs`

- **What you're building:** Modeling & surfacing regression suite covering Platonic solids, NURBS curves, `Loft`, `Sweep1`, `Sweep2`, `Network`, `4 Points`, `Revolve`, and `Measure` quadrature.
- **Key invariant:** Verifies both dotted IDs and multi-word Session Viewer command phrases (`Nurbs Surface Loft`, `Nurbs Nurbs Network`).

```rust
--8<-- "laika_viewer/crates/engine/src/tests_modeling.rs"
```

### Step 29 · `crates/engine/src/tests_edit_query.rs`

- **What you're building:** Editing, clipping, query, group/graph, and undo rollback test suite (`Orient 3 Points`, `Explode`, `Split`, `Project`, `Clipping Plane`, `Select Small`, `Snap`).
- **Key invariant:** Confirms failed commands leave zero orphan entries on `UndoStack`.

```rust
--8<-- "laika_viewer/crates/engine/src/tests_edit_query.rs"
```

## Run and observe

Lint, check `wasm32`, and run the `laika-viewer-engine` suite—which verifies all `114` command IDs (`every_registered_command_obeys_dotted_lowercase_convention`), Platonic BRep/Mesh solids, NURBS curves & surfacing (`Loft`/`Sweep1`/`Sweep2`/`Network`/`Revolve`), `Orient 3 Points`, `Explode`, `Split`, `Project`, `Clipping Plane`, Gauss-Legendre `Area` & `Volume`, and atomic undo rollback:

```sh
cargo clippy -p laika-viewer-engine --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-engine -- --nocapture
cargo check -p laika-viewer-engine --target wasm32-unknown-unknown
```

## Predict and try

1. **Perforated BRep SI volume:** Predict the exact SI volume (`m^3`) reported by `measure.volume` after creating a `300 × 300 × 100 mm` perforated block with an `R = 50 mm` cylindrical through-hole (`solid.block_with_hole 300 300 100 50`):
   - Solid outer block volume: `300 × 300 × 100 = 9,000,000 mm^3` (`0.009 m^3`).
   - Subtracted cylindrical bore: $\pi \times 50^2 \times 100 \approx 785{,}398\,\text{mm}^3$ (`0.000785 m^3`), leaving **`~0.008215 m^3`**!
2. **Appearance & query verbs:** Run the editing, measurement, snap, and outline regression test directly:

```sh
cargo xtest -p laika-viewer-engine -- measure_select_lock_element_snap_and_outline_commands --nocapture
cargo xtest -p laika-viewer-engine -- surfaces_ext_loft_sweep1_sweep2_network_4pt_and_revolve --nocapture
```

## Question and answer

**Why does `AGENTS.md` forbid opening file pickers or modal dialogs inside engine commands?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Trace what happens when `laika-viewer-cli exec --cmd "solid.box 120 240 600" --cmd "view.edl 0.4"` or an autonomous MCP agent invokes `run_by_id` on a headless Linux CI container with no display server.

    **The answer:** Engine commands are called identically by the native standalone desktop `egui` window (`open <path>` / `save <path>` / `view.screenshot <path>`), the browser WebGPU app (`ui_action` multi-file `<input type="file" multiple>`, `potree2_sibling_paths` URL fetch, and `Blob` downloads), headless CLI scripts, and MCP JSON-RPC clients. Keeping every engine command a pure `(Document, JSON) -> Result<CommandOutput>` transition guarantees deterministic, non-blocking execution across both Web and standalone desktop.

## Validation

Verified via `cargo clippy -p laika-viewer-engine -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-engine` (`6/6` unit tests + `1/1` doctest passed), `cargo check -p laika-viewer-engine --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 08`).

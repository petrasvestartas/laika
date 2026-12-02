# Tutorial 8 · 114 CAD Engine Commands, NURBS Surfacing, Topological Editing, and Quadrature

## Goal

Build the `L5` `laika-viewer-engine` crate registering **`114` self-describing `<area>.<thing>` commands** plus multi-word CAD phrase aliases—implementing analytical `BRep` and welded `Mesh` solids, rational NURBS surfacing (`Loft`, `Sweep1`, `Sweep2`, `Network`, `4 Points`, `Revolve`), rigid 3-point orientation, topological splitting/exploding/projection, multi-plane clipping, `8×8` Gauss–Legendre surface-area quadrature, 3D `$TeX$` annotations, and headless-safe file/render verbs.

![Parametric CAD catalog row — BRep box, perforated block-with-hole, selected cylinder with Gumball, revolved NURBS vessel, BRep torus, and rational NURBS arch](../screenshots/tutorials/t08.png)

## How it works

A professional CAD system exposes one deterministic execution engine beneath its interactive command bar, keyboard shortcuts, batch CLI scripts, and Model Context Protocol (MCP) tool server. `laika-viewer-engine` defines that layer as a static `COMMANDS` slice of `114` `CommandSpec` descriptors (`spec.rs`, `registry.rs`). Each `CommandSpec` pairs a validated dotted lowercase identifier (`solid.box`, `surface.sweep1`, `edit.split`, `measure.area`) with typed `ParamSpec` metadata (`json_schema()`), a `mutates_doc: bool` transaction flag, and a pure `(Document, Value) -> Result<CommandOutput>` handler that never opens blocking OS dialogs. When `mutates_doc` is `true`, `run_by_id` wraps execution in `Document::run_atomic`, committing a single undo step on `Ok` and rolling back cleanly on `Err`; when `mutates_doc` is `false` (camera presets, selection filters, shading toggles, mass-property queries), execution runs directly without disturbing the `redo_stack`.

Above `run_by_id`, `run_command_line` (`parse.rs`, `aliases.rs`, `commands_clip.rs`) unifies machine JSON (`solid.box {"dx":120,"dy":240,"dz":600}`) with conversational CAD shorthand (`Nurbs Surface Loft`, `Orient 3 Points`, `Clipping Plane 3Point`, `Text 0,0,500 $F_{ji} = q_{ij}\ell_{ij}$`). Multi-word phrases resolve via longest alphanumeric-compacted prefix matching, while positional tokens walk `spec.params`—automatically skipping optional `vec3`, `f64`, `bool`, and `mode` slots when scalar arguments appear first (`solid.box 120 240 600`) and resolving world `w`, relative `@`, polar `r<deg`, and `CPlane` coordinates in millimetres.

Across its `25` production modules, the engine implements five major geometric and CAD subsystems:

1. **Rational NURBS Curves & Surfacing (`commands_nurbs.rs`, `commands_curves_ext.rs`, `surfacing_ext.rs`, `commands_surfaces_ext.rs`):** Exact conics (`arc`, `circle`, `ellipse`, `parabola`), clamped/periodic `NurbsCurve` splines, Newell-aligned `align_and_loft`, perpendicular-frame `sweep1` with 4D homogeneous `(wx, wy, wz, w)` curve blending, auto-oriented `sweep2`, Coons/bipartite-DFS `network_surface`, `[a, d, b, c]` tensor-product `four_points` patches, and selected-curve `revolve`.
2. **Analytical Solids, Seam Welding & Timber Joinery (`commands_solids.rs`, `commands_solids_ext.rs`, `commands_scene.rs`):** Analytical `BRep` primitives, circumradius-calibrated Platonic solids (`Mesh` or planar `BRep`), `6`-patch `QuadSphere` cube-spheres stitched via `3×3×3` spatial-hash vertex welding, hemispherical `Capsule` meshes, half-space `cut_by_plane`, and timber `Element` beams carrying `cross_lap` `ElementFeature` outlines.
3. **Rigid Alignment & Topological Editing (`commands_edit.rs`, `commands_edit_ext.rs`, `commands_split_ext.rs`, `commands_explode_ext.rs`, `commands_project_ext.rs`, `commands_clip.rs`):** 3-landmark Gram–Schmidt `orient3`, three-mode `edit.split` (two-half `±n` plane split, local-frame cutter curves on curves/surfaces/active BRep sub-faces, and parameter `t`), curve `trim` vs arc-length `extend`, UV-trim-preserving `explode`, local-frame planar `project`, `Session.tree` grouping, `Session.graph` topological edges, and `180°` `x_axis`-conjugated clipping-plane flips.
4. **Exact Differential Quadrature & Mass Properties (`commands_measure_ext.rs`, `commands_view.rs`):** Knot-span `8×8` Gauss–Legendre quadrature for exact `NurbsSurface` area, signed vs unsigned polygon-fan integration for folded vs curved `Mesh`/`BRep` faces, and `|det(M_3×3)|`-scaled solid volumes in `mm³` and SI `m³`.
5. **Viewport Appearance, 3D `$TeX$` Annotations & Headless-Safe I/O (`commands_render.rs`, `commands_text.rs`, `commands_file.rs`):** Studio lighting, Arctic GTAO, Eye-Dome Lighting (`view.edl`), per-object color/alpha overrides, `Point`-anchored 3D `$TeX$` equations, and `ui_action` intents for browser downloads/pickers alongside native headless file and PNG output.

## Prerequisites and owned files

Requires [Tutorial 6](tutorial-six-document.md) and [Tutorial 7](tutorial-seven-formats.md). Owns **29 files** in `crates/engine/`:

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

### Phrase resolution and `CPlane`-aware optional-parameter parsing (`crates/engine/src/parse.rs:15:147`)

```rust
--8<-- "laika_viewer/crates/engine/src/parse.rs:15:147"
```

After `run_command_line` (`parse.rs:16:59`) enforces a `64 KiB` line cap, rewrites multi-word `Clipping Plane` / `View` / `Edge Color` phrases (`commands_clip::rewrite_phrase`), routes `Gumball` subcommands, and resolves `PHRASE_ALIASES` via `resolve_command_head`, it checks whether the argument tail starts with `{` (direct JSON object) or whitespace-separated CAD tokens. In token mode, `positional_idx` advances across `spec.params` with lookahead skipping:

- An optional `"vec3"` parameter (such as `origin` in `solid.box`) is skipped automatically when the current token lacks `,` or `<`, allowing `solid.box 120 240 600` to bind `dx=120, dy=240, dz=600` while `solid.box 0,0,100 120 240 600` binds `origin=[0,0,100]` first.
- Optional `"f64"`, `"bool"`, and `clip.add` `"mode"` slots are similarly skipped when the token does not parse as their kind.
- `"rest"` parameters consume the remaining joined tail verbatim (supporting spaces and symbols in `Text 0,0,500 $F_{ji} = q_{ij}\ell_{ij}$` or `Select By Name Timber Beam`), `"points"` greedily collects coordinate tokens up to the next `key=value` override, and required `"vec3"` slots accept either `x,y,z` / polar `r<deg` tokens (resolved through `doc.cplane`) or three consecutive scalars `dx dy dz` (`Move 200 0 0`).

### 3D NURBS surfacing: `align_and_loft`, 4D homogeneous `sweep1`, and bipartite `network_surface` (`crates/engine/src/surfacing_ext.rs:21:133`)

![3D NURBS surfacing constructions: align_and_loft seam alignment, sweep1 perpendicular frames, and bipartite network_surface](../screenshots/tutorials/explain-08-commands.png)

```rust
--8<-- "laika_viewer/crates/engine/src/surfacing_ext.rs:21:133"
```

Raw CAD curves picked in arbitrary viewport order rarely share compatible orientations, seam points, or knot vectors. `surfacing_ext.rs` normalizes them before calling `laika_rs::Primitives`:

- **Seam and winding alignment in `align_and_loft`:** Open and closed curves cannot be mixed. Across closed loops, `loop_normal` evaluates Newell's area-weighted polygon normal (`∑ (a_y - b_y)(a_z + b_z)` cyclically over `32` samples); if consecutive loop normals oppose (`a · b < 0`), the current loop is reversed, and `change_closed_curve_seam` shifts its parameter seam to `cur.closest_parameter(&prev.point_at_start())` so lofted tubes never twist. Across open curves, `cur` is reversed whenever `‖s1 - e0‖ + ‖e1 - s0‖ < ‖s1 - s0‖ + ‖e1 - e0‖`.
- **Perpendicular frames and 4D rational blending in `sweep1`:** Each profile's sampled centroid is projected onto `rail` via `closest_parameter` to find its station `t`, and the profile is pulled into the rail's rotation-minimizing frame `rail.perpendicular_plane_at(t, false)` via `Xform::world_to_frame`. When multiple profiles are supplied, a temporary degree-1 loft (`Primitives::create_loft(&locals, 1)`) homogenizes their degrees and knot vectors, and `iso_curve(0, v)` extracts knot-compatible local profiles `shared`. Along merged rail sample parameters, `blend_curves` (`surfacing_ext.rs:230:239`) linearly interpolates 4D homogeneous control points `(wx, wy, wz, w)` (`get_cv_4d` / `set_cv_4d`), maps each section back into 3D via `Xform::to_frame`, and lofts up to cubic degree.

For intersecting curve grids (`4..=32` curves), `network_surface` (`surfacing_ext.rs:165:228`) tries an exact 4-boundary Coons patch (`Primitives::create_edge`) first when `4` curves are given, and otherwise partitions the network by graph 2-coloring:

```rust
--8<-- "laika_viewer/crates/engine/src/surfacing_ext.rs:165:228"
```

Pairwise closest points (`closest_parameters_curve`) within `tol = 1e-3 * pts_diag` populate the symmetric intersection table `cross[i][j]`. Depth-first search assigns `side[i] in {false, true}` across every crossing pair—rejecting networks where two curves of the same family cross (`Some(b) == side[i]`), disconnected curves remain uncolored, or any `(U, V)` pair fails to intersect—before sorting the `U` family monotonely along `vs[0]` and lofting.

### Cube-sphere seam welding with a `3×3×3` spatial hash (`crates/engine/src/commands_solids_ext.rs:206:247`)

![Cube-sphere projection with 3×3×3 spatial-hash seam welding and parametric joinery Element features](../screenshots/tutorials/explain-08-solids-weld.png)

```rust
--8<-- "laika_viewer/crates/engine/src/commands_solids_ext.rs:206:247"
```

`solid.quad_sphere` (`commands_solids_ext.rs:124:147`) projects six cube faces onto a sphere of radius `r` (`Primitives::quad_sphere`) and subdivides each patch into `sub × sub` quads (`6 × 8 × 8 = 384` quads by default). Because the six patches are generated independently, seam edges and corners carry duplicate vertices that differ by `~1e-15` floating-point rounding. Hashing `(p[i] / step).round() as i64` into a single voxel cell alone would fail whenever two nearly identical seam points straddle a half-integer cell boundary. `weld_pt` solves this cleanly by setting `step = max(size * 1e-9, 1e-12)` and probing all `27` cells in the `3×3×3` neighborhood (`dx, dy, dz in -1..=1`), merging any vertex within Euclidean distance `<= step` into one watertight `Mesh`.

### 3-landmark rigid `orient3` and local-frame topological `edit.split` (`crates/engine/src/commands_edit_ext.rs:75:108`)

![3-point rigid frame alignment (transform.orient3) and 3-mode plane/curve splitting and trimming](../screenshots/tutorials/explain-08-orient-split.png)

```rust
--8<-- "laika_viewer/crates/engine/src/commands_edit_ext.rs:75:108"
```

`cmd_transform_orient3` aligns assembly components between three source landmarks `(s0, s1, s2)` and three target landmarks `(t0, t1, t2)` without introducing non-uniform scale or shear. `frame_axes` (`commands_edit_ext.rs:168:176`) builds right-handed orthonormal bases `ux = unit(p1 - p0)`, `uz = unit((p1 - p0) × (p2 - p0))`, `uy = uz × ux` (rejecting collinear triples), and left-multiplies `Xform::frame_to_world(dst) * Xform::world_to_frame(src)` onto the selected entities.

When splitting geometry with cutter curves in `commands_split_ext.rs` (`86:146`), the target entity may sit under an arbitrary world `Xform` while the cutter curves sit under different transforms:

```rust
--8<-- "laika_viewer/crates/engine/src/commands_split_ext.rs:86:146"
```

`split_by_cutters` extracts each cutter as a world-space `NurbsCurve`, multiplies it by `inv = place.inverse()` to pull all cutters into the target's local coordinate frame, invokes the matching `laika_rs::split` kernel (`split_line_by_curves`, `split_polyline_by_curves`, `split_curve_by_curves`, `split_surface_by_curves`, or sub-face `split_brep_face_by_curves` indexed by `doc.selection.active_sub_id`), and re-attaches `place` to every resulting piece.

### `8×8` Gauss–Legendre surface-area quadrature and signed fan areas (`crates/engine/src/commands_measure_ext.rs:185:235`)

![8×8 Gauss-Legendre knot-span surface area quadrature and determinant-scaled world volume](../screenshots/tutorials/explain-08-gauss-area.png)

```rust
--8<-- "laika_viewer/crates/engine/src/commands_measure_ext.rs:185:235"
```

Tessellating a curved NURBS shell into coarse display triangles systematically underestimates surface area. Instead, `nurbs_surface_area` integrates the exact differential area element `∫∫ ‖S_u(u, v) × S_v(u, v)‖ du dv` directly on the world-transformed `NurbsSurface`: it decomposes the `(u, v)` domain along knot spans (`get_span_vector(0)` × `get_span_vector(1)`) where the rational basis functions are `C^∞` smooth, maps the `8`-point Gauss–Legendre nodes and weights `GAUSS_8` from `[-1, 1]` onto `[u0, u1] × [v0, v1]` via half-widths `(uh, vh)` and midpoints `(um, vm)`, evaluates first partial derivatives `[S, S_v, S_u] = srf.evaluate(u, v, 1)`, and accumulates `wu * wv * uh * vh * ‖du × dv‖` (`64` evaluations per knot span, exact for polynomials up to degree `15`).

For polygonal `Mesh` and `BRep` faces, `face_world_area` handles both non-planar warped quads and concave planar polygons: when no pre-ear-clipped `mesh.triangulation` cache is present, it builds a triangle fan from `cs[0]` and compares the sum of unsigned cross-product magnitudes `unsigned = ∑ ‖(b - a) × (c - a)‖` against the vector sum magnitude `‖summed‖ = ‖∑ (b - a) × (c - a)‖`. If any fan triangle flips orientation against `summed` (`dot < 0`, indicating a concave planar polygon whose exterior fan triangles cancel interior overlap), it returns `0.5 * ‖summed‖`; otherwise (convex or smoothly curved non-planar faces), it returns `0.5 * unsigned`.

## Build

### Step 1 · `crates/engine/Cargo.toml`

Declare the `L5` `laika-viewer-engine` manifest linking `model`, `geometry`, `render`, `doc`, `io`, `laika_rs`, `serde`, and `serde_json`, keeping the command engine independent of `egui`, `eframe`, `winit`, `rfd`, and `mcp`.

```toml
--8<-- "laika_viewer/crates/engine/Cargo.toml"
```

### Step 2 · `crates/engine/src/lib.rs`

Declare all `25` production submodules plus the `2` `#[cfg(test)]` suites (`tests_modeling`, `tests_edit_query`) and re-export `COMMANDS`, `CommandSpec`, `ParamSpec`, `CommandOutput`, `find_command`, `matching_commands`, `run_by_id`, and `run_command_line`.

```rust
--8<-- "laika_viewer/crates/engine/src/lib.rs"
```

### Step 3 · `crates/engine/src/spec.rs`

`spec.rs` defines `ParamSpec` (`const fn req` and `const fn opt`), `CommandOutput` (`command_id`, `message`, `created: Vec<EntityId>`, and structured `data: Value`), and `CommandSpec`. `CommandSpec::json_schema()` translates each `ParamSpec.kind` (`"f64"` -> `"number"`, `"u64"` -> `"integer"`, `"bool"` -> `"boolean"`, `"vec3" | "points" | "ids"` -> `"array"`, `"string" | "rest"` -> `"string"`) into a draft JSON Schema `inputSchema` object consumed directly by MCP `tools/list` in [Tutorial 10](tutorial-ten-mcp.md).

```rust
--8<-- "laika_viewer/crates/engine/src/spec.rs"
```

### Step 4 · `crates/engine/src/commands_solids.rs`

`commands_solids.rs` implements the core analytical `BRep` primitives—`solid.box`, `solid.block_with_hole`, `solid.cylinder`, `solid.sphere`, `solid.cone`, `solid.torus`, and `solid.cut_plane`—together with shared argument validators (`pos_f64` enforcing `(0, 1e8] mm`, `req_vec3`, `opt_vec3`, `val_to_vec3`). Because `BRep::create_box` and `BRep::create_block_with_hole` center local `Z` on `[-dz/2, +dz/2]`, `cmd_solid_box` and `cmd_solid_block_with_hole` translate `Z` by `origin[2] + dz * 0.5` so boxes rest flush on the `Z = origin[2]` plane. Geometric domain guards reject invalid topology before kernel construction: `block_with_hole` requires `2 * hole_radius < 0.96 * min(dx, dy)` so the bore never breaches the outer walls, `torus` requires `minor_radius < major_radius`, and `cut_plane` bakes the selected BRep's local `xform`, slices it with `Plane::from_point_normal(origin, unit_normal, Some(true))`, and returns an error (triggering `run_atomic` rollback) if `cut.face_count() == 0`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_solids.rs"
```

### Step 5 · `crates/engine/src/commands_nurbs.rs`

`commands_nurbs.rs` implements `curve.point`, `curve.line` (with optional end `Arrowhead::END`), `curve.arc` (`Primitives::arc` 3-point rational quadratic circular arc), `curve.polyline` (`2..=100,000` finite vertices), `curve.circle` (`Primitives::circle`), `surface.extrude` (`Primitives::create_extrusion` sweeping a NURBS circle along a nonzero 3D vector), `surface.wave` (centering `Primitives::wave_surface(size, amplitude)` around `origin`), and the parametric fallback `cmd_surface_revolve` (revolving a 3-point rational quadratic profile arc `360°` (`TAU`) around `+Z` via `Primitives::create_revolve`).

```rust
--8<-- "laika_viewer/crates/engine/src/commands_nurbs.rs"
```

### Step 6 · `crates/engine/src/commands_scene.rs`

`commands_scene.rs` implements timber `Element` joinery (`element.box`, `element.attributes`, `element.interactions`) and document lifecycle commands (`doc.demo_scene`, `doc.undo`, `doc.redo`, `doc.clear`). `cmd_element_box` wraps a `BRep::create_box` inside a `laika_rs::Element` (`"TimberBeam"`) and attaches a `"cross_lap"` `ElementFeature` containing closed front-pocket and top-seat `Polyline` outlines offset by `0.4 mm` from the timber faces so joint outlines read crisply without z-fighting. `cmd_doc_demo_scene` resets the document (preserving `display.layers_panel`) and populates an architectural showcase pavilion across four layers (`Solids`, nested `Timber Beams`, `Surfaces`, and `Annotations`): four `BRep` columns, two notched `PrimaryBeam` `Element`s, a perforated `OculusPlinth`, a degree-2 `Primitives::create_loft` NURBS vault across three vertical `YZ` arches, a plan circle, and a `LoadVector` arrow.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_scene.rs"
```

### Step 7 · `crates/engine/src/commands_edit.rs`

`commands_edit.rs` implements rigid/uniform transforms (`transform.move`, `transform.rotate`, `transform.scale`, `transform.delete`) and core selection commands (`select.all`, `select.hide`, `select.show`, `select.by_id`, `select.clear`, `select.mode`, `select.lasso`). `cmd_transform_rotate` and `cmd_transform_scale` conjugate around `selection_pivot(doc)` (`doc.selection_or_scene_bounds().center()`) via `Gizmo::centred_about`, clamping `scale` `factor` to `[1e-4, 1e4]` so zero or negative factors cannot singularize `InstanceRow.model`. `cmd_select_all` selects only visible unlocked entities on visible layers, and `cmd_select_hide` automatically removes newly hidden entities from `doc.selection.selected`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_edit.rs"
```

### Step 8 · `crates/engine/src/commands_layers.rs`

`commands_layers.rs` implements all `10` hierarchical layer commands: `layer.panel` (`toggle | on | off | all`, incrementing `display.layers_expand_all` on `"all"`), `layer.create` and `layer.create_sublayer` (cycling through the 6-swatch `PALETTE` and activating the new layer), `layer.rename`, `layer.delete` (`Document::delete_layer_tree`), `layer.duplicate` (`Document::duplicate_layer`), `layer.set_visible`, `layer.set_locked` (pruning newly locked subtree objects from `doc.selection.selected`), `layer.set_color` (`#RRGGBB` or `"original"` / `"default"` via `Document::set_layer_color_and_sync`), and `layer.set_current`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_layers.rs"
```

### Step 9 · `crates/engine/src/commands_view.rs`

`commands_view.rs` implements `view.fit`, `view.standard` (`iso | top | front | right | back | left`), `view.projection` (scale-matched `Orthographic` vs `Perspective`), `view.display_mode` (`shaded_edges | shaded | wireframe | arctic | xray`), `view.arctic`, `view.shadows`, `view.opacity` (`[0.05, 1.0]`), `view.grid`, `view.section_plane` (setting `[0.0, 0.0, -1.0, z_mm]` so `-z + z_mm >= 0` retains geometry below `z_mm`), `view.cplane` (`xy | xz | yz`), and `cmd_measure_volume`. For exact world-space mass properties under scaled or mirrored transforms, `cmd_measure_volume` multiplies each `BRep`, `Mesh`, or `Element` local volume (`mm³`) by `xform_abs_det3(xf)`—the absolute determinant `|det(M_3×3)|` of its world `Xform`—before converting to SI `m³` via `VolumeM3::from_mm3`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_view.rs"
```

### Step 10 · `crates/engine/src/registry.rs`

`registry.rs` declares the `commands_table!` macro and the authoritative `COMMANDS` slice containing all **`114` commands**, verified at test time by `every_registered_command_obeys_dotted_lowercase_convention` (`assert_eq!(COMMANDS.len(), 114)` + `CommandId::parse(spec.id)`). It also provides `find_command`, `matching_commands` (multi-word substring filtering across `id`, `label`, and `summary`, sorted so prefix matches on `label`, the second segment of `id`, or `id` rank first in the Command Dock completion popup), and `run_by_id` (gating `Document::run_atomic` strictly on `spec.mutates_doc`).

```rust
--8<-- "laika_viewer/crates/engine/src/registry.rs"
```

### Step 11 · `crates/engine/src/aliases.rs`

`aliases.rs` maps conversational multi-word and single-word CAD commands (`Layers All`, `View Isometric`, `Nurbs Surface Loft Smooth`, `Nurbs Nurbs Network`, `Tetrahedron Mesh`, `Orient 3 Points`, `Select Lasso`, `Box`, `Fit`, ...) onto `(dotted_command_id, injected_arg_prefix)` pairs via `PHRASE_ALIASES`. When `resolve_command_head` sees a command head without a dot (`.`), `spells(phrase, &words)` compacts both the candidate phrase and successive input tokens to lowercase ASCII alphanumeric characters (`compact`), halting immediately if a token contains coordinate or assignment punctuation (`','`, `'<'`, `'='`, `'{'`, `'"'`, `'\''`). Among all matching aliases, `max_by_key` picks the longest compacted character count `(nc, nw)`, slices the unconsumed tail via `slice_after_n_words`, and prepends any `injected_arg_prefix` (`mode=all`, `mesh=true`, `style=smooth`) ahead of the user's arguments.

```rust
--8<-- "laika_viewer/crates/engine/src/aliases.rs"
```

### Step 12 · `crates/engine/src/parse.rs`

`parse.rs` implements `run_command_line` together with `apply_section_shorthand` (`Section 450` or `Section XY 0,0,450`), two-number `edit.extend` domain shorthand (`Extend -0.5 1.5`), positional optional-parameter skipping, `mesh`/`brep` boolean flags on Platonic solids, and `coerce_token` (delegating coordinate tokens to `laika_viewer_geometry::parse_coord` + `resolve_coord(&doc.cplane)`).

```rust
--8<-- "laika_viewer/crates/engine/src/parse.rs"
```

### Step 13 · `crates/engine/src/commands_solids_ext.rs`

`commands_solids_ext.rs` adds `solid.pyramid`, the four regular Platonic solids (`solid.tetrahedron`, `solid.octahedron`, `solid.dodecahedron`, `solid.icosahedron`), `solid.quad_sphere`, and `solid.capsule`:

- `add_platonic` generates a unit prototype (`Primitives::{tetrahedron, octahedron, icosahedron}` or `Mesh::create_dodecahedron`), computes its exact vertex circumradius `c_rad = max ‖v‖`, scales uniformly by `r / c_rad` so every vertex lies at exact radius `r`, and emits either a `Mesh` (`mesh = true`) or a closed planar-face `BRep::from_polylines` (`mesh = false`).
- `cmd_solid_quad_sphere` subdivides six cube-sphere patches (`subdivisions` clamped to `2..=64`, default `8`) and welds seam vertices through `weld_meshes` / `weld_pt` (`3×3×3` neighbor cell probe).
- `cmd_solid_capsule` enforces `height > 2 * radius` so the central shaft segment `[0, 0, r] -> [0, 0, h - r]` has positive length before calling `Primitives::capsule_mesh`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_solids_ext.rs"
```

### Step 14 · `crates/engine/src/commands_curves_ext.rs`

`commands_curves_ext.rs` implements `curve.nurbs` (`2..=4,096` control points, auto-detecting closed loops when `pts.len() >= 4` and start/end coincide within `1e-9 mm`, clamping degree to `1..=min(n - 1, 11)`), `curve.close` (closing open `Polyline`s by appending `pts[0]` and rebuilding open `NurbsCurve`s as periodic closed splines while preserving width, color, and arrowheads), `curve.ellipse` (`Primitives::ellipse`), `curve.parabola` (`Primitives::parabola` from either `start + span + height` or explicit 3D `start + apex + end`, rejecting collinear triples), `curve.arrow`, and `edit.arrowhead` (`none | start | end | both`).

```rust
--8<-- "laika_viewer/crates/engine/src/commands_curves_ext.rs"
```

### Step 15 · `crates/engine/src/surfacing_ext.rs`

`surfacing_ext.rs` houses the pure kernel surfacing functions: `check_valid_surface` (verifying `srf.is_valid()`, positive `(u, v)` CV counts, and finite coordinates on every CV), `align_and_loft` (Newell `loop_normal` winding alignment + `change_closed_curve_seam` + open-curve endpoint distance minimization + `Primitives::create_loft`), `sweep1` (centroid projection, `perpendicular_plane_at` frames, degree-1 loft knot homogenization, and 4D homogeneous `blend_curves`), `sweep2` (rail and shape start/end auto-orientation + `Primitives::create_sweep2`), and `network_surface` (`Primitives::create_edge` 4-curve Coons patch + pairwise `closest_parameters_curve` bipartite 2-coloring DFS).

```rust
--8<-- "laika_viewer/crates/engine/src/surfacing_ext.rs"
```

### Step 16 · `crates/engine/src/commands_surfaces_ext.rs`

`commands_surfaces_ext.rs` binds `surfacing_ext` to six commands—`cmd_surface_loft` (`smooth | straight | open | closed`), `cmd_surface_sweep1`, `cmd_surface_sweep2`, `cmd_surface_network`, `cmd_surface_four_points`, and `cmd_surface_revolve_ext`. In `cmd_surface_four_points`, four cyclically ordered perimeter corners `[a, b, c, d]` are checked for non-zero diagonal cross-product area `‖(c - a) × (d - b)‖ > 1e-12 * size²` and reordered into `[a, d, b, c]` to match the row-major `2×2` `(u, v)` control-point grid expected by `NurbsSurface::create(false, false, 1, 1, 2, 2, &pts)`. `cmd_surface_revolve_ext` revolves any selected profile curves around a two-point `(origin, axis_end)` axis by `angle_deg in (0, 360]`, or delegates to `commands_nurbs::cmd_surface_revolve` when no curves are selected and `radius` + `height` are given.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_surfaces_ext.rs"
```

### Step 17 · `crates/engine/src/commands_edit_ext.rs`

`commands_edit_ext.rs` implements `transform.copy` (cloning unlocked entities via `Document::add_geometry` with fresh GUIDs and shifted world `Xform`s), `transform.orient3` (3-landmark Gram–Schmidt `frame_axes` conjugation), `edit.trim` (restricting `Line`, `NurbsCurve`, or degree-1-converted `Polyline` to normalized `0 <= t0 < t1 <= 1`), and `edit.extend`—which accepts either normalized outer parameters `t0 <= 0, t1 >= 1` or a positive world arc-length `distance` (`mm`), converting `distance` into `dt = dist / world_length` and extending `Line` and `NurbsCurve` domains onto `[-dt, 1 + dt]`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_edit_ext.rs"
```

### Step 18 · `crates/engine/src/commands_explode_ext.rs`

`commands_explode_ext.rs` implements `edit.explode` (`MAX_PARTS = 4,096`), decomposing four geometry families while preserving each parent's layer and world `Xform`:

- `Polyline`: consecutive non-degenerate vertex pairs (`distance > 1e-12`) become individual `Line` entities inheriting `width`, `dash`, and `linecolor`.
- `BRep` (`2..=4,096` faces): `face_brep` and `copy_brep_edge` extract each topological face into a standalone single-face `BRep`—copying its carrier NURBS surface, 3D edge curves, vertex tolerances, surface-matched 2D UV trimming `pcurves` (`curve_2d_index` and seam `curve_2d_index_2`), wire loop orientations, `facecolor`, and outer shell `face_orientation(idx)`.
- `Mesh` (`2..=4,096` faces): `face_mesh` remaps each face's outer vertex ring together with any inner `face_holes` rings into a standalone single-face `Mesh` preserving `objectcolor`.
- `PointCloud` (`2..=4,096` points): unpacks into individual `Point` entities inheriting `point_size` and per-point `pointcolor`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_explode_ext.rs"
```

### Step 19 · `crates/engine/src/commands_split_ext.rs`

`commands_split_ext.rs` dispatches `edit.split` across three geometric modes:

1. **Two-half plane split (`split_by_plane`):** When `origin` and `normal` are provided, bakes the selected `BRep`'s world `Xform` and runs `cut_by_plane` with both `+u` and `-u` unit normals (`p_pos` and `p_neg`), replacing the original solid with both closed halves (`_A` and `_B`) or returning an error if either half is empty.
2. **Cutter-curve split (`split_by_cutters`):** When `>= 2` entities are selected without `t`, transforms cutter curves (`targets[1..]`) by `place.inverse()` into `targets[0]`'s local frame and splits `Line`, `Polyline`, `NurbsCurve`, `NurbsSurface` (into a trimmed multi-face `BRep`), or the active sub-face (`active_sub_id`) of a `BRep`.
3. **Parameter split (`split_curve_at_t`):** Splits a selected `Line`, `NurbsCurve`, or `Polyline` at normalized parameter `t in (1e-6, 1 - 1e-6)` (default `0.5`).

```rust
--8<-- "laika_viewer/crates/engine/src/commands_split_ext.rs"
```

### Step 20 · `crates/engine/src/commands_project_ext.rs`

`commands_project_ext.rs` implements `edit.project` (`xy | yz | zx | cplane | 3point`), `group.add`, and `graph.add_edge`. To project an entity onto a world `Plane` without flattening or discarding its `Session` `Xform`, `cmd_edit_project` conjugates the singular projection matrix by the entity's world placement: `loc = inv * Xform::project_to_plane(&pln) * place`, applies `loc` to local `Point`, `Line`, `Polyline`, `NurbsCurve`, or `Mesh` geometry (rejecting curves that collapse to a point along the projection ray, and stripping stale `"nx"`, `"ny"`, `"nz"` vertex normal attributes on projected meshes so face normals recompute cleanly). `cmd_group_add` parents selected entities under a named `TreeNode` group in `Session.tree`, and `cmd_graph_add_edge` connects two distinct unlocked entities with an optional `attribute` label in `Session.graph`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_project_ext.rs"
```

### Step 21 · `crates/engine/src/commands_measure_ext.rs`

`commands_measure_ext.rs` implements `measure.distance`, `measure.bounding_box`, `measure.length` (summing exact world-transformed arc lengths across `Line`, `Polyline`, and `NurbsCurve` selections), `measure.area` (combining `8×8` `GAUSS_8` knot-span quadrature in `nurbs_surface_area` with signed/unsigned polygon-fan integration in `face_world_area` across `Mesh`, `BRep`, and `Element` geometries), and `measure.length_bbox`, reporting every result in both CAD millimetres (`mm`, `mm²`) and SI metres (`m`, `m²`).

```rust
--8<-- "laika_viewer/crates/engine/src/commands_measure_ext.rs"
```

### Step 22 · `crates/engine/src/commands_query_ext.rs`

`commands_query_ext.rs` implements selection queries (`select.by_name` case-insensitive substring matching with quote stripping, and `select.small` filtering visible unlocked entities whose world AABB diagonal `b.diagonal() < max_diag_mm`), per-entity locking (`select.lock` and `select.unlock`), `snap.mode` (toggling `SnapConfig.enabled` globally or XOR-flipping individual `SNAP_END`, `SNAP_MID`, `SNAP_CENTER`, `SNAP_VERTEX`, `SNAP_NEAR`, `SNAP_PERP` bits in `display.snap_mask`), and `snap.grid` (`cplane.grid_step_mm` in `(0, 1e7] mm`).

```rust
--8<-- "laika_viewer/crates/engine/src/commands_query_ext.rs"
```

### Step 23 · `crates/engine/src/commands_gumball.rs`

`commands_gumball.rs` implements `gumball.align` (`World | Object | CPlane`, aliasing `"local"` to `Object`), `gumball.pivot` (setting `GizmoSettings.custom_pivot_mm`), `gumball.reset`, and `run_gumball_shorthand` (`Gumball World|Object|CPlane|Pivot x,y,z|Reset`).

```rust
--8<-- "laika_viewer/crates/engine/src/commands_gumball.rs"
```

### Step 24 · `crates/engine/src/commands_clip.rs`

`commands_clip.rs` implements `clip.add` (`<= 6` active planes, inferring `Xy` from `1` point, `Normal` from `2` points, and `ThreePoint` from `3` points when `mode` is omitted, and sizing the plane widget to `max(0.325 * bounds.diagonal(), 300.0) mm`), `clip.flip`, `clip.toggle` (`enabled` and solid section-cap `fill`), `clip.clear`, and the multi-word phrase normalizer `rewrite_phrase`. In `cmd_clip_flip`, each targeted `"Clipping Plane"` entity is rotated by `π` radians (`180°`) around its world `x_axis` centered at its world origin (`Gizmo::centred_about(&rot, &wo)`): rotating around `x_axis` negates `y_axis` while keeping `x_axis` fixed, cleanly inverting `cut = x × y` and the kept half-space `n = -unit(cut)` in `Session`!

```rust
--8<-- "laika_viewer/crates/engine/src/commands_clip.rs"
```

### Step 25 · `crates/engine/src/commands_render.rs`

`commands_render.rs` implements viewport shading verbs—`view.outline`, `view.lighting` (toggling directional + hemisphere lighting over the flat unlit CAD default), `view.backfaces`, `view.edges`, `view.point_size` (`[0.25, 16.0]`), and `view.edl` (setting Eye-Dome Lighting strength in `[0.0, 4.0]` or toggling `0.0 <-> 0.25` on `on`/`off`/empty)—plus per-object overrides `edit.color` (`#RRGGBB`, `#RRGGBBAA`, `r,g,b`, named swatches, or `reset` on face or `edge=true` strokes) and `edit.alpha` (`[0.0, 1.0]` or `reset`).

```rust
--8<-- "laika_viewer/crates/engine/src/commands_render.rs"
```

### Step 26 · `crates/engine/src/commands_file.rs`

`commands_file.rs` implements `file.save`, `file.export_obj`, `file.open`, `file.import`, and `view.screenshot` without modal UI dependencies:

- When `content` is supplied inline (e.g., over MCP JSON-RPC), `open_or_import` decodes UTF-8 or Base64 `.pb`/`.pb.gz` bytes directly in memory after calling `doc.snapshot_for_undo()`.
- On native targets when `path` is provided, `file.save`, `file.export_obj`, `file.open`, `file.import`, and `view.screenshot` read/write disk paths directly—with `cmd_view_screenshot` opening a headless `RenderDevice` and rendering `render_scene_with_options` at `64..=4,096 px` using `&doc.display.to_render_options()`.
- When `path` is omitted in an interactive UI shell (or on `wasm32`), the commands return structured `CommandOutput.data["ui_action"]` intents (`"download_text"`, `"pick_open"`, `"pick_import"`, `"open_url"`, `"screenshot"`) fulfilled asynchronously by the host shell in [Tutorial 9](tutorial-nine-ui.md) and [Tutorial 13](tutorial-twelve-web.md).

```rust
--8<-- "laika_viewer/crates/engine/src/commands_file.rs"
```

### Step 27 · `crates/engine/src/commands_text.rs`

`commands_text.rs` implements `text.add` (`Text [origin] [size] <prose or $TeX$>`, bounded at `2,048` bytes and `6.0..=96.0 pt`, defaulting to `15.5 pt` at `doc.cplane.origin_mm`) and `view.names` (`View Names On|Off`). Anchoring each 3D text or OpenType MATH `$TeX$` label on a `laika_rs::Point` entity inside `Session` with `rec.text` and `rec.text_size_pt` gives 3D equations layer visibility, selection, Gumball transforms, undo/redo, and `.laika` persistence automatically.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_text.rs"
```

### Step 28 · `crates/engine/src/tests_modeling.rs`

`tests_modeling.rs` exercises curve grammar, `Close`, `Arrowhead`, Platonic `BRep` and `Mesh` solids, `Quad Sphere` (`384` welded quads), `Capsule`, `Loft`, `Sweep1`, `Sweep2`, `Nurbs Nurbs Network`, `Nurbs Surface 4 Points`, selected-curve `Revolve`, and hostile non-finite / degenerate parameter rejection.

```rust
--8<-- "laika_viewer/crates/engine/src/tests_modeling.rs"
```

### Step 29 · `crates/engine/src/tests_edit_query.rs`

`tests_edit_query.rs` verifies `Copy`, `Orient 3 Points`, `Explode` (across `BRep`, `Polyline`, `Mesh`, and `PointCloud`), `Trim`, `Extend` (both distance and domain interval), all three `Split` modes, `Project To Plane`, `Add Group`, `Add Edge` + undo/redo, exact `8×8` Gauss–Legendre cylinder `Area` (`2 · π · R · H`), `Select By Name`, `Select Small`, `Lock` / `Lock Off`, `Element` toggles, and `Snap` / `Grid Snap`.

```rust
--8<-- "laika_viewer/crates/engine/src/tests_edit_query.rs"
```

## Run and observe

Lint `laika-viewer-engine`, execute all `7` unit tests plus the `lib.rs` doctest, and verify `wasm32-unknown-unknown` compilation:

```sh
cargo clippy -p laika-viewer-engine --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-engine -- --nocapture
cargo check -p laika-viewer-engine --target wasm32-unknown-unknown
```

All `114` command IDs validate against `CommandId::parse`, and the headless modeling, surfacing, topological editing, file round-trip, and Gauss–Legendre measurement suites complete in milliseconds.

## Predict and try

Before running the two test filters below, predict both exact geometric measurements:

1. **Exact NURBS cylinder lateral area via `8×8` Gauss–Legendre quadrature:** Suppose you create two rational quadratic NURBS circles of radius `R = 100 mm` at `Z = 0` and `Z = 250 mm` (`curve.circle 0,0,0 100` and `curve.circle 0,0,250 100`), loft them linearly (`Nurbs Surface Loft Straight`), and run `Area` (`measure.area`). What surface area in `mm²` does `nurbs_surface_area` report (`2 · π · 100 · 250`), and is it affected by display mesh chordal tolerance?
2. **Perforated BRep volume under `solid.block_with_hole 300 300 100 50`:** Subtracting an `R = 50 mm`, `H = 100 mm` cylindrical through-bore (`π × 50² × 100 ≈ 785,398.2 mm³`) from a `300 × 300 × 100 = 9,000,000 mm³` block yields `~8,214,601.8 mm³` (`~0.008215 m³`). If you then run `Scale 2` (`transform.scale` by `2×`), by what factor does `measure.volume` multiply the reported volume via `xform_abs_det3`?

Verify with:

```sh
cargo xtest -p laika-viewer-engine -- measure_select_lock_element_snap_and_outline_commands --nocapture
cargo xtest -p laika-viewer-engine -- surfaces_ext_loft_sweep1_sweep2_network_4pt_and_revolve --nocapture
```

- **Exact quadrature:** `nurbs_surface_area` evaluates analytic rational surface partials `S_u × S_v` at `8×8` Gauss–Legendre points on each of the four quarter-circle knot spans, matching `2 · π · 100 · 250 ≈ 157,079.63 mm²` (`0.157080 m²`) to well within `< 1 mm²`—completely independent of viewport display tessellation.
- **Determinant-scaled volume:** Scaling uniformly by `2×` produces a 3×3 block with `|det(M_3×3)| = 2³ = 8`, so `cmd_measure_volume` multiplies the local `BRep` volume by `8.0` (`~0.065717 m³`) without needing to bake or rebuild the `BRep`.

## Question and answer

**Why does `cmd_surface_four_points` reorder four cyclically picked perimeter corners `[a, b, c, d]` into `[a, d, b, c]` before calling `NurbsSurface::create(false, false, 1, 1, 2, 2, &pts)`?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Sketch a unit square whose perimeter corners in counter-clockwise CAD picking order are `a = (0, 0)`, `b = (1, 0)`, `c = (1, 1)`, `d = (0, 1)`, and compare that sequence with a tensor-product `2×2` grid `P[i_u][j_v]` stored in row-major order `[P(0,0), P(0,1), P(1,0), P(1,1)]`.

    **The answer:** Users specify a 4-point patch around its boundary loop (`a -> b -> c -> d`), whereas a bilinear tensor-product NURBS surface `S(u, v) = (1 - u)(1 - v) P_00 + (1 - u)v P_01 + u(1 - v) P_10 + uv P_11` indexes control points on a Cartesian `(u, v)` grid. Passing `[a, b, c, d]` directly sets `P_10 = c = (1, 1)` and `P_11 = d = (0, 1)`, crossing the `u = 1` edge with the diagonal and folding the surface into a self-intersecting bowtie! Mapping `[P_00, P_01, P_10, P_11] = [a, d, b, c]` places `a -> b` along `u` (`v = 0`) and `a -> d` along `v` (`u = 0`), producing an unfolded bilinear quad.

## Validation

`laika-viewer-engine` compiles warning-free on native `x86_64` and `wasm32-unknown-unknown`, validates all `114` dotted command IDs and JSON schemas, and passes all `7` modeling, surfacing, editing, file round-trip, and quadrature unit tests plus its doctest while maintaining strict `L5` isolation from UI toolkits. Two intentional scope boundaries apply: `edit.explode` decomposes `Polyline`, multi-face `BRep`, multi-face `Mesh`, and `PointCloud` (`<= 4,096` parts) entities while treating parametric `Element` timber assemblies as atomic structural units, and interactive file/screenshot commands without explicit paths emit declarative `ui_action` payloads executed by the UI host in [Tutorial 9](tutorial-nine-ui.md) and [Tutorial 13](tutorial-twelve-web.md).

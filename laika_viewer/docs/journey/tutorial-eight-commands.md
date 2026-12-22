# Tutorial 8 · 118 CAD Engine Commands, NURBS Surfacing, Topological Editing, and Quadrature

## Goal

Build `laika-viewer-engine` (`L5`, `36` files) registering `118` `<area>.<thing>` commands across `19` domains alongside CAD phrase aliases, `BRep` and welded `Mesh` solids, rational NURBS surfacing, rigid 3-point orientation, topological splitting and exploding, `8×8` Gauss–Legendre area quadrature, 3D math annotations, and deterministic `.laika` archive serialization.

![Parametric CAD catalog row — BRep box, perforated block-with-hole, selected cylinder with Gumball, revolved NURBS vessel, BRep torus, and rational NURBS arch](../screenshots/tutorials/t08.png)

## How it works

`laika-viewer-engine` exposes a static `COMMANDS` slice of `118` `CommandSpec` handlers shared identically by the Command Dock, CLI scripts, `Viewer::run`, and MCP tools:

- `spec.rs`, `registry.rs`, `aliases.rs`, `parse.rs`, and `canonical_laika.rs` pair `<area>.<thing>` IDs and JSON schemas with `PHRASE_ALIASES`, `CPlane`-aware token parsing (`≤ 64 KiB`), `Document::run_atomic` transactions whenever `mutates_doc` is `true`, and key-sorted `save_canonical_laika` serialization.
- `commands_nurbs.rs`, `commands_curves_ext.rs`, `surfacing_ext.rs`, and `commands_surfaces_ext.rs` build exact conics, periodic splines, Newell-aligned `align_and_loft`, 4D homogeneous `sweep1`, auto-oriented `sweep2`, bipartite `network_surface`, `[a, d, b, c]` `four_points` patches, and `revolve`.
- `commands_solids.rs`, `commands_solids_ext.rs`, and `commands_scene.rs` construct analytical `BRep` primitives, circumradius-calibrated Platonic solids, `3×3×3` spatial-hash welded `QuadSphere` meshes, `Capsule` solids, and notched `Element` timber beams.
- `commands_edit.rs`, `commands_edit_ext.rs`, `commands_split_ext.rs`, `commands_explode_ext.rs`, `commands_project_ext.rs`, `commands_layers.rs`, `commands_query_ext.rs`, `commands_gumball.rs`, and `commands_clip.rs` execute transforms, 3-point `orient3`, three-mode `edit.split`, UV-trimmed `explode`, local-frame `project`, layer/selection/snap queries, and `180°` clipping-plane flips.
- `commands_measure_ext.rs`, `commands_view.rs`, `commands_render.rs`, `commands_text.rs`, and `commands_file.rs` compute `8×8` Gauss–Legendre NURBS surface areas and `|det(M_3×3)|` volumes, control viewport shading and 3D OpenType MATH text anchors, and emit headless files or browser `ui_action` intents.

## Prerequisites and owned files

Requires [Tutorial 6](tutorial-six-document.md) and [Tutorial 7](tutorial-seven-formats.md). Owns **37 files** in `crates/engine/`:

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
28. `crates/engine/src/canonical_laika.rs`
29. `crates/engine/src/tests_modeling.rs`
30. `crates/engine/src/tests_edit_query.rs`
31. `crates/engine/src/tests_overlay_cull.rs`
32. `crates/engine/src/bench_overlay_cull.rs`
33. `crates/engine/src/commands_array.rs`
34. `crates/engine/src/tests_scene2.rs`
35. `crates/engine/src/bench_scene2_scenes.rs`
36. `crates/engine/src/bench_scene2.rs`
37. `crates/engine/src/tests_hostile.rs`

### Append-only checkpoint slice (`Stage 08`)

Append `laika-viewer-engine` to root `Cargo.toml` and `src/lib.rs`:

```toml
# Append to [workspace].members in root Cargo.toml:
    "crates/engine",

# Append to [workspace.dependencies]:
laika-viewer-engine = { path = "crates/engine" }

# Append to [dependencies] in root Cargo.toml:
laika-viewer-engine.workspace = true
```

```rust
// Append to root src/lib.rs (not crates/*/src/lib.rs):
pub use laika_viewer_engine as engine;
```

## Core code walkthrough

Each code block below is a read-only excerpt that explains an idea. Type the full files in **Build**.

### 19-domain Command Reference Table (`118` commands in `COMMANDS`)

| Domain | Count | Registered `<area>.<thing>` commands |
| --- | ---: | --- |
| `solid.*` | `14` | `box`, `cylinder`, `sphere`, `cone`, `torus`, `block_with_hole`, `cut_plane`, `pyramid`, `tetrahedron`, `octahedron`, `dodecahedron`, `icosahedron`, `quad_sphere`, `capsule` |
| `curve.*` | `10` | `point`, `line`, `arrow`, `arc`, `polyline`, `nurbs`, `close`, `circle`, `ellipse`, `parabola` |
| `surface.*` | `8` | `extrude`, `wave`, `revolve`, `loft`, `sweep1`, `sweep2`, `network`, `four_points` |
| `element.*` | `3` | `box`, `attributes`, `interactions` (typed `Element Features`; joint, cut and drill outlines, off by default) |
| `transform.*` | `6` | `move`, `copy`, `rotate`, `scale`, `orient3`, `delete` |
| `gumball.*` | `3` | `align`, `pivot`, `reset` |
| `array.*` | `4` | `create`, `convert`, `explode`, `copy` |
| `edit.*` | `8` | `arrowhead`, `explode`, `trim`, `extend`, `split`, `project`, `color`, `alpha` |
| `clip.*` | `4` | `add`, `flip`, `toggle`, `clear` |
| `group.*` | `1` | `add` |
| `graph.*` | `1` | `add_edge` |
| `select.*` | `11` | `all`, `by_id`, `by_name`, `small`, `lock`, `unlock`, `clear`, `mode`, `lasso`, `hide`, `show` |
| `snap.*` | `2` | `mode`, `grid` |
| `layer.*` | `10` | `panel`, `create`, `create_sublayer`, `rename`, `delete`, `duplicate`, `set_visible`, `set_locked`, `set_color`, `set_current` |
| `view.*` | `18` | `fit`, `standard`, `projection`, `display_mode`, `arctic`, `shadows`, `outline`, `lighting`, `backfaces`, `edges`, `names`, `point_size`, `edl`, `opacity`, `grid`, `section_plane`, `cplane`, `screenshot` |
| `measure.*` | `6` | `distance`, `length`, `area`, `volume`, `bounding_box`, `length_bbox` |
| `file.*` | `4` | `save`, `open`, `import`, `export_obj` |
| `text.*` | `1` | `add` |
| `doc.*` | `4` | `undo`, `redo`, `clear`, `demo_scene` |

### Phrase resolution, `CPlane`-aware token parsing, atomic dispatch, and canonical `.laika` encoding (`crates/engine/src/parse.rs:15:147`, `crates/engine/src/registry.rs:156:194`, `crates/engine/src/canonical_laika.rs:9:29`)

![Phrase alias resolution, CPlane coordinate parser, and 18-domain command registry](../screenshots/tutorials/explain-08-command-dispatch.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 15–147 of `crates/engine/src/parse.rs`. Type the full file in [Step 12 · `parse.rs`](#step-12-cratesenginesrcparsers).

```rust
--8<-- "laika_viewer/crates/engine/src/parse.rs:15:147"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 156–194 of `crates/engine/src/registry.rs`. Type the full file in [Step 10 · `registry.rs`](#step-10-cratesenginesrcregistryrs).

```rust
--8<-- "laika_viewer/crates/engine/src/registry.rs:156:194"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 9–29 of `crates/engine/src/canonical_laika.rs`. Type the full file in [Step 28 · `canonical_laika.rs`](#step-28-cratesenginesrccanonical_laikars).

```rust
--8<-- "laika_viewer/crates/engine/src/canonical_laika.rs:9:29"
```

- `run_command_line` enforces a `65,536 B` cap, rewrites `Clipping Plane` / `View` / `Edge Color` phrases, dispatches `Gumball` shorthands, and resolves `PHRASE_ALIASES` before branching between JSON `{...}` payloads and whitespace tokens.
- `positional_idx` skips optional `"vec3"` slots when a token lacks `,` or `<` (`solid.box 120 240 600` vs `solid.box 0,0,100 120 240 600`) and skips optional `"f64"`, `"bool"`, and `clip.add` `"mode"` slots on type mismatch; `"rest"` joins the unparsed tail verbatim (`Select By Name Timber Beam`), `"points"` collects coordinates up to `key=value`, and required `"vec3"` accepts either `CPlane` coordinates (`x,y,z`, `@dx,dy,dz`, `r<deg`) or three consecutive scalars `dx dy dz`.
- `run_by_id` validates `CommandId::parse(id)` and wraps `mutates_doc == true` handlers inside `doc.run_atomic`, while `save_canonical_laika` sorts `laika_proto::Mesh` `HashMap<u64, _>` wire fields (`vertices`, `faces`, `triangulation`) by ascending `u64` key so separate processes emit byte-identical `.laika` and `.session` archives.

### 3D NURBS surfacing: `align_and_loft`, 4D homogeneous `sweep1`, and bipartite `network_surface` (`crates/engine/src/surfacing_ext.rs:30:139`, `168:232`)

![3D NURBS surfacing constructions: align_and_loft seam alignment, sweep1 perpendicular frames, and bipartite network_surface](../screenshots/tutorials/explain-08-commands.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 30–139 of `crates/engine/src/surfacing_ext.rs`. Type the full file in [Step 15 · `surfacing_ext.rs`](#step-15-cratesenginesrcsurfacing_extrs).

```rust
--8<-- "laika_viewer/crates/engine/src/surfacing_ext.rs:30:139"
```

- `align_and_loft` flips closed loops whose 32-sample Newell `loop_normal` opposes the previous loop (`a · b < 0`), shifts seams via `change_closed_curve_seam(cur.closest_parameter(&prev.point_at_start()))`, and reverses open curves when `‖s1 - e0‖ + ‖e1 - s0‖ < ‖s1 - s0‖ + ‖e1 - e0‖`.
- `sweep1` pulls each profile into `rail.perpendicular_plane_at(t, false)` via `Xform::world_to_frame`, homogenizes multi-profile knot vectors through a degree-1 loft plus `iso_curve(0, v)`, interpolates 4D control points `(wx, wy, wz, w)` in `blend_curves`, and maps sections back with `Xform::to_frame`.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 168–232 of `crates/engine/src/surfacing_ext.rs`. Type the full file in [Step 15 · `surfacing_ext.rs`](#step-15-cratesenginesrcsurfacing_extrs).

```rust
--8<-- "laika_viewer/crates/engine/src/surfacing_ext.rs:168:232"
```

`network_surface` (`4..=32` curves) tries a 4-edge Coons patch (`Primitives::create_edge`) first when `input.len() == 4`, then records pairwise intersections within `tol = 1e-3 * pts_diag` via `closest_parameters_curve`. Depth-first 2-coloring partitions `side[i]` into `U` and `V` families, rejects same-family crossings or missing `(U, V)` intersections, sorts `U` curves along `vs[0]`, and calls `align_and_loft`.

### Cube-sphere seam welding with a `3×3×3` spatial hash (`crates/engine/src/commands_solids_ext.rs:205:247`)

![Cube-sphere projection with 3×3×3 spatial-hash seam welding and parametric joinery Element features](../screenshots/tutorials/explain-08-solids-weld.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 205–247 of `crates/engine/src/commands_solids_ext.rs`. Type the full file in [Step 13 · `commands_solids_ext.rs`](#step-13-cratesenginesrccommands_solids_extrs).

```rust
--8<-- "laika_viewer/crates/engine/src/commands_solids_ext.rs:205:247"
```

`solid.quad_sphere` subdivides six projected cube patches into `6 × sub × sub` quads (`384` quads at default `sub = 8`) whose shared seam vertices differ by `1e-15` rounding. `weld_pt` sets `step = max(size * 1e-9, 1e-12)`, hashes `key = round(p[i] / step)`, and probes all `27` neighbor cells (`dx, dy, dz in -1..=1`) to merge seam points within Euclidean distance `≤ step`.

### 3-landmark rigid `orient3` and local-frame topological `edit.split` (`crates/engine/src/commands_edit_ext.rs:75:108`, `crates/engine/src/commands_split_ext.rs:86:147`)

![3-point rigid frame alignment (transform.orient3) and 3-mode plane/curve splitting and trimming](../screenshots/tutorials/explain-08-orient-split.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 75–108 of `crates/engine/src/commands_edit_ext.rs`. Type the full file in [Step 17 · `commands_edit_ext.rs`](#step-17-cratesenginesrccommands_edit_extrs).

```rust
--8<-- "laika_viewer/crates/engine/src/commands_edit_ext.rs:75:108"
```

`cmd_transform_orient3` builds right-handed orthonormal frames `ux = unit(p1 - p0)`, `uz = unit((p1 - p0) × (p2 - p0))`, `uy = uz × ux` from `(s0, s1, s2)` and `(t0, t1, t2)` via `frame_axes`, rejecting collinear triples. Left-multiplying `Xform::frame_to_world(dst) * Xform::world_to_frame(src)` aligns selected entities rigidly with zero shear or scale.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 86–147 of `crates/engine/src/commands_split_ext.rs`. Type the full file in [Step 19 · `commands_split_ext.rs`](#step-19-cratesenginesrccommands_split_extrs).

```rust
--8<-- "laika_viewer/crates/engine/src/commands_split_ext.rs:86:147"
```

`split_by_cutters` promotes each cutter to a world `NurbsCurve`, multiplies it by `inv = place.inverse()` into the target's local frame, and invokes `laika_rs::split` across `Line`, `Polyline`, `NurbsCurve`, `NurbsSurface`, or `BRep` sub-face `active_sub_id`. `replace_with_parts` re-attaches `place` and `rec.layer` to every resulting piece.

### `8×8` Gauss–Legendre surface-area quadrature and signed fan areas (`crates/engine/src/commands_measure_ext.rs:183:246`)

![8×8 Gauss-Legendre knot-span surface area quadrature and determinant-scaled world volume](../screenshots/tutorials/explain-08-gauss-area.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 183–246 of `crates/engine/src/commands_measure_ext.rs`. Type the full file in [Step 21 · `commands_measure_ext.rs`](#step-21-cratesenginesrccommands_measure_extrs).

```rust
--8<-- "laika_viewer/crates/engine/src/commands_measure_ext.rs:183:246"
```

`nurbs_surface_area` integrates `‖S_u(u, v) × S_v(u, v)‖` over each knot span `get_span_vector(0) × get_span_vector(1)`, mapping `GAUSS_8` nodes onto `[u0, u1] × [v0, v1]` (`64` evaluations per span, exact up to degree `15`). For polygonal `Mesh` and `BRep` faces without cached `mesh.triangulation`, `face_world_area` compares unsigned fan cross-product sum `unsigned = ∑ ‖(b - a) × (c - a)‖` against vector sum `‖summed‖`. If any fan triangle opposes `summed` (`dot < 0`, concave planar polygon), it returns `0.5 * ‖summed‖`; otherwise it returns `0.5 * unsigned`.

### Instance arrays from the command line (`crates/engine/src/commands_array.rs:181:233`)

`array.create` draws one object at a grid (`grid`, `spacing`), a translation list or a transform list; `array.convert` replaces selected identical copies by one array and `array.explode` gives the copies back; `array.copy` reads or edits one copy. `transform.move`, `transform.rotate` and `transform.scale` also move the copies selected alone (`SelectionState::copies`).

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 181–233 of `crates/engine/src/commands_array.rs`. Type the full file in [Step 33 · `commands_array.rs`](#step-33-cratesenginesrccommands_arrayrs).

```rust
--8<-- "laika_viewer/crates/engine/src/commands_array.rs:181:233"
```

- **One undo step:** every `array.*` command mutates the document, so `run_by_id` wraps it in `run_atomic`: a failed copy edit rolls back, and one `doc.undo()` reverts a whole convert.
- **Example:** `array.create {"grid":[40,20,1],"spacing":[250,130,0]}` on a selected brick draws `800` copies; `array.copy {"id":2,"index":5,"translate":[0,0,7],"color":"red"}` moves and colours copy `5` only.

## Build

### Step 1 · `crates/engine/Cargo.toml`

Declare the `L5` `laika-viewer-engine` manifest linking `model`, `geometry`, `render`, `doc`, `io`, `laika_rs`, `serde`, and `serde_json` without UI dependencies; `wgpu` and `pollster` are dev-dependencies of the overlay culling test and benchmark.

```toml
--8<-- "laika_viewer/crates/engine/Cargo.toml"
```

### Step 2 · `crates/engine/src/lib.rs`

Expose the `26` production command modules, `4` test modules, and the public `COMMANDS`, `CommandSpec`, `run_by_id`, `run_command_line`, and `save_canonical_laika` entry points.

```rust
--8<-- "laika_viewer/crates/engine/src/lib.rs"
```

### Step 3 · `crates/engine/src/spec.rs`

Define `ParamSpec`, `CommandOutput`, and `CommandSpec`, generating JSON Schema `inputSchema` objects in `CommandSpec::json_schema` for MCP tool discovery.

```rust
--8<-- "laika_viewer/crates/engine/src/spec.rs"
```

### Step 4 · `crates/engine/src/commands_solids.rs`

Implement analytical `BRep` primitives (`box`, `block_with_hole`, `cylinder`, `sphere`, `cone`, `torus`), half-space `cut_plane`, and bounded vector/scalar argument validators.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_solids.rs"
```

### Step 5 · `crates/engine/src/commands_nurbs.rs`

Implement `point`, `line`, 3-point rational `arc`, `polyline`, `circle`, `extrude`, `wave` surface, and default `360°` arc `revolve`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_nurbs.rs"
```

### Step 6 · `crates/engine/src/commands_scene.rs`

Implement notched `Element` timber beams (`cross_lap` `0.4 mm` offset outlines) and `doc.demo_scene`, `doc.undo`, `doc.redo`, and `doc.clear`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_scene.rs"
```

### Step 7 · `crates/engine/src/commands_edit.rs`

Implement pivot-centered `move`, `rotate`, clamped `scale` (`[1e-4, 1e4]`), `delete`, and selection/visibility commands (`all`, `hide`, `show`, `by_id`, `clear`, `mode`, `lasso`).

```rust
--8<-- "laika_viewer/crates/engine/src/commands_edit.rs"
```

### Step 8 · `crates/engine/src/commands_layers.rs`

Implement the `10` hierarchical layer commands for panel expansion, creation, sublayers, renaming, deletion, duplication, visibility, locking, `#RRGGBB` color sync, and activation.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_layers.rs"
```

### Step 9 · `crates/engine/src/commands_view.rs`

Implement camera presets, `Orthographic`/`Perspective` projection, display styles, horizontal `section_plane`, `cplane` axes, and `|det(M_3×3)|`-scaled `measure.volume`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_view.rs"
```

### Step 10 · `crates/engine/src/registry.rs`

Register all `118` `CommandSpec` entries in `COMMANDS`, prefix-ranked `matching_commands` autocomplete, and `mutates_doc`-gated `Document::run_atomic` dispatch in `run_by_id`.

```rust
--8<-- "laika_viewer/crates/engine/src/registry.rs"
```

### Step 11 · `crates/engine/src/aliases.rs`

Resolve multi-word CAD phrases onto `(command_id, injected_arg_prefix)` pairs via longest alphanumeric-compacted prefix matching in `resolve_command_head`.

```rust
--8<-- "laika_viewer/crates/engine/src/aliases.rs"
```

### Step 12 · `crates/engine/src/parse.rs`

Parse JSON payloads, `Section` and `Extend` shorthands, optional-slot skipping, and `CPlane` coordinate tokens in `run_command_line`.

```rust
--8<-- "laika_viewer/crates/engine/src/parse.rs"
```

### Step 13 · `crates/engine/src/commands_solids_ext.rs`

Implement `pyramid`, circumradius-calibrated Platonic solids (`Mesh` or `BRep`), `3×3×3` spatial-hash welded `quad_sphere`, and `height > 2 * radius` `capsule`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_solids_ext.rs"
```

### Step 14 · `crates/engine/src/commands_curves_ext.rs`

Implement clamped/periodic `curve.nurbs`, `curve.close`, `ellipse`, 3-point `parabola`, `arrow`, and `edit.arrowhead` (`none | start | end | both`).

```rust
--8<-- "laika_viewer/crates/engine/src/commands_curves_ext.rs"
```

### Step 15 · `crates/engine/src/surfacing_ext.rs`

Implement Newell-aligned `align_and_loft`, perpendicular-frame 4D homogeneous `sweep1`, auto-oriented `sweep2`, and Coons/bipartite-DFS `network_surface`.

```rust
--8<-- "laika_viewer/crates/engine/src/surfacing_ext.rs"
```

### Step 16 · `crates/engine/src/commands_surfaces_ext.rs`

Bind `loft`, `sweep1`, `sweep2`, `network`, `[a, d, b, c]` reordered `four_points`, and arbitrary-axis profile `revolve` commands.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_surfaces_ext.rs"
```

### Step 17 · `crates/engine/src/commands_edit_ext.rs`

Implement GUID-refreshed `transform.copy`, 3-landmark Gram–Schmidt `transform.orient3`, normalized `[t0, t1]` `edit.trim`, and parameter or arc-length `edit.extend`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_edit_ext.rs"
```

### Step 18 · `crates/engine/src/commands_explode_ext.rs`

Decompose `Polyline`, UV-trimmed `BRep`, hole-preserving `Mesh`, and `PointCloud` entities (`≤ 4,096` parts) under their parent layer and world `Xform`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_explode_ext.rs"
```

### Step 19 · `crates/engine/src/commands_split_ext.rs`

Dispatch `edit.split` across two-half `±n` plane cuts, local-frame cutter curves (including active `BRep` sub-faces), and normalized curve parameter `t`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_split_ext.rs"
```

### Step 20 · `crates/engine/src/commands_project_ext.rs`

Conjugate planar projection by `inv * project_to_plane * place` in `edit.project`, and wire `Session.tree` `group.add` and `Session.graph` `graph.add_edge`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_project_ext.rs"
```

### Step 21 · `crates/engine/src/commands_measure_ext.rs`

Compute `distance`, `bounding_box`, `length`, `length_bbox`, and `8×8` Gauss–Legendre plus signed-fan `area` in CAD millimetres and SI metres.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_measure_ext.rs"
```

### Step 22 · `crates/engine/src/commands_query_ext.rs`

Implement `select.by_name`, world-diagonal `select.small`, per-entity `lock`/`unlock`, `SNAP_*` bitmask XOR toggles in `snap.mode`, and `snap.grid`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_query_ext.rs"
```

### Step 23 · `crates/engine/src/commands_gumball.rs`

Configure `World`/`Object`/`CPlane` Gumball alignment, custom `gizmo.custom_pivot_mm` pivots, pivot resets, and `Gumball` command-line shorthands.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_gumball.rs"
```

### Step 24 · `crates/engine/src/commands_clip.rs`

Implement `clip.add` (`≤ 6` planes), `180°` world `x_axis`-rotated `clip.flip`, `clip.toggle`, `clip.clear`, and multi-word `rewrite_phrase`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_clip.rs"
```

### Step 25 · `crates/engine/src/commands_render.rs`

Switch looks with `View Default` (soft shading), `View Flat` (no shading) and `View Arctic`. Control `outline`, `lighting`, `backfaces`, `edges`, `point_size`, Eye-Dome Lighting `edl`, and per-entity face/edge `edit.color` and `edit.alpha` overrides.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_render.rs"
```

### Step 26 · `crates/engine/src/commands_file.rs`

Handle inline Base64/UTF-8 payloads, headless disk I/O via `save_canonical_laika`, offscreen PNG `view.screenshot`, and browser/UI `ui_action` intents.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_file.rs"
```

### Step 27 · `crates/engine/src/commands_text.rs`

Anchor 3D prose and OpenType MATH `TeX` equations (`≤ 2,048 B`, `6..=96 pt`) on `laika_rs::Point` entities and toggle `view.names`.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_text.rs"
```

### Step 28 · `crates/engine/src/canonical_laika.rs`

Serialize `Document` projects into deterministic `.laika` / `.session` JSON bytes by sorting `Mesh` `HashMap<u64, _>` protobuf wire maps in `save_canonical_laika`.

```rust
--8<-- "laika_viewer/crates/engine/src/canonical_laika.rs"
```

### Step 29 · `crates/engine/src/tests_modeling.rs`

Test curve grammar, `Close`, `Arrowhead`, Platonic `BRep`/`Mesh` solids, welded `Quad Sphere`, `Capsule`, NURBS surfacing, and degenerate-input rejection.

```rust
--8<-- "laika_viewer/crates/engine/src/tests_modeling.rs"
```

### Step 30 · `crates/engine/src/tests_edit_query.rs`

Test `Copy`, `Orient 3 Points`, `Explode`, `Trim`, `Extend`, three-mode `Split`, `Project`, `Group`/`Graph`, Gauss–Legendre `Area`, selection queries, locks, and snaps.

```rust
--8<-- "laika_viewer/crates/engine/src/tests_edit_query.rs"
```

### Step 31 · `crates/engine/src/tests_overlay_cull.rs`

Renders the timber floor (`assets/scenes/view_floor.pb`) and the demo vault from fitted, low and close views in five display styles, with and without a section plane, through three kept composers (overlay culling off, frustum only, frustum plus ink pyramid) and requires identical pixels. It skips when no GPU adapter is available.

```rust
--8<-- "laika_viewer/crates/engine/src/tests_overlay_cull.rs"
```

### Step 32 · `crates/engine/src/bench_overlay_cull.rs`

Times the overlay pass and the whole frame with GPU timestamps at `1920×1080` for culling off, frustum only, frustum plus pyramid and the shipped thresholds, interleaving the four composers each frame, and prints the table in [performance patterns](../performance-patterns.md) (`--ignored`; `LAIKA_BENCH_ADAPTER`, `LAIKA_BENCH_PB` and `LAIKA_BENCH_FRAMES` pick the adapter, extra scene and frame count).

```rust
--8<-- "laika_viewer/crates/engine/src/bench_overlay_cull.rs"
```

### Step 33 · `crates/engine/src/commands_array.rs`

Registers `array.create` (grid, translations or transforms), `array.convert`, `array.explode` and `array.copy` (get or set one copy's transform, colour, visibility and selection), with a test that creates, edits, explodes and converts back.

```rust
--8<-- "laika_viewer/crates/engine/src/commands_array.rs"
```

### Step 34 · `crates/engine/src/tests_scene2.rs`

Builds the timber floor and the demo vault as v1 and GPU scene v2 packets and renders four views in all six display styles, with and without a section plane and with occlusion culling on and off, requiring identical pixels. It skips when no GPU adapter is available.

```rust
--8<-- "laika_viewer/crates/engine/src/tests_scene2.rs"
```

### Step 35 · `crates/engine/src/bench_scene2_scenes.rs`

Builds the GPU scene v2 benchmark scenes (`240,000` running-bond bricks and `10⁶` one-triangle rows, each as instances of one definition, and the timber floor) and opens a timestamp-capable device on the adapter named by `LAIKA_BENCH_ADAPTER`.

```rust
--8<-- "laika_viewer/crates/engine/src/bench_scene2_scenes.rs"
```

### Step 36 · `crates/engine/src/bench_scene2.rs`

Measures v1 against GPU scene v2 at `1920×1080`: packet build and upload CPU time, full-upload bytes, resident mesh and culling-scratch bytes, the bytes one moved object uploads, and median GPU-timestamp frame times, printing the table in [performance patterns](../performance-patterns.md#gpu-scene-v2-pooled-meshes-and-cluster-culling) (`--ignored`).

```rust
--8<-- "laika_viewer/crates/engine/src/bench_scene2.rs"
```

### Step 37 · `crates/engine/src/tests_hostile.rs`

Runs every command with broken arguments and broken text, and fails if any of them panics instead of returning an `Err`.

```rust
--8<-- "laika_viewer/crates/engine/src/tests_hostile.rs"
```

## Run and observe

Lint `laika-viewer-engine`, run all `16` unit tests (plus the ignored overlay and scene v2 benchmarks) and the `lib.rs` doctest, and verify `wasm32` compilation:

```sh
cargo clippy -p laika-viewer-engine --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-engine -- --nocapture
cargo check -p laika-viewer-engine --target wasm32-unknown-unknown
```

The overlay culling test needs a GPU and the benchmark is ignored by default:

```sh
cargo xtest -p laika-viewer-engine -- overlay_culling --nocapture
LAIKA_BENCH_ADAPTER=nvidia cargo xtest -p laika-viewer-engine -- bench_overlay_culling --ignored --nocapture
cargo xtest -p laika-viewer-engine -- gpu_scene_v2 --nocapture
LAIKA_BENCH_ADAPTER=nvidia cargo test --release -p laika-viewer-engine --target x86_64-unknown-linux-gnu -- bench_gpu_scene_v2 --ignored --nocapture
```

All `118` command IDs pass `CommandId::parse`, and the modeling, surfacing, topological editing, canonical `.laika` round-trip, and Gauss–Legendre suites run headlessly.

## Predict and try

Predict two geometric measurements from `commands_measure_ext.rs` and `commands_view.rs`:

1. **NURBS cylinder lateral area:** Lofting two rational NURBS circles of radius `R = 100 mm` at `Z = 0` and `Z = 250 mm` (`Nurbs Surface Loft Straight`) yields what `measure.area` value (`2 · π · 100 · 250`), and does display mesh tolerance affect it?
2. **Scaled perforated BRep volume:** `solid.block_with_hole 200 200 100 40` has volume `4,000,000 - π × 40² × 100 ≈ 3,497,345.2 mm³` (`≈ 0.003497 m³`). Running `Scale 2` multiplies `measure.volume` by what `xform_abs_det3` factor?

```sh
cargo xtest -p laika-viewer-engine -- measure_select_lock_element_snap_and_outline_commands --nocapture
cargo xtest -p laika-viewer-engine -- surfaces_ext_loft_sweep1_sweep2_network_4pt_and_revolve --nocapture
```

- `nurbs_surface_area` evaluates `S_u × S_v` at `8×8` Gauss–Legendre points on all four quarter-circle spans, reporting `≈ 157,079.63 mm²` (`0.157080 m²`) within `< 1 mm²` independent of display tessellation.
- Uniform `2×` scaling yields `|det(M_3×3)| = 2³ = 8`, multiplying the local `BRep` volume by `8.0` (`≈ 0.027979 m³`) without rebuilding the `BRep`.

## Question and answer

**Why does `cmd_surface_four_points` reorder perimeter corners `[a, b, c, d]` into `[a, d, b, c]` before calling `NurbsSurface::create(false, false, 1, 1, 2, 2, &pts)`?**

??? tip "Answer"
    Passing counter-clockwise perimeter corners `[a, b, c, d]` into row-major `[P(0,0), P(0,1), P(1,0), P(1,1)]` sets `P_10 = c` and `P_11 = d`, crossing the `u = 1` edge into a self-intersecting bowtie; `[a, d, b, c]` aligns `a -> b` along `u` and `a -> d` along `v`.

## Validation

`laika-viewer-engine` compiles warning-free on `x86_64` and `wasm32-unknown-unknown`, validates all `118` dotted command IDs and JSON schemas across `19` domains, and passes all `16` unit tests plus its doctest without UI dependencies (`L5`). `edit.explode` decomposes `Polyline`, multi-face `BRep`, multi-face `Mesh`, and `PointCloud` (`≤ 4,096` parts) while preserving `Element` assemblies as atomic structural units, and pathless interactive file/screenshot commands return `ui_action` intents handled in [Tutorial 9](tutorial-nine-ui.md) and [Tutorial 13](tutorial-twelve-web.md).

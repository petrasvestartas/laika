# Tutorial 3 · Octahedral normals, f64 rebasing and analytic NURBS/BRep extraction

## Goal

Create the `L1` `laika-viewer-mesh` crate (`octahedral`, `layout`, `rebase`, `curves`, `brep_ext`, `nurbs_ext`, `mesh_ext`, and `extract`) packing `Pod` GPU records, encoding unit normals into `32` bits, rebasing `f64` world translations around the camera, and extracting `laika_rs` `BRep` solids and open shells, rational `NurbsSurface`/`NurbsCurve` patches, boundary-only doubly-curved `Mesh` vaults, and Potree world-spaced `PointCloud` splats with zero spurious inner seams.

![Trimmed BRep block-with-hole, analytic BRep torus, and rational NURBS spiral rail extracted with oct32 normals and oct16x2 edge facing](../screenshots/tutorials/t03.png)

> **Preview note:** The render above previews this crate's trimmed BRep and NURBS tessellation inside the finished viewer; you generate your first headless GPU PNG in [Tutorial 5](tutorial-five-picking.md) and open the live interactive 3D window in [Tutorial 9](tutorial-nine-ui.md).

## How it works

Calling a naive welded polygonizer on CAD models blurs `90°` box corners into `45°` Gouraud pillows, draws ugly vertical periodic seam lines down cylinders, litters curved architectural vaults with internal quad diagonals, and bloats point clouds when dense trims or millions of scan points arrive. Instead, `laika-viewer-mesh` orchestrates adaptive bounded tessellation, a **3-regime edge & boundary extractor**, and `session_viewer` Potree world-spacing:

- **Adaptive bounded `BRep` tessellation (`brep_ext.rs`):** `bounded_face_meshes` tessellates each topological face independently at `BREP_QUALITY = (5.0°, 0.001)` under `limits.brep_vertex_budget` (`250,000`), cascades through `BREP_FALLBACK_QUALITIES = [(15.0°, 0.004), (30.0°, 0.01)]` when dense boolean trim curves exceed that budget, and permits one final bounded attempt at `(30.0°, 0.01)` with `BREP_LAST_BUDGET_FACTOR = 32` (`8,000,000` evaluations—for curved Delorme roof boards cut by dozens of mortises) before returning `Err(ErrorKind::OutOfBounds)`. Within each face, `push_brep` evaluates exact analytic derivatives via `brep.normal_at(fi, u, v)` oriented against the face's geometric triangle normal—preventing normal bleeding across sharp edges while keeping curved faces silky smooth.
- **3-Regime Edge & Boundary Extraction + Uniform `1.5 px` CAD Pen (`curves.rs`, `brep_ext.rs`, `nurbs_ext.rs`, `mesh_ext.rs`, `extract.rs`):**
  1. *Closed CAD Solids & Unwelded Timber Polyhedra (`BRep::is_solid()`, `Mesh::is_closed()`, or watertight polygon-edge manifolds `ns.len() == 2`):* Emits sharp topological/dihedral creases where `n0 · n1 < cos(25°) = 0.9063078` (`CREASE_COS`), orients unwelded polyhedra via divergence-theorem `mesh.volume()`, packs outward face normals `(n0, n1)` into `StrokeSegment.facing_oct` (`oct16×2`) for back-facing hidden-line culling, and suppresses periodic self-seams (`adj[0].index == adj[1].index` on `srf.is_closed(0 | 1)`).
  2. *Open Multi-Face `BRep` Shells (`brep_ext.rs`):* `is_smooth_seam` walks each shared topological edge's 2D trim `pcurve` (`brep.pcurve_index` -> `m_curves_2d`) and evaluates exact `brep.normal_at(fi, u, v)` on both faces at `t ∈ {0.25, 0.50, 0.75}`, suppressing internal tangent `G1` patch seams (`dot(na, nb) > CREASE_COS` at all three quartiles) while drawing crisp naked outer and hole boundaries (`NO_FACING`).
  3. *Freeform `NurbsSurface`, Doubly-Curved Vault `Mesh` Shells & Uniform `1.5 px` Ink (`nurbs_ext.rs`, `mesh_ext.rs`, `curves.rs`):* `nurbs_ext.rs` suppresses periodic UV borders (`srf.is_closed(border / 2)`) and opposite-border (`border ^ 1`) smooth tangent seams (`dist_sq <= (10^-4 * diag)^2` and `dot(na, nb) > CREASE_COS`). `mesh_ext.rs` walks authored polygon rings (`mesh.face` + `mesh.face_holes`, zero quad/N-gon triangulation diagonals!), activates smooth vertex normals on open curved shells (`shared_smooth * 2 > shared_total`), and suppresses `< 25°` smooth facets while **preserving genuine `>= 25°` sharp board/plate creases** so touching timber planks never lose their perimeter seams. Across every primitive (`Line`, `Polyline`, `NurbsCurve`, `NurbsSurface`, `BRep`, `Mesh`, and `Element.features`), `curve_pen_px` standardizes default lineweight (`width <= 1.0`) to a **uniform `1.5 px` CAD pen**, and `resolve_stroke_color` maps default `"black"` strokes directly to dark `edge_rgba` without pale layer wash-out.
- **`session_viewer` Potree / `PointCloud` World-Spacing (`curves.rs`):** `push_point_cloud` takes the contiguous octree prefix `0..cap` (`step = 1`) whenever `cloud.has_lod() && n > cap` to preserve Potree coarse-to-fine hierarchy order, estimates surface-density spacing `spacing_mm = sqrt((e0 * e1) / drawn)` from the 2 longest AABB extents (`resident.rs` rule), and stores `-spacing_mm` as a **negative** `MarkerDot.radius_px`—distinguishing world-spaced Potree splats from positive-pixel CAD `Point` markers (`+4..16 px`) without enlarging the `32 B` `MarkerDot` record. Unlit cloud splats use `normal_oct = 0x8000_8001` (remapping degenerate `[0, 0, 0]` cloud normals so they never collide with CAD `Point`'s `NO_NORMAL = 0x8000_8000`), while `sub_id: cloud.point_id(i)` preserves source point indices across octree reordering.

![Cigolle oct32 octahedral normal codec, f64 camera-anchor rebasing, and native laika_rs NURBS/BRep evaluators](../screenshots/tutorials/explain-03-mesh.png)

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md). Owns **10 files** in `crates/mesh/` (every file `<= 280` lines):

1. `crates/mesh/Cargo.toml`
2. `crates/mesh/src/lib.rs`
3. `crates/mesh/src/octahedral.rs`
4. `crates/mesh/src/layout.rs`
5. `crates/mesh/src/rebase.rs`
6. `crates/mesh/src/curves.rs`
7. `crates/mesh/src/brep_ext.rs`
8. `crates/mesh/src/nurbs_ext.rs`
9. `crates/mesh/src/mesh_ext.rs`
10. `crates/mesh/src/extract.rs`

### Append-only checkpoint slice (`Stage 03`)

Append `bytemuck` and `laika-viewer-mesh` to root `Cargo.toml` and append `pub use laika_viewer_mesh as mesh;` to `src/lib.rs`:

```toml
# Append to [workspace].members in Cargo.toml:
    "crates/mesh",

# Append to [workspace.dependencies]:
laika-viewer-mesh = { path = "crates/mesh" }
bytemuck = { version = "1.20", features = ["derive"] }

# Append to [dependencies]:
laika-viewer-mesh.workspace = true
```

```rust
// Append to src/lib.rs:
pub use laika_viewer_mesh as mesh;
```

## Core code walkthrough

### Cigolle `oct32` & `oct16×2` octahedral normal codecs (`crates/mesh/src/octahedral.rs:10:51`)

```rust
--8<-- "laika_viewer/crates/mesh/src/octahedral.rs:10:51"
```

Projecting `(nx, ny, nz)` onto `|x| + |y| + |z| = 1` and unfolding `z < 0` across the diagonals maps the unit sphere onto `[-1, 1]^2`: `oct32_encode` quantizes vertex normals to two `i16` snorms (`< 0.014°` max error), while `pack_facing_oct16(n0, n1)` packs *two* adjacent face normals into a single `u32` (`4 × i8`) on every solid `StrokeSegment`.

### Adaptive bounded `BRep` tessellation (`crates/mesh/src/brep_ext.rs:16:53`)

```rust
--8<-- "laika_viewer/crates/mesh/src/brep_ext.rs:16:53"
```

`bounded_face_meshes` never calls an unbounded NURBS trimmer: it tries `BREP_QUALITY = (5.0°, 0.001)` under `limits.brep_vertex_budget` (`250,000`), cascades through `BREP_FALLBACK_QUALITIES` (`15°`, `30°`), and grants one final bounded `32×` budget (`BREP_LAST_BUDGET_FACTOR`) for curved timber boards perforated by dozens of mortises before returning `Err(OutOfBounds)`.

### `pcurve` analytic `G1` seam suppression on open & solid `BRep`s (`crates/mesh/src/brep_ext.rs:201:254`)

```rust
--8<-- "laika_viewer/crates/mesh/src/brep_ext.rs:201:254"
```

`is_smooth_seam` and `edge_face_nrm` resolve each shared edge's 2D parameter-space `pcurve` (`brep.pcurve_index` -> `m_curves_2d`) and evaluate exact `brep.normal_at(fi, uv[0], uv[1])` at `t ∈ {0.25, 0.50, 0.75}`, suppressing internal `G1`-tangent patch seams (`dot(na, nb) > CREASE_COS`) without losing genuine creases or naked outer/hole borders.

### Potree LOD prefix & negative world-spacing `PointCloud` splats (`crates/mesh/src/curves.rs:145:213`)

```rust
--8<-- "laika_viewer/crates/mesh/src/curves.rs:145:213"
```

When `cloud.has_lod() && n > cap`, `push_point_cloud` streams the contiguous octree prefix `0..cap` (`step = 1`) to preserve Potree coarse-to-fine hierarchy order and stores original source indices via `sub_id: cloud.point_id(i)`. From the two longest AABB extents `(e0, e1)` (`resident.rs` surface-density rule), it computes `spacing_mm = sqrt((e0 * e1) / drawn)` and writes **negative** `MarkerDot.radius_px = -spacing_mm` alongside unlit sentinel `0x8000_8001` (remapping degenerate `[0, 0, 0]` cloud normals via `enc ^ u32::from(enc == NO_NORMAL)` so `0x8000_8000` remains exclusive to positive-pixel CAD `Point` markers—zero extra bytes on the `32 B` `MarkerDot` struct!).

## Build

### Step 1 · `crates/mesh/Cargo.toml`

- **What you're building:** Manifest for `L1` `laika-viewer-mesh` depending only on `laika-viewer-model`, `laika_rs`, and `bytemuck`.
- **Key invariant:** Zero dependency on `wgpu` or `laika-viewer-geometry`—GPU vertex layouts remain pure `bytemuck::Pod` structs testable on any CPU.
- **Watch out for:** Enable `bytemuck = { workspace = true }` (`derive` feature) so `#[derive(Pod, Zeroable)]` verifies padding-free struct layouts at compile time.

```toml
--8<-- "laika_viewer/crates/mesh/Cargo.toml"
```

### Step 2 · `crates/mesh/src/lib.rs`

- **What you're building:** Public exports for `DisplayBatch`, `ExtractLimits`, `extract_geometry`, `Pod` layouts, `oct32`/`oct16` codecs, and `AnchorRebase`.
- **Key invariant:** Exporting `NO_FACING` (`0x8080_8080`) and `NO_NORMAL` (`0x8000_8000`) gives shaders unambiguous sentinel bit-patterns for free curves and unlit points.
- **Watch out for:** Keep `brep_ext`, `nurbs_ext`, `mesh_ext`, and `curves` focused under `280` lines each behind the single `extract_geometry` entry point.

```rust
--8<-- "laika_viewer/crates/mesh/src/lib.rs"
```

### Step 3 · `crates/mesh/src/octahedral.rs`

- **What you're building:** `oct32_encode`, `oct32_decode`, `oct16_encode`, and `pack_facing_oct16`.
- **Key invariant:** `NO_FACING = 0x8080_8080` (`qx = -128, qy = -128` in both halves) can never collide with valid `[-127, 127]` `oct16` encodings.
- **Watch out for:** Fold negative-`Z` components simultaneously using the original `(x, y)` signs before updating `x` and `y`.

```rust
--8<-- "laika_viewer/crates/mesh/src/octahedral.rs"
```

### Step 4 · `crates/mesh/src/layout.rs`

- **What you're building:** Exact `#[repr(C)]` `Pod` GPU records (`GpuVertex` `24 B`, `InstanceRow` `112 B`, `StrokeSegment` `48 B`, `MarkerDot` `32 B`) plus per-instance bitflags (`FLAG_SELECTED`, `FLAG_HIDDEN`, `FLAG_CLOSED_SOLID`, `FLAG_POINT_CLOUD = 1 << 10`, and `FLAG_NODE_COLOR = 1 << 11` for inherited `TreeNode` sRGB materials).
- **Key invariant:** Compile-time `const _: () = assert!(size_of::<...>() == ...)` assertions guarantee Rust VBO/SSBO strides never drift from WGSL `@location` offsets.
- **Watch out for:** `StrokeSegment.facing_oct` sits at `@location(7)` (`offset 44`), completing the `16`-byte-aligned `48 B` instance record, while `MarkerDot.radius_px` encodes positive screen pixels for CAD `Point`s and negative world-millimetre spacing (`-spacing_mm`) for Potree `PointCloud`s.

```rust
--8<-- "laika_viewer/crates/mesh/src/layout.rs"
```

### Step 5 · `crates/mesh/src/rebase.rs`

- **What you're building:** `split_world_xform` and `AnchorRebase` (`50,000 mm` re-anchoring threshold).
- **Key invariant:** Subtracting `anchor_mm` from `world_translations_mm` in `f64` before casting to `f32` preserves sub-micrometre relative accuracy even at `10 km` UTM/survey coordinates.
- **Watch out for:** `laika_rs::Xform` stores its `4×4` matrix column-major (`m[12..15]` is `[tx, ty, tz]`); zero those slots in the `f32` `InstanceRow.model` matrix so translation isn't applied twice!

```rust
--8<-- "laika_viewer/crates/mesh/src/rebase.rs"
```

### Step 6 · `crates/mesh/src/curves.rs`

- **What you're building:** Extraction of `Point`, `Line`, `Polyline`, rational `NurbsCurve`, Potree world-spaced `PointCloud` (`push_point_cloud`), stroke colour inheritance, and `ElementFeature` Newell polygon facing.
- **Key invariant:** `push_point_cloud` preserves Potree octree order via contiguous `0..cap` prefix slicing, writes negative `radius_px = -spacing_mm` (`sqrt((e0 * e1) / drawn)`), separates `0x8000_8001` unlit cloud splats from `NO_NORMAL` (`0x8000_8000`) CAD `Point`s, and maps `sub_id: cloud.point_id(i)`; meanwhile `Arrowhead::{START, END, BOTH}` sets `STROKE_ARROWHEAD` for `12 px` SDF vector arrows.
- **Watch out for:** `feature_outline_facing` packs the Newell loop normal `(u, u)` into `oct16×2` so timber joinery pockets on the back face of a beam cull cleanly in opaque views.

```rust
--8<-- "laika_viewer/crates/mesh/src/curves.rs"
```

### Step 7 · `crates/mesh/src/brep_ext.rs`

- **What you're building:** Native `laika_rs::BRep` face & topological edge extractor (`bounded_face_meshes`, `push_brep`, `is_smooth_seam`, `edge_face_nrm`).
- **Key invariant:** Cascades through `BREP_QUALITY` and `BREP_FALLBACK_QUALITIES` (`BREP_LAST_BUDGET_FACTOR = 32`), suppresses both periodic self-seams (`adj[0].index == adj[1].index` on `srf.is_closed`) and internal `G1` tangent seams (`is_smooth_seam` via `pcurve` UV normals `dot(na, nb) > CREASE_COS` on closed solids and open shells), and packs `(na, nb)` into `facing_oct` on closed-solid sharp creases.
- **Watch out for:** Evaluating exact `brep.normal_at(fi, uv[0], uv[1])` along each edge's 2D `pcurve` avoids mesh-vertex discretization jitter that would otherwise leave intermittent inner seam dashes on curved BRep shells.

```rust
--8<-- "laika_viewer/crates/mesh/src/brep_ext.rs"
```

### Step 8 · `crates/mesh/src/nurbs_ext.rs`

- **What you're building:** Knot-span adaptive `laika_rs::NurbsSurface` (`push_nurbs_surface`) and rational `NurbsCurve` (`sample_nurbs_curve`) evaluators.
- **Key invariant:** `build_surface_params` walks `srf.get_span_vector(dir)` and probes `srf.iso_curve` curvature, while `push_nurbs_surface` suppresses both periodic borders (`srf.is_closed`) and opposite-border (`border ^ 1`) smooth tangent seams (`dot(na, nb) > CREASE_COS`), emitting strokes strictly along naked outer borders.
- **Watch out for:** Dehomogenize `4D` rational CVs (`cv / w`) when estimating chord turning angles on rational circular/elliptical NURBS arcs!

```rust
--8<-- "laika_viewer/crates/mesh/src/nurbs_ext.rs"
```

### Step 9 · `crates/mesh/src/mesh_ext.rs`

- **What you're building:** Polygonal `laika_rs::Mesh` extractor with polygon-ring topology (`collect_polygon_edges`), unwelded watertight polyhedron detection (`ns.len() == 2` + `mesh.volume()` orientation), `25°` (`CREASE_COS = 0.9063078`) sharp CAD creases, and smooth-shaded doubly-curved open vault shells (`push_mesh`).
- **Key invariant:** Walking `mesh.face` + `mesh.face_holes` never emits internal quad/N-gon triangulation diagonals; welded and unwelded closed timber polyhedra pack `(n0, n1)` into `facing_oct` on `>= 25°` creases, while doubly-curved open shells (`shared_smooth * 2 > shared_total`) shade smoothly and suppress `< 25°` interior facets without losing real `>= 25°` board edges.
- **Watch out for:** Canonicalize quantized undirected edge keys `qa <= qb` (`0.01 mm` grid) so unwelded per-face Wood polyhedra pair their adjacent face normals deterministically.

```rust
--8<-- "laika_viewer/crates/mesh/src/mesh_ext.rs"
```

### Step 10 · `crates/mesh/src/extract.rs`

- **What you're building:** Top-level `extract_geometry` dispatcher, `Plane`/`OBB`/`Element` joinery combiners, `Color::lightgrey()` layer inheritance, and kernel unit tests.
- **Key invariant:** `resolve_surface_color` treats `authored.name == "lightgrey"` (`laika_rs`'s default `BRep`/`Mesh` tint) as "inherit CAD `Layer` colour", so solids on `Timber` and `Steel` layers render in their true layer materials.
- **Watch out for:** Enforce `limits.max_triangles` and `limits.max_segments` before extending buffers so hostile meshes return `Err(OutOfBounds)` cleanly.

```rust
--8<-- "laika_viewer/crates/mesh/src/extract.rs"
```

## Run and observe

Compile and run all `laika-viewer-mesh` unit tests on native and `wasm32`:

```sh
cargo clippy -p laika-viewer-mesh --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-mesh
cargo check -p laika-viewer-mesh --target wasm32-unknown-unknown
```

All `7` unit tests pass—verifying `< 0.014°` `oct32` accuracy, `10 km` `AnchorRebase` precision, `12` axis-aligned sharp edges with zero normal bleed on `BRep::create_box`, periodic and open-shell `pcurve` seam suppression on `BRep::create_cylinder`, boundary-only stroke extraction on `Primitives::wave_surface` and doubly-curved oculus vault meshes, and negative world-spacing + Potree LOD `point_id` preservation on `PointCloud`.

## Predict and try

Before running the four targeted extraction filters below, predict the exact stroke counts and `MarkerDot` fields emitted by `extract_geometry`:

1. **Closed `BRep::create_box(120.0, 240.0, 600.0)`:** How many triangle indices (`indices.len()`) and sharp crease strokes (`strokes.len()`) are emitted across its `6` rectangular faces?
2. **Closed & open `BRep::create_cylinder(100.0, 300.0)`:** How many circular cap boundary loops versus vertical `Z` seam strokes appear on the closed solid and on the open 3-face shell (`m_solids.clear()`)?
3. **Perforated `6×6` doubly-curved oculus vault `Mesh` (`2×2` central hole removed -> `32` quad faces):** How many outer perimeter strokes + inner hole boundary strokes + interior quad/diagonal strokes are emitted?
4. **`10×10` planar `PointCloud` spanning `100 × 100 mm` (`100` points, zero normals `[0, 0, 0]`):** What exact `radius_px` and `normal_oct` does `push_point_cloud` write?

Run all four test filters to verify your predictions:

```sh
cargo xtest -p laika-viewer-mesh -- brep_box_extracts_twelve_triangles_and_twelve_sharp_creases_without_diagonals --nocapture
cargo xtest -p laika-viewer-mesh -- open_multi_face_brep_suppresses_smooth_seams_while_keeping_sharp_creases --nocapture
cargo xtest -p laika-viewer-mesh -- nurbs_surface_and_curved_vault_mesh_emit_only_outer_and_hole_boundaries --nocapture
cargo xtest -p laika-viewer-mesh -- point_cloud_encodes_negative_spacing_and_lod_point_ids_while_cad_point_is_positive --nocapture
```

- **`BRep::create_box`:** Emits `36` indices (`12` triangles) and **exact `12` sharp strokes** (`0` face diagonals, every decoded `oct32` face normal aligned within `> 0.999` of `±X`, `±Y`, or `±Z`).
- **`BRep::create_cylinder`:** Both the closed solid and open shell emit **`2` horizontal circular cap rings** (`|p0.z - p1.z| < 1e-3`) and **`0` vertical seam strokes** because `srf.is_closed(0)` suppresses the periodic wall seam.
- **`6×6` oculus vault `Mesh`:** Because `!mesh.is_closed()` and `mesh.face.len() == 32 > 16`, `boundary_only` suppresses all interior grid edges while `collect_polygon_edges` walks quad rings without triangulation diagonals—emitting **`24` outer perimeter strokes (`4 × 6`) + `8` inner oculus hole strokes (`4 × 2`) = `32` strokes total**!
- **`10×10` `PointCloud`:** With `area = 100 × 100 = 10,000 mm^2` over `drawn = 100` points, `spacing_mm = sqrt(10,000 / 100) = 10.0 mm`, stored as **`radius_px = -10.0`** with unlit splat sentinel **`normal_oct = 0x8000_8001`** (while `cloud.build_lod(20.0, 8)` with `max_points = 25` streams the `25`-point coarse octree prefix and preserves `m.sub_id == cloud.point_id(k)`).

## Question and answer

**Why must `push_brep` tessellate each `BRep` face separately (`bounded_face_meshes`) instead of calling a welded whole-solid `brep.mesh()`?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Consider a corner vertex `(60, 120, 300)` of `BRep::create_box(120, 240, 600)` shared by the `+X`, `+Y`, and `+Z` faces. If those three faces share a single welded vertex, its normal averages to `(1, 1, 1) / sqrt(3)` (`54.7°` off every face!).

    **The answer:** Extracting per topological face keeps separate vertex records along `90°` BRep edges while evaluating exact smooth `brep.normal_at(fi, u, v)` *within* each curved face (cylinders, fillets, spheres, through-holes), giving both razor-sharp planar creases and silky curved NURBS highlights simultaneously.

## Validation

Verified via `cargo clippy -p laika-viewer-mesh -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-mesh` (`7/7` passed), `cargo check -p laika-viewer-mesh --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 03`).

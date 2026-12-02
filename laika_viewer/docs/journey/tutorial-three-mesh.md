# Tutorial 3 · Octahedral normals, f64 rebasing and analytic NURBS/BRep extraction

## Goal

Build the pure-CPU `laika-viewer-mesh` crate (`octahedral`, `layout`, `rebase`, `curves`, `brep_ext`, `nurbs_ext`, `mesh_ext`, and `extract`) defining byte-exact `Pod` GPU buffer records, Cigolle `oct32` and `oct16×2` octahedral normal codecs, `50 m`-hysteresis `f64` camera-anchor rebasing, and bounded tessellation plus sharp-crease extraction across `BRep` solids and open shells, rational `NurbsSurface`/`NurbsCurve` patches, polygonal `Mesh` vaults, timber `Element` joinery, and world-spaced `PointCloud` octrees.

![Trimmed BRep block-with-hole, analytic BRep torus, and rational NURBS spiral rail extracted with oct32 normals and oct16x2 edge facing](../screenshots/tutorials/t03.png)

## How it works

Turning exact CAD boundary representations and laser-scanned point clouds into crisp, 60 fps GPU draw calls requires solving four classic computer-graphics failure modes before a single WebGPU buffer is allocated:

1. **Compact unit-vector quantization (`octahedral.rs`):** Storing uncompressed `[f32; 3]` normals wastes `12` bytes per vertex and `24` bytes per two-face solid edge. Projecting `(nx, ny, nz)` onto the unit octahedron `‖n‖₁ = |nx| + |ny| + |nz| = 1` and unfolding the `nz < 0` hemisphere across the diagonals `|x| + |y| = 1` maps the entire unit sphere onto `[-1, 1]²` (Cigolle et al., 2014). Quantizing to `Snorm16x2` (`oct32`) reconstructs surface normals within `< 0.014°` in `4` bytes, while `Snorm8x4` (`oct16×2`) packs *both* adjacent outward face normals `(n0, n1)` of a solid crease into a single `u32` (`StrokeSegment.facing_oct`) so the vertex shader can hide back-facing edges in real time without geometry-shader expansion.
2. **Padding-free GPU record layouts and `f64` origin rebasing (`layout.rs`, `rebase.rs`):** Every triangle vertex (`GpuVertex`, `24 B`), object instance (`InstanceRow`, `112 B`), screen-extruded stroke (`StrokeSegment`, `48 B`), and point/cloud marker (`MarkerDot`, `32 B`) uses `#[repr(C)]` `bytemuck::Pod` structs verified by compile-time `size_of` assertions. To prevent `1 mm` `f32` vertex quantization at `10 km` survey coordinates, `split_world_xform` zeroes the translation column of `InstanceRow.model` while `AnchorRebase` subtracts a camera-nearby `f64` anchor (`50,000 mm` re-anchoring hysteresis) before narrowing object translations to `[f32; 4]`, keeping `f32` translation ULP `≤ 3.91 µm` (`< 6 µm`).
3. **Analytic per-face normals and spurious-seam suppression (`brep_ext.rs`, `nurbs_ext.rs`, `mesh_ext.rs`):** Welding vertices across a whole solid averages `90°` box corners into `54.7°` pillows, whereas naive triangle wireframe dumps vertical periodic seams down cylinders and diagonals across every quad. Instead:
   - `brep_ext.rs` meshes each topological `BRep` face separately under bounded quality cascades (`5°` → `15°` → `30°`), evaluates exact `brep.normal_at(fi, u, v)` flipped when a face's topological orientation reverses, skips periodic self-seams (`adj[0].index == adj[1].index` on closed surfaces), and evaluates 2D parameter-space `pcurve` normals at `t ∈ {0.25, 0.50, 0.75}` (disambiguating forward `ta` vs reversed `tb` edge orientation) to suppress internal `G1` tangent seams (`dot3(na, nb) > cos 25°`).
   - `nurbs_ext.rs` dehomogenizes `4D` rational control vertices `(x/w, y/w, z/w)` to estimate chord turning angles across knot spans and pairs opposite domain borders (`border ^ 1`) to suppress rolled periodic seams.
   - `mesh_ext.rs` walks authored polygon and hole rings (`mesh.face` + `mesh.face_holes`, zero quad diagonals!), welds unwelded polyhedron faces across a canonical `0.01 mm` grid (`qa ≤ qb`), flips inward-wound solids where `mesh.volume() < 0`, accumulates area-weighted smooth vertex normals on open curved shells (`smooth_open_shell`), and emits interior edges strictly where adjacent face normals crease by `≥ 25°` (`dot3(n0, n1) < CREASE_COS`).
4. **Curves, joinery pockets, and manifold `PointCloud` splats (`curves.rs`, `extract.rs`):** Curves standardize default widths (`≤ 1.0`) to a `1.5 px` CAD pen, reuse a single GPU end-cap SDF for `Arrowhead::START` by emitting a reversed-endpoint segment, orient `Element` joinery outlines via Newell's polygon normal so back-face pockets cull behind opaque beams, and estimate 2D manifold point-cloud spacing `spacing_mm = √((e0 · e1) / drawn)` from the two longest AABB extents—encoding `-spacing_mm` as negative `MarkerDot.radius_px` alongside `cloud.point_id(i)` LOD source indices.

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md) (notice that `laika-viewer-mesh` sits alongside `laika-viewer-geometry` at the same dependency depth, depending only on `laika-viewer-model`, `laika_rs`, and `bytemuck`—never on `geometry` or `wgpu`). This chapter owns **10 files** in `crates/mesh/`:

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

### Appending `mesh` to the root workspace

Append `"crates/mesh"`, `bytemuck` (`derive`), and `laika-viewer-mesh` to your root `Cargo.toml`, and re-export `mesh` in `src/lib.rs` (if you completed [Tutorial 2](tutorial-two-geometry.md) first, `laika_rs` is already present in `[workspace.dependencies]`):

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

### Cigolle `oct32` and `oct16×2` octahedral normal codecs (`crates/mesh/src/octahedral.rs:8:86`)

![Cigolle octahedral projection from unit sphere to [-1, 1]² square and oct32/oct16×2 bit layout](../screenshots/tutorials/explain-03-mesh.png)

```rust
--8<-- "laika_viewer/crates/mesh/src/octahedral.rs:8:86"
```

Every non-zero vector `n = [nx, ny, nz]` projects radially onto the `L₁` unit octahedron `|x| + |y| + |z| = 1` via `(ox, oy) = (nx / ‖n‖₁, ny / ‖n‖₁)` where `‖n‖₁ = |nx| + |ny| + |nz|`:

- **Forward fold (`nz < 0`):** Upper-hemisphere vectors (`nz ≥ 0`) map directly into the inscribed diamond `|ox| + |oy| ≤ 1`. Lower-hemisphere vectors (`nz < 0`) reflect across the four diamond edges `|x| + |y| = 1` into the four outer corners of `[-1, 1]²`:
  `fx = (1.0 - |oy|) · sign(ox)`,  `fy = (1.0 - |ox|) · sign(oy)`
  (with `0.0` assigned `+1.0`). Computing `(fx, fy)` into temporaries before updating `(ox, oy)` is essential because `fy` depends on the pre-fold `|ox|`.
- **Inverse fold (`oct32_decode`):** After mapping `qx, qy ∈ [-32767, +32767]` back to `(x, y) ∈ [-1, 1]²`, `z = 1.0 - |x| - |y|` is non-negative inside the upper-hemisphere diamond and negative in the outer lower-hemisphere corners. Whenever `z < 0`, subtracting `t = -z` from `|x|` and `|y|` (`x += if x >= 0 { -t } else { t }`, `y += if y >= 0 { -t } else { t }`) folds `(x, y)` back across `|x| + |y| = 1` onto the lower octahedron face, and Euclidean normalization `[x, y, z] / √(x² + y² + z²)` recovers the unit normal to `< 0.014°` worst-case angular error.
- **Collision-free `NO_NORMAL` and `NO_FACING` sentinels:** Because `oct32_encode` scales by `32,767.0` (`[-32767, +32767]`, never `-32768 = 0x8000`) and `oct16_encode` scales by `127.0` (`[-127, +127]`, never `-128 = 0x80`), `NO_NORMAL = 0x8000_8000` (unlit CAD `Point` disc) and `NO_FACING = 0x8080_8080` (free curve or open boundary edge with no solid occlusion pair) sit outside the valid code space, guarded additionally by `packed ^ 1` checks.

### Byte-exact `Pod` GPU layouts and manifold `PointCloud` spacing (`crates/mesh/src/layout.rs:25:97`, `crates/mesh/src/curves.rs:145:213`)

![Byte-accurate memory layouts of GpuVertex, StrokeSegment, MarkerDot, and InstanceRow](../screenshots/tutorials/explain-03-pod-buffers.png)

```rust
--8<-- "laika_viewer/crates/mesh/src/layout.rs:25:97"
```

`layout.rs` locks four `#[repr(C)]` `bytemuck::Pod` structs to exact `16`- or `4`-byte GPU strides via compile-time `size_of` assertions:

- **`GpuVertex` (`24 B`):** `position: [f32; 3]` (`12 B`), `normal: u32` (`oct32`, `4 B`), `color_rgba: u32` (little-endian `Unorm8x4`, `4 B`), and `object_row: u32` (`4 B`), allowing thousands of distinct CAD parts to share a single vertex/index buffer while indexing per-object state in an `InstanceRow` storage buffer.
- **`InstanceRow` (`112 B`):** Begins with `model: [f32; 16]` (`64 B`, holding upper-left `3 × 3` rotation/scale with zeroed column `3`) and `tint_rgba: [f32; 4]` (`16 B`), followed by `flags: u32` (`4 B`), `entity_slot: u32` (`4 B`, 1-based `EntityId` pick ID), `line_width_px: f32` (`4 B`), `point_size_px: f32` (`4 B`), and 16-byte-aligned `reserved: [f32; 4]` (`16 B`, default `[-1.0, 0.0, 0.0, 0.0]`, carrying per-object opacity in `reserved[0]` and shader effect overrides without recompiling geometry). Its 12 bitflags (`FLAG_SELECTED`, `FLAG_HOVERED`, `FLAG_HIDDEN`, `FLAG_WIREFRAME_ONLY`, `FLAG_CONTACT`, `FLAG_CLIPPING_PLANE`, `FLAG_CLOSED_SOLID`, `FLAG_ALPHA_OVERRIDE`, `FLAG_FACE_OVERRIDE`, `FLAG_EDGE_OVERRIDE`, `FLAG_POINT_CLOUD`, `FLAG_NODE_COLOR`) drive selection, visibility culling, watertight section caps, display overrides, point-cloud EDL shading, and hierarchy-node sRGB tints directly in WGSL.
- **`StrokeSegment` (`48 B`):** Pairs `p0` + `width_px` (`16 B`), `p1` + `object_row` (`16 B`), and `color_rgba` + `head_kind` (`0` plain segment, `STROKE_ARROWHEAD = 1 << 0`, `STROKE_SURFACE_EDGE = 1 << 1`) + `sub_id` + `facing_oct` (`16 B`).
- **`MarkerDot` (`32 B`):** Packs `position` + `radius_px` (`16 B`) and `color_rgba` + `normal_oct` + `object_row` + `sub_id` (`16 B`).

```rust
--8<-- "laika_viewer/crates/mesh/src/curves.rs:145:213"
```

`push_point_cloud` populates `MarkerDot` for LiDAR and photogrammetry scans with three careful invariants:

1. **Octree LOD prefix order:** When `cloud.has_lod()` is true and `n > cap`, `laika_rs` has already ordered points from coarse octree roots down to fine leaves; taking `(end = cap, step = 1)` streams a spatially balanced coarse prefix rather than skipping octree cells, while `sub_id: cloud.point_id(i)` records each point's original pre-LOD index.
2. **2D manifold surface-density spacing (`√((e0 · e1) / drawn)`):** Scanned facades, terrain, and sculptures sample 2D surfaces rather than filling 3D volume (and a planar floor scan has `hz = 0`, which would collapse volume `e0 · e1 · e2` to zero). Sorting the AABB extents `e = [2·hx, 2·hy, 2·hz]` descending (`e[0] ≥ e[1] ≥ e[2]`) estimates surface footprint `area = e[0] · e[1]` and inter-point spacing `spacing_mm = √(area / drawn)` (with 1D collinear fallback `e[0] / drawn` and single-point fallback `20.0 mm`).
3. **Signed `radius_px` and normal sentinels:** Writing `radius_px = -spacing_mm.max(1e-4)` tells `point.wgsl` to project world-millimetre splat discs that shrink naturally with perspective depth, whereas positive `radius_px ∈ [4.0, 16.0]` renders constant-pixel CAD `Point` markers. Remapping degenerate `[0, 0, 0]` cloud normals via `enc ^ u32::from(enc == NO_NORMAL)` (`0x8000_8001` when unlit) keeps `NO_NORMAL` (`0x8000_8000`) exclusive to CAD `Point`s.

### Camera-anchored `f64` origin rebasing with `50 m` hysteresis (`crates/mesh/src/rebase.rs:13:75`)

![Naive f32 quantization at 10 km vs camera-anchored f64 origin rebasing](../screenshots/tutorials/explain-03-rebase.png)

```rust
--8<-- "laika_viewer/crates/mesh/src/rebase.rs:13:75"
```

At `10 km` (`10,000,000 mm`, binary exponent `e = 23`), casting world coordinates directly to `f32` quantizes positions to `2^(23 - 23) = 1.0 mm` steps—wiping out `0.125 mm` joinery clearances (`(10_000_000.125_f64 as f32) - (10_000_000.0_f64 as f32) == 0.0`). `split_world_xform` separates each `laika_rs::Xform` into its `f32` upper-left `3 × 3` rotation/scale matrix (zeroing column `3` at `m[12..15]` so translation is never applied twice) and its exact `[f64; 3]` `world_translation_mm`.

`AnchorRebase` then subtracts `self.anchor_mm` in `f64` before casting `[t - anchor_mm]` to `[f32; 4]`. Re-anchoring only when `!self.initialized` or camera target movement exceeds `REANCHOR_STEP_MM = 50_000.0` (`50 m`) avoids re-uploading the GPU translation buffer during local orbiting and panning, while guaranteeing that within `50,000 mm` of the camera (`2¹⁵ ≤ 50,000 < 2¹⁶`, `e ≤ 15`), `1 ULP` of `f32` translation never exceeds `2^(15 - 23) = 2⁻⁸ mm ≈ 3.91 µm` (`< 6 µm`).

### 2D `pcurve` seam disambiguation and polygon-ring crease extraction (`crates/mesh/src/brep_ext.rs:201:254`, `crates/mesh/src/mesh_ext.rs:143:171`)

![Trimmed BRep 2D pcurve quartile seam test and oct16×2 dihedral crease culling](../screenshots/tutorials/explain-03-brep-creases.png)

```rust
--8<-- "laika_viewer/crates/mesh/src/brep_ext.rs:201:254"
```

When two distinct `BRep` faces meet along topological edge `ei`, mesh-vertex approximations along curved trim boundaries can jitter by fractions of a degree and leave dashed seam artifacts. Instead, `is_smooth_seam` and `edge_face_nrm` evaluate exact analytic NURBS derivatives along each face's 2D parameter-space trimming curve (`c2 = m_curves_2d[ci]` over `[t0, t1]`):

- Because a shared 3D edge curve (`m_curves_3d`) may run either forward or backward relative to face `fi`'s 2D `pcurve` domain `[t0, t1]`, `edge_face_nrm` tests both `ta = t0 + frac · (t1 - t0)` and `tb = t1 - frac · (t1 - t0)` at each interior quartile `frac ∈ {0.25, 0.50, 0.75}`, evaluates `brep.point_at(fi, uv[0], uv[1])`, and selects whichever parameter maps closer in 3D (`d_at(ta) ≤ d_at(tb)`) to the 3D edge point `mid`.
- It then evaluates `brep.normal_at(fi, uv[0], uv[1])` and aligns its sign with the face's outward-oriented mesh sample `ref_n` (`dot3(an, ref_n) < 0.0`). If `dot3(na, nb) > CREASE_COS` (`cos 25° = 0.906_307_8`) at all three quartiles, `is_smooth_seam` suppresses the tangent `G1` seam; otherwise, closed solids pack `pack_facing_oct16(na, nb)` into `facing_oct` (`NO_FACING` on open shells and naked trim loops).

```rust
--8<-- "laika_viewer/crates/mesh/src/mesh_ext.rs:143:171"
```

Polygonal `Mesh` extraction in `mesh_ext.rs` applies the exact same `25°` dihedral threshold without ever emitting internal quad or N-gon triangulation diagonals: `collect_polygon_edges` walks authored `mesh.face` and `mesh.face_holes` rings, welding unwelded per-face polyhedra via canonical `0.01 mm`-quantized edge keys (`(v * 100.0).round() as i64`, ordered `qa ≤ qb`). Note the clean separation of responsibilities: `smooth_open_shell` (`!closed && mesh.face.len() > 16 && shared_smooth * 2 > shared_total && color_mode != FACECOLORS`) controls **vertex normal shading**—accumulating area-weighted smooth normals across open curved vaults—whereas **edge stroke emission** always tests `normals.as_slice()`: `[ _boundary ]` (`1` face) emits naked outer/hole borders (`NO_FACING`), while `[n0, n1, ..]` emits interior creases strictly when `dot3(*n0, *n1) < CREASE_COS` (packing `pack_facing_oct16(*n0, *n1)` on closed solids). Smooth vaults therefore emit zero interior grid edges while still preserving any genuine `≥ 25°` sharp folds!

## Build

### Step 1 · `crates/mesh/Cargo.toml`

`crates/mesh/Cargo.toml` declares `laika-viewer-mesh` with `laika-viewer-model`, `laika_rs`, and `bytemuck` (`derive`) as its sole dependencies—keeping tessellation and GPU buffer layout generation 100% testable on the CPU without `wgpu`.

```toml
--8<-- "laika_viewer/crates/mesh/Cargo.toml"
```

### Step 2 · `crates/mesh/src/lib.rs`

`lib.rs` wires the eight `mesh` submodules and re-exports `extract_geometry`, `DisplayBatch`, `ExtractLimits`, all four `Pod` layouts and `FLAG_*`/`STROKE_*` constants, `oct32`/`oct16` codecs plus `NO_NORMAL`/`NO_FACING`, and `AnchorRebase`.

```rust
--8<-- "laika_viewer/crates/mesh/src/lib.rs"
```

### Step 3 · `crates/mesh/src/octahedral.rs`

`octahedral.rs` implements `oct32_encode` and `oct32_decode` (`Snorm16x2`, `< 0.014°` peak error across the unit sphere, reserving `NO_NORMAL = 0x8000_8000` for unlit CAD points) alongside `oct16_encode` and `pack_facing_oct16` (`Snorm8x4`, reserving `NO_FACING = 0x8080_8080` for free curves and open borders).

```rust
--8<-- "laika_viewer/crates/mesh/src/octahedral.rs"
```

### Step 4 · `crates/mesh/src/layout.rs`

`layout.rs` defines the padding-free `#[repr(C)]` `Pod` records—`GpuVertex` (`24 B`), `InstanceRow` (`112 B` with zero-translation `model`, `tint_rgba`, all 12 `FLAG_*` bits, 1-based `entity_slot`, width/point multipliers, and `reserved` override parameters), `StrokeSegment` (`48 B`), and `MarkerDot` (`32 B`)—backed by compile-time `size_of` checks and `pack_rgba8`.

```rust
--8<-- "laika_viewer/crates/mesh/src/layout.rs"
```

### Step 5 · `crates/mesh/src/rebase.rs`

`rebase.rs` provides `split_world_xform` (extracting column-major `[f32; 16]` rotation/scale with zeroed column `3` plus exact `[f64; 3]` millimetre translation) and `AnchorRebase` (`REANCHOR_STEP_MM = 50_000.0`), subtracting `anchor_mm` in `f64` before narrowing translations to `[f32; 4]`.

```rust
--8<-- "laika_viewer/crates/mesh/src/rebase.rs"
```

### Step 6 · `crates/mesh/src/curves.rs`

`curves.rs` extracts `Point`, `Line`, `Polyline`, `NurbsCurve`, and `PointCloud`: standardizing default `1.5 px` CAD pen widths (`curve_pen_px`) and dark `edge_rgba` ink (`resolve_stroke_color`), emitting reversed-endpoint segments so `Arrowhead::START` and `Arrowhead::BOTH` reuse the GPU end-cap arrowhead shader, computing Newell loop normals (`feature_outline_facing`) to cull back-facing joinery pockets, and encoding contiguous Potree LOD prefixes with 2D manifold spacing `radius_px = -√((e0 · e1) / drawn)` and `cloud.point_id(i)` source IDs.

```rust
--8<-- "laika_viewer/crates/mesh/src/curves.rs"
```

### Step 7 · `crates/mesh/src/brep_ext.rs`

`brep_ext.rs` tessellates each `laika_rs::BRep` face independently via `bounded_face_meshes` (`(5°, 0.001)` → `(15°, 0.004)` → `(30°, 0.01)` under `brep_vertex_budget`, with a final bounded `32×` retry for heavily perforated solids before returning `Err(OutOfBounds)`), aligns analytic `brep.normal_at(fi, u, v)` normals against reversed face orientations (`dot3(nrm, fallback) < -0.1`), skips periodic self-seams, and evaluates 2D `pcurve` quartile normals (`ta` vs `tb`) in `is_smooth_seam` and `edge_face_nrm` while gracefully truncating edge strokes at `limits.max_segments`.

```rust
--8<-- "laika_viewer/crates/mesh/src/brep_ext.rs"
```

### Step 8 · `crates/mesh/src/nurbs_ext.rs`

`nurbs_ext.rs` evaluates untrimmed rational and polynomial `NurbsSurface` and `NurbsCurve` entities directly across `get_span_vector` knot intervals: `euclid_cv` divides homogeneous `4D` control vertices `(x, y, z, w)` by weight `w` before summing chord turning angles (`curve_turning_degrees`), `build_surface_params` probes `iso_curve` curvature to choose span subdivisions while enforcing `limits.max_triangles`, and `push_nurbs_surface` suppresses both closed parametric directions (`srf.is_closed(border / 2)`) and geometrically coincident smooth opposite borders (`border ^ 1`).

```rust
--8<-- "laika_viewer/crates/mesh/src/nurbs_ext.rs"
```

### Step 9 · `crates/mesh/src/mesh_ext.rs`

`mesh_ext.rs` extracts polygonal `laika_rs::Mesh` objects: `collect_polygon_edges` walks `mesh.face` and `mesh.face_holes` rings without triangulation diagonals and welds unwelded polyhedra via `0.01 mm`-quantized canonical keys (`qa ≤ qb`); closed inward-wound meshes (`mesh.volume() < 0.0`) flip triangle winding and face normals outward; open curved shells (`smooth_open_shell`) accumulate area-weighted smooth vertex normals; and edge emission emits naked borders plus `≥ 25°` (`dot3(n0, n1) < CREASE_COS`) creases with `oct16×2` solid facing.

```rust
--8<-- "laika_viewer/crates/mesh/src/mesh_ext.rs"
```

### Step 10 · `crates/mesh/src/extract.rs`

`extract.rs` provides `ExtractLimits`, `DisplayBatch` (initialized with `AABB::empty()` so capped/empty entities never pull scene bounds to the origin), `resolve_surface_color` (inheriting CAD `Layer` colours when an entity carries `"lightgrey"` or `a ≤ 0`), and the top-level `extract_geometry` dispatcher—including `Element` body + crimson `[0.76, 0.18, 0.16, 1.0]` Newell-oriented feature outlines, `Plane` frames (appending a normal `Arrowhead::END` vector when named `"Clipping Plane"` or `"clipping_plane"`), and 12-edge `OBB` wireframes.

```rust
--8<-- "laika_viewer/crates/mesh/src/extract.rs"
```

## Run and observe

Lint, execute all native unit and doc tests in `laika-viewer-mesh`, and verify `wasm32-unknown-unknown` compilation:

```sh
cargo clippy -p laika-viewer-mesh --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-mesh
cargo check -p laika-viewer-mesh --target wasm32-unknown-unknown
```

All seven unit tests run across the crate: `oct32_round_trips_sphere_directions_below_two_hundredths_of_a_degree`, `rebasing_preserves_sub_millimetre_deltas_at_ten_kilometre_coordinates`, `point_cloud_encodes_negative_spacing_and_lod_point_ids_while_cad_point_is_positive`, `open_multi_face_brep_suppresses_smooth_seams_while_keeping_sharp_creases`, `nurbs_surface_and_curved_vault_mesh_emit_only_outer_and_hole_boundaries`, `brep_box_extracts_twelve_triangles_and_twelve_sharp_creases_without_diagonals`, and `brep_cylinder_and_nurbs_wave_surface_preserve_analytic_normals_and_clean_borders`.

## Predict and try

Before running the four targeted extraction filters below, predict the exact output counts and encoded fields:

1. **Closed `BRep::create_box(120.0, 240.0, 600.0)`:** Across its `6` planar faces, how many triangle indices (`indices.len()`) and sharp crease strokes (`strokes.len()`) are emitted, and how closely do its decoded `oct32` vertex normals align with `±X`, `±Y`, `±Z`?
2. **Closed vs open `BRep::create_cylinder(120.0, 300.0)`:** When `m_solids.clear()` turns the 3-face closed cylinder into an open shell, how many vertical wall seam strokes (`p0.z != p1.z`) appear?
3. **Perforated `6×6` paraboloid oculus vault `Mesh` (`z = 220 - 0.0022·(x² + y²)`, `2×2` central hole removed → `32` quad faces):** Why are its vertex normals smooth, why are zero interior quad edges or diagonals emitted, and what is the exact `strokes.len()` count?
4. **`10×10` planar `PointCloud` spanning `100 × 100 mm` (`100` points, zero normals `[0, 0, 0]`):** What exact `radius_px` and `normal_oct` values does `push_point_cloud` write into `MarkerDot`?

Run the four unit filters to check:

```sh
cargo xtest -p laika-viewer-mesh -- brep_box_extracts_twelve_triangles_and_twelve_sharp_creases_without_diagonals --nocapture
cargo xtest -p laika-viewer-mesh -- open_multi_face_brep_suppresses_smooth_seams_while_keeping_sharp_creases --nocapture
cargo xtest -p laika-viewer-mesh -- nurbs_surface_and_curved_vault_mesh_emit_only_outer_and_hole_boundaries --nocapture
cargo xtest -p laika-viewer-mesh -- point_cloud_encodes_negative_spacing_and_lod_point_ids_while_cad_point_is_positive --nocapture
```

- **`BRep::create_box`:** Emits `36` triangle indices (`12` triangles) and **exact `12` sharp strokes** (`0` face diagonals), with every decoded `oct32` face normal having `max(|nx|, |ny|, |nz|) > 0.999` because each topological face emits unshared corner vertices.
- **Open & closed `BRep::create_cylinder`:** Both emit **`0` vertical wall seam strokes** (every emitted stroke satisfies `|p0.z - p1.z| < 10⁻³` along the top and bottom circular cap rings) because `adj[0].index == adj[1].index` on `srf.is_closed(0)` suppresses the periodic wall seam while keeping the `90°` cap-to-wall rings.
- **`6×6` oculus vault `Mesh`:** Because `!closed`, `face.len() == 32 > 16`, and `shared_smooth * 2 > shared_total`, `smooth_open_shell` accumulates area-weighted smooth vertex normals. Meanwhile, `collect_polygon_edges` walks quad rings without triangulation diagonals, and every shared interior edge between adjacent paraboloid quads bends by far less than `25°` (`dot3(n0, n1) >= CREASE_COS`), leaving **only** the naked single-face edges: **`24` outer perimeter strokes (`4 × 6`) + `8` inner oculus hole strokes (`4 × 2`) = `32` strokes**!
- **`10×10` planar `PointCloud`:** Sorting extents `[100.0, 100.0, 0.0]` gives `area = 100 × 100 = 10,000 mm²` over `drawn = 100`, so `spacing_mm = √(10,000 / 100) = 10.0 mm`, stored as **`radius_px = -10.0`** with unlit cloud sentinel **`normal_oct = 0x8000_8001`**.

## Question and answer

**Why does `push_brep` mesh each topological `BRep` face separately and evaluate 2D `pcurve` surface normals (`ta` vs `tb`) along shared edges instead of welding a single solid mesh and testing triangle normals?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Trace what happens at two places on a perforated block-with-hole: (1) at a `90°` corner vertex `(60, 120, 300)` shared by `+X`, `+Y`, and `+Z` planar faces, welding into a single vertex averages the normal to `(1, 1, 1) / √3`—tilted `54.7°` away from all three planes; and (2) along a curved `G1` fillet seam between two NURBS faces, independent face triangulations place vertices at slightly mismatched chordal samples whose discretized facet normals can differ across the `25°` threshold, while one face's 2D trim `pcurve` may be parameterized `t0 → t1` opposite to the shared 3D edge curve.

    **The answer:** Meshing per topological face keeps distinct vertex records along sharp `BRep` boundaries while evaluating smooth `brep.normal_at(fi, u, v)` inside curved faces (flipping `nrm` when `dot3(nrm, fallback) < -0.1` on reversed hole/bottom faces). Then, resolving each shared edge's exact `(u, v)` locus on both faces by matching `ta = t0 + frac·(t1 - t0)` vs `tb = t1 - frac·(t1 - t0)` against the 3D edge curve evaluates true analytic surface normals at `frac ∈ {0.25, 0.50, 0.75}`, eliminating false facet seams without blurring sharp CAD creases.

## Validation

Confirm before moving to [Tutorial 4](tutorial-four-render.md) that:

- `crates/mesh/Cargo.toml` compiles cleanly on native and `wasm32-unknown-unknown` targets while depending exclusively on `laika-viewer-model`, `laika_rs`, and `bytemuck`.
- Compile-time `Pod` size assertions (`24 B`, `112 B`, `48 B`, `32 B`), `< 0.014°` `oct32` round-trip accuracy, `50 m` `AnchorRebase` sub-millimetre precision at `10 km`, bounded `BRep` quality fallbacks, `pcurve` and `border ^ 1` seam suppression, unwelded polyhedron `0.01 mm` edge pairing, and negative `-spacing_mm` `PointCloud` splat encoding all hold under `cargo xtest -p laika-viewer-mesh`.

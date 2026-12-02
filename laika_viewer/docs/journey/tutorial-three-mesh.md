# Tutorial 3 · Octahedral normals, f64 rebasing and analytic NURBS/BRep extraction

## Goal

Build `laika-viewer-mesh` (`17` files) with byte-exact `Pod` GPU records, `oct32` and `oct16×2` normal codecs, `50 m` `AnchorRebase` translations, zero-CPU-tessellation `NurbsGpuTable` span descriptors (`order ≤ 8`) with stack `cox_de_boor_f64` fallback, zero-allocation `fast_geometry_bounds`, `BRep` and inline `EdgeEntry` `Mesh` crease extraction, and direct-slice `PointCloud` spacing.

![BRep block with hole, BRep torus, and NURBS spiral rail](../screenshots/tutorials/t03.png)

## How it works

`laika-viewer-mesh` converts `laika_rs` CAD geometry and point clouds into GPU-ready `DisplayBatch` buffers on the CPU without `wgpu`:

1. **`octahedral.rs`, `layout.rs`, `rebase.rs`:** `oct32` (`Snorm16x2`) encodes surface normals within `< 0.014°` in `4 B`, `pack_facing_oct16` packs adjacent `(n0, n1)` face normals into `StrokeSegment.facing_oct`, `Pod` layouts fix `GpuVertex` (`24 B`), `InstanceRow` (`112 B`), `StrokeSegment` (`48 B`), and `MarkerDot` (`32 B`), and `AnchorRebase` subtracts a `50 m`-hysteresis `f64` anchor (`1 ULP ≤ 3.91 µm`).
2. **`nurbs_gpu.rs`, `nurbs_spans.rs`, `nurbs_eval.rs`, `nurbs_ext.rs`:** Standalone `NurbsCurve` and `NurbsSurface` objects (`order ≤ 8`) skip CPU vertex/segment expansion entirely: `NurbsGpuTable` packs homogeneous `[wx, wy, wz, w]` control points, `[0, 1]`-normalized knots (`push_norm_knots`), and adaptive `GpuCurveSpan` (`48 B`) / `GpuSurfaceSpan` (`64 B`) descriptors mirrored by `cox_de_boor_f32`, falling back to zero-allocation stack `cox_de_boor_f64` (`order ≤ 16`) when `order > 8`.
3. **`brep_ext.rs`, `mesh_edges.rs`, `mesh_ext.rs`:** Per-face `BRep` trimming evaluates 2D `pcurve` normals via stack `eval_curve_fast` / `eval_surface_fast` (`dot3 > cos 25°`), while `mesh_edges.rs` welds polygon rings inline in `EdgeEntry` (`0` per-edge `Vec` heap allocations, `10⁻⁶ · diag` grid) to emit naked borders and `≥ 25°` creases without triangulation diagonals.
4. **`bounds_fast.rs`, `curves.rs`, `cloud_ext.rs`, `extract.rs`:** `grow_bounds_xyz` and `fast_geometry_bounds` compute tight local `AABB`s with zero `Point`/`String` allocations (`<= 65,536`-sample strided scan on `PointCloud`s and exact `f64` `local_origin_mm` rebasing above `65,536 mm`), `curves.rs` extracts `1.5 px` pens and Newell `Element` feature outlines, and `cloud_ext.rs` reads `coords()`, `colors()`, and `normals()` slices directly into `-spacing_mm` splats.

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md) (at `L1` alongside [Tutorial 2](tutorial-two-geometry.md), depending only on `laika-viewer-model`, `laika_rs`, and `bytemuck`). Owns **17 files** in `crates/mesh/`:

1. `crates/mesh/Cargo.toml`
2. `crates/mesh/src/lib.rs`
3. `crates/mesh/src/octahedral.rs`
4. `crates/mesh/src/layout.rs`
5. `crates/mesh/src/rebase.rs`
6. `crates/mesh/src/bounds_fast.rs`
7. `crates/mesh/src/nurbs_gpu.rs`
8. `crates/mesh/src/nurbs_spans.rs`
9. `crates/mesh/src/nurbs_eval.rs`
10. `crates/mesh/src/nurbs_ext.rs`
11. `crates/mesh/src/curves.rs`
12. `crates/mesh/src/cloud_ext.rs`
13. `crates/mesh/src/brep_ext.rs`
14. `crates/mesh/src/mesh_edges.rs`
15. `crates/mesh/src/mesh_ext.rs`
16. `crates/mesh/src/extract.rs`
17. `crates/mesh/src/tests_mesh.rs`

### Appending `mesh` to the root workspace

Append `"crates/mesh"`, `bytemuck` (`derive`), and `laika-viewer-mesh` to root `Cargo.toml`, and re-export `mesh` in `src/lib.rs`:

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

![Cigolle octahedral sphere-to-square projection and oct32/oct16×2 bit layout](../screenshots/tutorials/explain-03-mesh.png)

```rust
--8<-- "laika_viewer/crates/mesh/src/octahedral.rs:8:86"
```

- **Forward fold (`nz < 0`):** `(ox, oy) = (nx / ‖n‖₁, ny / ‖n‖₁)` (`‖n‖₁ = |nx| + |ny| + |nz|`) maps `nz ≥ 0` into `|ox| + |oy| ≤ 1`, while `nz < 0` reflects across `|x| + |y| = 1` via `(fx, fy) = ((1 - |oy|)·sign(ox), (1 - |ox|)·sign(oy))`.
- **Inverse fold & sentinels:** `oct32_decode` unfolds `z = 1 - |x| - |y| < 0` corners within `< 0.014°`, while `packed ^ 1` guards reserve `NO_NORMAL = 0x8000_8000` for unlit CAD `Point` discs and `NO_FACING = 0x8080_8080` for free curves and open borders.

### `Pod` GPU layouts, zero-tessellation `NurbsGpuTable`, and `cox_de_boor_f32` (`crates/mesh/src/layout.rs:25:97`, `crates/mesh/src/nurbs_gpu.rs:11:52`, `180:212`, `216:257`)

![Byte layouts of GpuVertex, StrokeSegment, MarkerDot, and InstanceRow](../screenshots/tutorials/explain-03-pod-buffers.png)

```rust
--8<-- "laika_viewer/crates/mesh/src/layout.rs:25:97"
```

```rust
--8<-- "laika_viewer/crates/mesh/src/nurbs_gpu.rs:11:52"
```

```rust
--8<-- "laika_viewer/crates/mesh/src/nurbs_gpu.rs:180:212"
```

```rust
--8<-- "laika_viewer/crates/mesh/src/nurbs_gpu.rs:216:257"
```

- **Zero CPU tessellation (`order ≤ 8`):** `push_nurbs_surface` (`nurbs_ext.rs`) and `push_nurbs_curve_gpu` (`nurbs_eval.rs`) emit `0` `GpuVertex` and `0` `StrokeSegment` records; `NurbsGpuTable` stores homogeneous `[wx, wy, wz, w]` `cvs`, `[0, 1]`-normalized `knots`, `48 B` `GpuCurveSpan`s (`prefix_segs` binary-search key), and `64 B` `GpuSurfaceSpan`s (`prefix_quads`, packed `orders = ou | (ov << 16)`).
- **Exact derivative recurrence & rational quotient rule:** `cox_de_boor_f32` evaluates basis values `b[0..ord]` and 1st derivatives `db[0..ord]` in `4` lines on the final `j == deg` pass (`term = deg * temp`), and `eval_surface_uv` differentiates `S(u, v) = s.xyz / w` via `du = (su.xyz · w - s.xyz · su.w) / w²` and `dv = (sv.xyz · w - s.xyz · sv.w) / w²` to cross `du × dv`.
- **Stack `f64` fallback (`order > 8`):** Curves and surfaces with `order > MAX_GPU_NURBS_ORDER` (`8`) fall back automatically to stack-allocated `cox_de_boor_f64` (`MAX_STACK_NURBS_ORDER = 16` in `nurbs_eval.rs`) and `push_cpu_surface_fallback` (`nurbs_spans.rs`) without per-sample `Vec` or `String` allocations.

### Direct-slice `PointCloud` splats, `fast_geometry_bounds`, and `50 m` `AnchorRebase` (`crates/mesh/src/cloud_ext.rs:10:86`, `crates/mesh/src/bounds_fast.rs:9:95`, `crates/mesh/src/rebase.rs:13:75`)

![f32 survey quantization at 10 km vs camera-anchored f64 rebasing](../screenshots/tutorials/explain-03-rebase.png)

```rust
--8<-- "laika_viewer/crates/mesh/src/cloud_ext.rs:10:86"
```

```rust
--8<-- "laika_viewer/crates/mesh/src/bounds_fast.rs:9:95"
```

```rust
--8<-- "laika_viewer/crates/mesh/src/rebase.rs:13:75"
```

- **Zero-`String` `PointCloud` slices & `O(1)` LOD bounds:** `push_point_cloud` reads contiguous `cloud.coords()`, `cloud.colors()`, and `cloud.normals()` slices directly (`sub_id = cloud.point_id(i)` on LOD prefixes) and encodes negative manifold spacing `radius_px = -√((e[0] · e[1]) / drawn)`, while `fast_geometry_bounds` reads `pc.lod_cube(0)` in `O(1)` and expands `AABB`s via in-register `grow_bounds_xyz`.
- **Split `f64` rebasing (`REANCHOR_STEP_MM = 50_000.0`):** `split_world_xform` zeroes `m[12..15]` in `[f32; 16]` and keeps exact `[f64; 3]` `world_translation_mm`, subtracting `anchor_mm` in `f64` so `f32` translations stay within `1 ULP ≤ 2⁻⁸ mm ≈ 3.91 µm` even at `10 km`.

### 2D `pcurve` seam disambiguation and inline `EdgeEntry` crease welding (`crates/mesh/src/brep_ext.rs:201:262`, `crates/mesh/src/mesh_edges.rs:11:45`, `crates/mesh/src/mesh_ext.rs:137:166`)

![Trimmed BRep 2D pcurve quartile test and oct16×2 crease culling](../screenshots/tutorials/explain-03-brep-creases.png)

```rust
--8<-- "laika_viewer/crates/mesh/src/brep_ext.rs:201:262"
```

```rust
--8<-- "laika_viewer/crates/mesh/src/mesh_edges.rs:11:45"
```

```rust
--8<-- "laika_viewer/crates/mesh/src/mesh_ext.rs:137:166"
```

- **Single-pass `O(F + E)` `BRep` seams:** `build_all_edge_faces` indexes face-wire incidences once, and `edge_face_nrm` compares forward `ta` vs reversed `tb` on `m_curves_2d[ci]` via stack `eval_curve_fast` / `eval_surface_fast` across quartiles `{0.25, 0.5, 0.75}`, suppressing `G1` seams (`dot3(na, nb) > CREASE_COS`, `cos 25° = 0.906_307_8`).
- **Zero-`Vec` inline `EdgeEntry` welding:** `collect_polygon_edges` quantizes `mesh.face` and `mesh.face_holes` rings relative to `bounds` (`inv_cell = 10⁶ / diag`, skipping `qa == qb` slivers) and accumulates `(n0, n1, count, sharp)` inline in `EdgeEntry` without heap `Vec`s per edge, sorting keys deterministically before emitting naked borders (`NO_FACING`) and `≥ 25°` creases (`pack_facing_oct16`).

## Build

### Step 1 · `crates/mesh/Cargo.toml`

Declares `laika-viewer-mesh` depending only on `laika-viewer-model`, `laika_rs`, and `bytemuck` (`derive`) under workspace lints.

```toml
--8<-- "laika_viewer/crates/mesh/Cargo.toml"
```

### Step 2 · `crates/mesh/src/lib.rs`

Wires the `16` `mesh` submodules and re-exports `extract_geometry`, `fast_geometry_bounds`, `DisplayBatch`, `NurbsGpuTable`, `Pod` layouts, `oct32`/`oct16` codecs, and `AnchorRebase`.

```rust
--8<-- "laika_viewer/crates/mesh/src/lib.rs"
```

### Step 3 · `crates/mesh/src/octahedral.rs`

Implements `oct32_encode`, `oct32_decode`, `oct16_encode`, and `pack_facing_oct16` along with the `NO_NORMAL` and `NO_FACING` sentinels.

```rust
--8<-- "laika_viewer/crates/mesh/src/octahedral.rs"
```

### Step 4 · `crates/mesh/src/layout.rs`

Defines `#[repr(C)]` `Pod` records (`GpuVertex`, `InstanceRow`, `StrokeSegment`, `MarkerDot`), `FLAG_*` and `STROKE_*` bitmasks, `size_of` assertions, and `pack_rgba8`.

```rust
--8<-- "laika_viewer/crates/mesh/src/layout.rs"
```

### Step 5 · `crates/mesh/src/rebase.rs`

Implements `split_world_xform` and `AnchorRebase` (`REANCHOR_STEP_MM = 50_000.0`) to subtract camera-nearby `f64` anchors before casting translations to `f32`.

```rust
--8<-- "laika_viewer/crates/mesh/src/rebase.rs"
```

### Step 6 · `crates/mesh/src/bounds_fast.rs`

Computes zero-tessellation, zero-allocation local `AABB`s (`fast_geometry_bounds`) across all `11` `laika_rs::Geometry` variants, reading `lod_cube(0)` in `O(1)` on octree `PointCloud`s.

```rust
--8<-- "laika_viewer/crates/mesh/src/bounds_fast.rs"
```

### Step 7 · `crates/mesh/src/nurbs_gpu.rs`

Defines `48 B` `GpuCurveSpan`, `64 B` `GpuSurfaceSpan`, `NurbsGpuTable` entity/translucency mergers, and the `cox_de_boor_f32` rational surface and curve evaluators mirrored in WGSL.

```rust
--8<-- "laika_viewer/crates/mesh/src/nurbs_gpu.rs"
```

### Step 8 · `crates/mesh/src/nurbs_spans.rs`

Plans turning-angle knot-span subdivisions (`curve_span_steps`, `surface_span_steps`), `[0, 1]` knot normalization (`push_norm_knots`), seamless border checks, and `order > 8` CPU surface fallback.

```rust
--8<-- "laika_viewer/crates/mesh/src/nurbs_spans.rs"
```

### Step 9 · `crates/mesh/src/nurbs_eval.rs`

Implements stack `cox_de_boor_f64` (`order ≤ 16`), `eval_curve_fast`, `eval_surface_fast`, `sample_nurbs_curve`, and GPU `NurbsCurve` span emission (`push_nurbs_curve_gpu`).

```rust
--8<-- "laika_viewer/crates/mesh/src/nurbs_eval.rs"
```

### Step 10 · `crates/mesh/src/nurbs_ext.rs`

Extracts `NurbsSurface` control nets, normalized knot vectors, `GpuSurfaceSpan` quads, and non-degenerate `GpuCurveSpan` outer borders into `NurbsGpuTable`.

```rust
--8<-- "laika_viewer/crates/mesh/src/nurbs_ext.rs"
```

### Step 11 · `crates/mesh/src/curves.rs`

Extracts `Point`, `Line`, `Polyline`, and `NurbsCurve` primitives with `1.5 px` pens, reversed `Arrowhead::START` caps, and Newell `ElementFeature` pocket normals.

```rust
--8<-- "laika_viewer/crates/mesh/src/curves.rs"
```

### Step 12 · `crates/mesh/src/cloud_ext.rs`

Extracts `PointCloud` splats directly from `coords()`, `colors()`, and `normals()` slices into `MarkerDot` records with negative 2D manifold spacing `radius_px`.

```rust
--8<-- "laika_viewer/crates/mesh/src/cloud_ext.rs"
```

### Step 13 · `crates/mesh/src/brep_ext.rs`

Tessellates `BRep` faces via `bounded_face_meshes` (`5°` → `15°` → `30°`), builds `O(F + E)` edge adjacency, and suppresses `pcurve` tangent and periodic seams.

```rust
--8<-- "laika_viewer/crates/mesh/src/brep_ext.rs"
```

### Step 14 · `crates/mesh/src/mesh_edges.rs`

Welds polygonal `Mesh` face and hole rings inline in `EdgeEntry` (`10⁻⁶ · diag` quantization, zero per-edge `Vec` allocations) with Newell polygon normals.

```rust
--8<-- "laika_viewer/crates/mesh/src/mesh_edges.rs"
```

### Step 15 · `crates/mesh/src/mesh_ext.rs`

Extracts polygonal `Mesh` triangles, area-weighted smooth open shells, deterministic sorted creases (`CREASE_COS`), and `oct16×2` closed-solid facing pairs.

```rust
--8<-- "laika_viewer/crates/mesh/src/mesh_ext.rs"
```

### Step 16 · `crates/mesh/src/extract.rs`

Defines `ExtractLimits`, `DisplayBatch`, layer colour inheritance, in-register `grow_bounds_xyz`, and `extract_geometry` across all `11` `laika_rs::Geometry` variants.

```rust
--8<-- "laika_viewer/crates/mesh/src/extract.rs"
```

### Step 17 · `crates/mesh/src/tests_mesh.rs`

Verifies `BRep` boxes and cylinders, zero-CPU-vertex `NurbsSurface` and `NurbsCurve` GPU span tables, perforated vault `Mesh` creases, LOD `PointCloud` spacing, and `NaN` rejection.

```rust
--8<-- "laika_viewer/crates/mesh/src/tests_mesh.rs"
```

## Run and observe

Lint, run all native unit and doc tests in `laika-viewer-mesh`, and check `wasm32-unknown-unknown`:

```sh
cargo clippy -p laika-viewer-mesh --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-mesh
cargo check -p laika-viewer-mesh --target wasm32-unknown-unknown
```

All seven unit tests across `octahedral`, `rebase`, and `tests_mesh` plus the `lib.rs` doc-test pass.

## Predict and try

Predict CPU vertex/stroke counts and GPU span counts for `Primitives::wave_surface`, `Primitives::circle`, `BRep::create_box`, and the `10×10` planar `PointCloud`, then run the filters:

```sh
cargo xtest -p laika-viewer-mesh -- brep_box_extracts_twelve_triangles_and_twelve_sharp_creases_without_diagonals --nocapture
cargo xtest -p laika-viewer-mesh -- brep_cylinder_and_nurbs_wave_surface_preserve_analytic_normals_and_clean_borders --nocapture
cargo xtest -p laika-viewer-mesh -- nurbs_surface_and_curved_vault_mesh_emit_only_outer_and_hole_boundaries --nocapture
cargo xtest -p laika-viewer-mesh -- point_cloud_encodes_negative_spacing_and_lod_point_ids_while_cad_point_is_positive --nocapture
```

- **Zero-VBO `NurbsSurface` & `NurbsCurve`:** `wave_surface` emits `0` `GpuVertex` and `0` `StrokeSegment` items (`wb.nurbs.total_surf_quads ≥ 576` + `4` border `GpuCurveSpan` chains), and `circle(120.0)` evaluates within `0.05 mm` of radius `120 mm` from `wb.nurbs.curves` alone.
- **`BRep::create_box` & `BRep::create_cylinder`:** The box emits `36` indices and `12` sharp strokes (`0` diagonals); closed and open cylinders emit `0` vertical seam strokes (`|p0.z - p1.z| < 10⁻³`).
- **`6×6` oculus vault `Mesh` & `10×10` `PointCloud`:** The vault emits `24` outer + `8` hole = `32` boundary strokes (`0` interior edges), while the `100 × 100 mm` cloud writes `radius_px = -10.0` and `normal_oct = 0x8000_8001`.

## Question and answer

**Why normalize NURBS knot vectors into `[0, 1]` per surface/curve domain in `push_norm_knots` before uploading `f32` knots to `NurbsGpuTable`?**

??? tip "Answer"
    Arbitrary CAD knot domains (such as chord-length `[10_000_000.0, 10_000_005.0]` mm) lose relative knot spacing when narrowed directly from `f64` to `f32`. Affine rescaling `k' = (k - d0) / (d1 - d0)` leaves every Cox-de Boor ratio `(t - k_i) / (k_{i+p} - k_i)` invariant while preserving full `24`-bit `f32` significand precision across `[0, 1]`.

## Validation

Confirm `crates/mesh` compiles cleanly on host and `wasm32-unknown-unknown` targets and passes `cargo xtest -p laika-viewer-mesh` before [Tutorial 4](tutorial-four-render.md).

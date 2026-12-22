# Tutorial 3 · Octahedral normals, f64 rebasing and analytic NURBS/BRep extraction

## Goal

Build `laika-viewer-mesh` (`21` files) with byte-exact `Pod` GPU records, `oct32` and `oct16×2` normal codecs, `50 m` `AnchorRebase` translations, rational `NurbsGpuTable` span descriptors (`order ≤ 8`) with stack `cox_de_boor_f64` fallback, control-hull `fast_geometry_bounds`, `BRep` and `Mesh` crease extraction, `PointCloud` splat spacing with Morton-ordered, batch-shuffled octree nodes, and a `MeshPool` that stores each tessellation once as Morton-ordered clusters of `≤ 128` triangles for GPU vertex pulling.

![BRep block with hole, BRep torus, and NURBS spiral rail](../screenshots/tutorials/t03.png)

## How it works

`laika-viewer-mesh` sits at `L1` alongside `geometry` and converts `laika_rs` CAD geometry and point clouds into GPU-ready `DisplayBatch` buffers on the CPU without `wgpu`:

1. **Compact GPU records & rebasing (`octahedral.rs`, `layout.rs`, `rebase.rs`):** `oct32` (`Snorm16x2`) encodes unit normals within `< 0.014°` in `4 B`, `pack_facing_oct16` packs adjacent `(n0, n1)` face normals into `StrokeSegment.facing_oct`, `Pod` structs fix `GpuVertex` (`24 B`), `InstanceRow` (`112 B`), `StrokeSegment` (`48 B`), and `MarkerDot` (`32 B`), and `AnchorRebase` subtracts a `50 m`-step `f64` anchor (`1 ULP ≤ 3.91 µm`).
2. **Rational NURBS span tables (`nurbs_gpu.rs`, `nurbs_spans.rs`, `nurbs_eval.rs`, `nurbs_ext.rs`):** Standalone `NurbsCurve` and `NurbsSurface` objects (`order ≤ 8`) pack homogeneous `[wx, wy, wz, w]` control points, `[0, 1]`-normalized knots (`push_norm_knots`), and adaptive `GpuCurveSpan` (`48 B`) / `GpuSurfaceSpan` (`64 B`) descriptors into `NurbsGpuTable` for vertex-shader evaluation, falling back to fixed-stack `cox_de_boor_f64` (`order ≤ 16`) when `order > 8`.
3. **Analytic seams & polygon creases (`brep_ext.rs`, `mesh_edges.rs`, `mesh_ext.rs`):** Trimmed `BRep` faces evaluate 2D `pcurve` surface normals via `eval_curve_fast` and `eval_surface_fast` to suppress smooth `G1` seams (`dot3 > cos 25°`), while `mesh_edges.rs` quantizes polygon and hole rings into `EdgeEntry` records (`10⁻⁶ · diag` grid) to emit naked borders and `≥ 25°` creases without interior triangulation diagonals.
4. **Control-hull bounds, curves & clouds (`bounds_fast.rs`, `curves.rs`, `cloud_ext.rs`, `extract.rs`):** `fast_geometry_bounds` computes local `AABB`s directly from control vertices, `BRep` topologies, and strided `PointCloud` coordinates, `curves.rs` extracts `1.5 px` pens and Newell `Element` pocket outlines, and `cloud_ext.rs` reads `coords()`, `colors()`, and `normals()` slices into `-spacing_mm` splats.
5. **Clusters & the mesh pool (`cluster.rs`, `pool.rs`):** `extract_geometry` stable-sorts every mesh's triangles along a Morton curve of their centroids (`morton_order`), `cut_clusters` cuts that sequence greedily into clusters of `≤ 128` triangles and `≤ 255` vertices, and `MeshPool::insert` stores each cluster as `16 B` `PulledVertex`es, one `u32` word per triangle (three `u8` local indices) and a `48 B` `GpuCluster` with its local box, so one mesh serves every instance of a shape.

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md) (at `L1` alongside [Tutorial 2](tutorial-two-geometry.md), depending only on `laika-viewer-model`, `laika_rs`, and `bytemuck`). Owns **21 files** in `crates/mesh/`:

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
12. `crates/mesh/src/cloud_order.rs`
13. `crates/mesh/src/cloud_ext.rs`
14. `crates/mesh/src/brep_ext.rs`
15. `crates/mesh/src/mesh_edges.rs`
16. `crates/mesh/src/mesh_ext.rs`
17. `crates/mesh/src/extract.rs`
18. `crates/mesh/src/tests_mesh.rs`
19. `crates/mesh/src/cluster.rs`
20. `crates/mesh/src/pool.rs`
21. `crates/mesh/src/tests_pool.rs`

### Appending `mesh` to the root workspace

Append `"crates/mesh"`, `bytemuck` (`derive`), and `laika-viewer-mesh` to root `Cargo.toml`, and re-export `mesh` in `src/lib.rs`:

```toml
# Append to [workspace].members in root Cargo.toml:
    "crates/mesh",

# Append to [workspace.dependencies]:
laika-viewer-mesh = { path = "crates/mesh" }
bytemuck = { version = "1.20", features = ["derive"] }

# Append to [dependencies] in root Cargo.toml:
laika-viewer-mesh.workspace = true
```

```rust
// Append to root src/lib.rs (not crates/*/src/lib.rs):
pub use laika_viewer_mesh as mesh;
```

## Core code walkthrough

Each code block below is a read-only excerpt that explains an idea. Type the full files in **Build**.

### Cigolle `oct32` and `oct16×2` octahedral normal codecs (`crates/mesh/src/octahedral.rs:7:89`)

Storing three `f32` normal components per vertex costs `12 B`, whereas projecting the unit sphere onto an octahedron `|x| + |y| + |z| = 1` and unfolding the southern hemisphere into the corners of `[-1, 1]²` packs a unit normal into `4 B` (`Snorm16x2`) with `< 0.014°` angular error. The same projection at `8`-bit resolution (`oct16`) fits both adjacent face normals of a solid crease into one `u32`.

![Cigolle octahedral sphere-to-square projection and oct32/oct16×2 bit layout](../screenshots/tutorials/explain-03-mesh.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 7–89 of `crates/mesh/src/octahedral.rs`. Type the full file in [Step 3 · `octahedral.rs`](#step-3-cratesmeshsrcoctahedralrs).

```rust
--8<-- "laika_viewer/crates/mesh/src/octahedral.rs:7:89"
```

- **Hemisphere fold (`nz < 0`):** Dividing `(nx, ny)` by `‖n‖₁ = |nx| + |ny| + |nz|` maps `nz ≥ 0` into the diamond `|ox| + |oy| ≤ 1`, while `nz < 0` reflects across `|x| + |y| = 1` via `((1 - |oy|)·sign(ox), (1 - |ox|)·sign(oy))`.
- **Reserved sentinels:** Flipping bit `0` (`packed ^ 1`) on exact collisions reserves `NO_NORMAL = 0x8000_8000` for unlit CAD `Point` markers, `OCT_NORMAL_UNLIT = 0x8000_8001` for unlit point-cloud splats, and `NO_FACING = 0x8080_8080` for free curves and open boundaries.

### `Pod` GPU layouts, `NurbsGpuTable`, and rational `cox_de_boor_f32` (`crates/mesh/src/layout.rs:25:97`, `crates/mesh/src/nurbs_gpu.rs:11:52`, `180:212`, `216:257`)

Tessellating smooth bicubic surfaces into dense CPU triangle arrays multiplies upload size and hides exact surface derivatives. For curves and surfaces up to `order ≤ 8`, `NurbsGpuTable` stores homogeneous `[wx, wy, wz, w]` control points, `[0, 1]`-normalized knot vectors, and span descriptors so the GPU evaluates positions and quotient-rule normals directly.

![Byte layouts of GpuVertex, StrokeSegment, MarkerDot, and InstanceRow](../screenshots/tutorials/explain-03-pod-buffers.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 25–97 of `crates/mesh/src/layout.rs`. Type the full file in [Step 4 · `layout.rs`](#step-4-cratesmeshsrclayoutrs).

```rust
--8<-- "laika_viewer/crates/mesh/src/layout.rs:25:97"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 11–52 of `crates/mesh/src/nurbs_gpu.rs`. Type the full file in [Step 7 · `nurbs_gpu.rs`](#step-7-cratesmeshsrcnurbs_gpurs).

```rust
--8<-- "laika_viewer/crates/mesh/src/nurbs_gpu.rs:11:52"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 180–212 of `crates/mesh/src/nurbs_gpu.rs`. Type the full file in [Step 7 · `nurbs_gpu.rs`](#step-7-cratesmeshsrcnurbs_gpurs).

```rust
--8<-- "laika_viewer/crates/mesh/src/nurbs_gpu.rs:180:212"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 216–257 of `crates/mesh/src/nurbs_gpu.rs`. Type the full file in [Step 7 · `nurbs_gpu.rs`](#step-7-cratesmeshsrcnurbs_gpurs).

```rust
--8<-- "laika_viewer/crates/mesh/src/nurbs_gpu.rs:216:257"
```

- **Span descriptors (`order ≤ 8`):** `GpuCurveSpan` (`48 B`, binary-searched by `prefix_segs`) and `GpuSurfaceSpan` (`64 B`, binary-searched by `prefix_quads` with `orders = ou | (ov << 16)`) describe each non-empty knot span without pre-expanding `GpuVertex` or `StrokeSegment` buffers.
- **Basis recurrence & quotient rule:** `cox_de_boor_f32` computes basis values `b[0..order]` and first derivatives `db[0..order]` on the final `j == deg` pass, and `eval_surface_uv` differentiates `S(u, v) = s.xyz / w` via `du = (su.xyz · w - s.xyz · su.w) / w²` and `dv = (sv.xyz · w - s.xyz · sv.w) / w²` before crossing `du × dv`.
- **Higher-order fallback (`9 ≤ order ≤ 16`):** Spans above `MAX_GPU_NURBS_ORDER` (`8`) evaluate on stack arrays via `cox_de_boor_f64` (`nurbs_eval.rs`) and `push_cpu_surface_fallback` (`nurbs_spans.rs`).

### `PointCloud` splat spacing, control-hull bounds, and `50 m` `AnchorRebase` (`crates/mesh/src/cloud_ext.rs:12:99`, `crates/mesh/src/cloud_order.rs:87:117`, `crates/mesh/src/bounds_fast.rs:8:95`, `crates/mesh/src/rebase.rs:13:75`)

Point clouds, bounding-box queries, and survey-coordinate transforms all touch large coordinate arrays. Reading contiguous `PointCloud` slices directly, bounding CAD objects from their control hulls, and subtracting a camera-nearby `f64` anchor keep extraction fast and sub-micrometre accurate.

![f32 survey quantization at 10 km vs camera-anchored f64 rebasing](../screenshots/tutorials/explain-03-rebase.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 12–99 of `crates/mesh/src/cloud_ext.rs`. Type the full file in [Step 13 · `cloud_ext.rs`](#step-13-cratesmeshsrccloud_extrs).

```rust
--8<-- "laika_viewer/crates/mesh/src/cloud_ext.rs:12:99"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 87–117 of `crates/mesh/src/cloud_order.rs`. Type the full file in [Step 12 · `cloud_order.rs`](#step-12-cratesmeshsrccloud_orderrs).

```rust
--8<-- "laika_viewer/crates/mesh/src/cloud_order.rs:87:117"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 8–95 of `crates/mesh/src/bounds_fast.rs`. Type the full file in [Step 6 · `bounds_fast.rs`](#step-6-cratesmeshsrcbounds_fastrs).

```rust
--8<-- "laika_viewer/crates/mesh/src/bounds_fast.rs:8:95"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 13–75 of `crates/mesh/src/rebase.rs`. Type the full file in [Step 5 · `rebase.rs`](#step-5-cratesmeshsrcrebasers).

```rust
--8<-- "laika_viewer/crates/mesh/src/rebase.rs:13:75"
```

- **Manifold splat spacing (`cloud_ext.rs`):** `push_point_cloud` reads `cloud.coords()`, `cloud.colors()`, and `cloud.normals()` slices (`sub_id = cloud.point_id(i)` across LOD prefixes) and stores negative world spacing `radius_px = -√((e[0] · e[1]) / drawn)` from the two largest `AABB` extents so `point.wgsl` distinguishes world-sized splats from positive-radius CAD `Point` markers.
- **Octree nodes in shuffled Morton batches (`cloud_order.rs`):** `cloud_nodes` keeps the `laika_rs` octree nodes inside the emitted prefix (a node follows its ancestors, so every kept node keeps its parent), and `order_cloud` reorders each node's markers with `morton_shuffle`: a 63-bit Morton sort makes every `128`-point batch spatially compact for one bounding-box test, and a seeded Fisher–Yates shuffle of whole batches spreads neighbouring batches across the frame so compute-rasterizer atomics rarely collide.
- **Control-hull bounds (`bounds_fast.rs`):** `fast_geometry_bounds` envelopes NURBS curves/surfaces and `BRep`s via their control points (by the convex-hull property of non-negative rational B-splines) and scans up to `65,536` strided points on `PointCloud`s.
- **Split `f64` rebasing (`rebase.rs`):** `split_world_xform` separates the `3×3` linear part into `[f32; 16]` and keeps `[f64; 3]` world translations; `AnchorRebase` updates `anchor_mm` only when the camera moves beyond `REANCHOR_STEP_MM = 50_000.0` (`50 m`), keeping `f32` offsets within `1 ULP ≤ 2⁻⁸ mm ≈ 3.91 µm`.

### 2D `pcurve` seam disambiguation and inline `EdgeEntry` crease welding (`crates/mesh/src/brep_ext.rs:206:279`, `crates/mesh/src/mesh_edges.rs:11:45`, `94:138`)

Clean CAD wireframes show outer boundaries and sharp creases while hiding smooth surface seams and flat triangulation diagonals. `brep_ext.rs` tests analytic surface normals along 2D parameter-space trim curves, and `mesh_edges.rs` welds polygon rings in a quantized hash map.

![Trimmed BRep 2D pcurve quartile test and oct16×2 crease culling](../screenshots/tutorials/explain-03-brep-creases.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 206–279 of `crates/mesh/src/brep_ext.rs`. Type the full file in [Step 14 · `brep_ext.rs`](#step-14-cratesmeshsrcbrep_extrs).

```rust
--8<-- "laika_viewer/crates/mesh/src/brep_ext.rs:206:279"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 11–45 of `crates/mesh/src/mesh_edges.rs`. Type the full file in [Step 15 · `mesh_edges.rs`](#step-15-cratesmeshsrcmesh_edgesrs).

```rust
--8<-- "laika_viewer/crates/mesh/src/mesh_edges.rs:11:45"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 94–138 of `crates/mesh/src/mesh_edges.rs`. Type the full file in [Step 15 · `mesh_edges.rs`](#step-15-cratesmeshsrcmesh_edgesrs).

```rust
--8<-- "laika_viewer/crates/mesh/src/mesh_edges.rs:94:138"
```

- **Quartile `pcurve` seam test (`brep_ext.rs`):** `build_all_edge_faces` indexes face-wire incidences in one pass, and `edge_face_nrm` compares forward `ta` vs reversed `tb` on `m_curves_2d[ci]` across quartiles `{0.25, 0.5, 0.75}`, suppressing `G1`-continuous seams (`dot3(na, nb) > CREASE_COS`, `cos 25° = 0.906_307_8`).
- **Quantized polygon welding (`mesh_edges.rs`):** `collect_polygon_edges` and `record_edge` quantize `mesh.face` and `mesh.face_holes` vertices onto an `inv_cell = 10⁶ / diag` grid (ignoring `qa == qb` slivers) and track `(n0, n1, count, sharp)` inline in `EdgeEntry`. `mesh_ext.rs` sorts surviving boundary and sharp-crease keys deterministically before emitting `StrokeSegment`s with `pack_facing_oct16`.

### Morton-ordered clusters and the shared `MeshPool` (`crates/mesh/src/cluster.rs:83:131`, `crates/mesh/src/pool.rs:83:157`)

A `240,000`-brick wall instances one `12`-triangle brick, yet a per-row vertex buffer repeats its `24` vertices (`576 B`) and `36` indices (`144 B`) for every row: `≈ 165 MiB` of identical bytes. GPU scene v2 stores the brick once and lets rows point at it. The pool also cuts every mesh into small spatial clusters, so the GPU can cull parts of a large mesh instead of all of it.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 83–131 of `crates/mesh/src/cluster.rs`. Type the full file in [Step 19 · `cluster.rs`](#step-19-cratesmeshsrcclusterrs).

```rust
--8<-- "laika_viewer/crates/mesh/src/cluster.rs:83:131"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 83–157 of `crates/mesh/src/pool.rs`. Type the full file in [Step 20 · `pool.rs`](#step-20-cratesmeshsrcpoolrs).

```rust
--8<-- "laika_viewer/crates/mesh/src/pool.rs:83:157"
```

- **Morton order at extraction (`morton_order`):** `extract_geometry` sorts whole triangles by the `30`-bit Morton code of their centroids before it returns, so the v1 index buffer and the pool hold the same triangle sequence. That shared order is what lets v1 and v2 frames stay byte-identical even where coplanar triangles tie in depth or blend.
- **Greedy cut (`cut_clusters`):** A cluster closes at `128` triangles (a triangle entry is `cluster_item << 7 | tri`), at `255` distinct vertices (one `u8` local index, `255` free for "unused"), or once it holds `≥ 32` triangles and its box diagonal would more than double, because the Morton curve has jumped to a distant part of the mesh. The cut never reorders, so every triangle lands in exactly one cluster with its winding.
- **Packed storage (`MeshPool::insert`):** Each cluster's vertices are `16 B` `PulledVertex`es (position and `oct32` normal; the `24 B` `GpuVertex` also carried a colour and a row), each triangle is one `u32` word `l0 | l1 << 8 | l2 << 16`, and a cluster with more than one vertex colour appends one colour word per vertex (`CLUSTER_VERTEX_COLORS`). `GpuCluster` (`48 B`) keeps the local box for culling and `mesh_tri`, the mesh-local index of its first triangle, so picking reports the same `sub_id` as v1.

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

Implements `oct32_encode`, `oct32_decode`, `oct16_encode`, and `pack_facing_oct16` along with the `NO_NORMAL`, `OCT_NORMAL_UNLIT`, and `NO_FACING` sentinels.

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

Computes control-hull and vertex local `AABB`s (`fast_geometry_bounds`) across all `11` `laika_rs::Geometry` variants without surface tessellation.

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

Extracts `Point`, `Line`, `Polyline`, and `NurbsCurve` primitives with `0.75 px` pens (`PEN`), reversed `Arrowhead::START` caps, and Newell `ElementFeature` pocket normals.

```rust
--8<-- "laika_viewer/crates/mesh/src/curves.rs"
```

### Step 12 · `crates/mesh/src/cloud_order.rs`

Defines `CloudNode` octree ranges and the Morton sort plus `128`-point batch shuffle that the compute point rasterizer reads one batch per workgroup.

```rust
--8<-- "laika_viewer/crates/mesh/src/cloud_order.rs"
```

### Step 13 · `crates/mesh/src/cloud_ext.rs`

Extracts `PointCloud` splats from `coords()`, `colors()`, and `normals()` slices into `MarkerDot` records with negative 2D manifold spacing `radius_px`.

```rust
--8<-- "laika_viewer/crates/mesh/src/cloud_ext.rs"
```

### Step 14 · `crates/mesh/src/brep_ext.rs`

Tessellates `BRep` faces via `bounded_face_meshes` (`5°` → `15°` → `30°`), builds `O(F + E)` edge adjacency, and suppresses `pcurve` tangent and periodic seams.

```rust
--8<-- "laika_viewer/crates/mesh/src/brep_ext.rs"
```

### Step 15 · `crates/mesh/src/mesh_edges.rs`

Welds polygonal `Mesh` face and hole rings inline in `EdgeEntry` (`10⁻⁶ · diag` quantization) using Newell polygon normals.

```rust
--8<-- "laika_viewer/crates/mesh/src/mesh_edges.rs"
```

### Step 16 · `crates/mesh/src/mesh_ext.rs`

Extracts polygonal `Mesh` triangles, area-weighted smooth open shells, deterministic sorted creases (`CREASE_COS`), and `oct16×2` closed-solid facing pairs.

```rust
--8<-- "laika_viewer/crates/mesh/src/mesh_ext.rs"
```

### Step 17 · `crates/mesh/src/extract.rs`

Defines `ExtractLimits`, `DisplayBatch`, layer colour inheritance, `grow_bounds_xyz` with `local_origin_mm` rebasing above `65,536 mm`, and `extract_geometry` across all `11` `laika_rs::Geometry` variants.

```rust
--8<-- "laika_viewer/crates/mesh/src/extract.rs"
```

### Step 18 · `crates/mesh/src/tests_mesh.rs`

Verifies `BRep` boxes, cylinders, and multi-face seams, `NurbsSurface` and `NurbsCurve` GPU span tables, perforated vault `Mesh` creases, LOD `PointCloud` spacing, and `NaN` rejection.

```rust
--8<-- "laika_viewer/crates/mesh/src/tests_mesh.rs"
```

### Step 19 · `crates/mesh/src/cluster.rs`

Sorts triangles along a Morton curve of their centroids (`morton_order`) and cuts them greedily into clusters of `≤ 128` triangles and `≤ 255` vertices (`cut_clusters`).

```rust
--8<-- "laika_viewer/crates/mesh/src/cluster.rs"
```

### Step 20 · `crates/mesh/src/pool.rs`

Defines `PulledVertex` (`16 B`), `GpuCluster` (`48 B`), `GpuMesh` (`32 B`) and `MeshPool`, which stores each mesh once as clusters of packed `u8` triangles for GPU vertex pulling.

```rust
--8<-- "laika_viewer/crates/mesh/src/pool.rs"
```

### Step 21 · `crates/mesh/src/tests_pool.rs`

Checks the cluster limits, that every triangle appears exactly once with its winding, Morton idempotence, per-vertex colour words, and that empty or out-of-range meshes are rejected without panicking.

```rust
--8<-- "laika_viewer/crates/mesh/src/tests_pool.rs"
```

## Run and observe

Lint, run all native unit and doc tests in `laika-viewer-mesh`, and check `wasm32-unknown-unknown`:

```sh
cargo clippy -p laika-viewer-mesh --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-mesh
cargo check -p laika-viewer-mesh --target wasm32-unknown-unknown
```

All eleven unit tests across `octahedral`, `rebase`, `tests_mesh` and `tests_pool` plus the `lib.rs` doc-test pass.

## Predict and try

Predict CPU vertex/stroke counts and GPU span counts for `Primitives::wave_surface`, `Primitives::circle`, `BRep::create_box`, and the `10×10` planar `PointCloud`, then run the filters:

```sh
cargo xtest -p laika-viewer-mesh -- brep_box_extracts_twelve_triangles_and_twelve_sharp_creases_without_diagonals --nocapture
cargo xtest -p laika-viewer-mesh -- brep_cylinder_and_nurbs_wave_surface_preserve_analytic_normals_and_clean_borders --nocapture
cargo xtest -p laika-viewer-mesh -- nurbs_surface_and_curved_vault_mesh_emit_only_outer_and_hole_boundaries --nocapture
cargo xtest -p laika-viewer-mesh -- point_cloud_encodes_negative_spacing_and_lod_point_ids_while_cad_point_is_positive --nocapture
```

- **Span-table `NurbsSurface` & `NurbsCurve`:** `wave_surface` leaves `vertices` and `strokes` empty (`wb.nurbs.total_surf_quads ≥ 576` plus `4` border `GpuCurveSpan` chains), and `circle(120.0)` evaluates within `0.05 mm` of radius `120 mm` from `wb.nurbs.curves`.
- **`BRep::create_box` & `BRep::create_cylinder`:** The box emits `36` indices and `12` sharp strokes (`0` diagonals); closed and open cylinders emit `0` vertical seam strokes (`|p0.z - p1.z| < 10⁻³`).
- **`6×6` oculus vault `Mesh` & `10×10` `PointCloud`:** The vault emits `24` outer + `8` hole = `32` boundary strokes (`0` interior edges), while the `100 × 100 mm` cloud writes `radius_px = -10.0` and `normal_oct = 0x8000_8001`.

## Question and answer

**Why normalize NURBS knot vectors into `[0, 1]` per surface/curve domain in `push_norm_knots` before uploading `f32` knots to `NurbsGpuTable`?**

??? tip "Answer"
    Arbitrary CAD knot domains (such as chord-length `[10_000_000.0, 10_000_005.0]` mm) lose relative knot spacing when narrowed directly from `f64` to `f32`. Affine rescaling `k' = (k - d0) / (d1 - d0)` leaves every Cox-de Boor ratio `(t - k_i) / (k_{i+p} - k_i)` invariant while preserving full `24`-bit `f32` significand precision across `[0, 1]`.

## Validation

Confirm `crates/mesh` compiles cleanly on host and `wasm32-unknown-unknown` targets and passes `cargo xtest -p laika-viewer-mesh` before [Tutorial 4](tutorial-four-render.md).

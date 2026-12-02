# Tutorial 3 · Octahedral normals, f64 rebasing and analytic NURBS/BRep extraction

## Goal

Build `laika-viewer-mesh` (`octahedral`, `layout`, `rebase`, `curves`, `brep_ext`, `nurbs_ext`, `mesh_ext`, `extract`) with byte-exact `Pod` GPU records, `oct32` and `oct16×2` normal codecs, `50 m` `AnchorRebase` translations, `BRep`/`NurbsSurface`/`Mesh` crease extraction, and manifold `PointCloud` spacing.

![BRep block with hole, BRep torus, and NURBS spiral rail](../screenshots/tutorials/t03.png)

## How it works

`laika-viewer-mesh` converts `laika_rs` CAD geometry and point clouds into GPU-ready `DisplayBatch` buffers on the CPU without `wgpu`:

1. **`octahedral.rs`:** `oct32` (`Snorm16x2` / `unpack2x16snorm`) encodes surface normals within `< 0.014°` in `4 B`, while `pack_facing_oct16` packs two `Snorm8x2` adjacent face normals `(n0, n1)` into `StrokeSegment.facing_oct` (`unpack4x8snorm`).
2. **`layout.rs`, `rebase.rs`:** `GpuVertex` (`24 B`), `InstanceRow` (`112 B`), `StrokeSegment` (`48 B`), and `MarkerDot` (`32 B`) enforce `#[repr(C)]` `Pod` strides while `AnchorRebase` subtracts a `50 m`-hysteresis `f64` anchor (`1 ULP ≤ 3.91 µm`).
3. **`brep_ext.rs`, `nurbs_ext.rs`, `mesh_ext.rs`:** Per-face `BRep` trimming evaluates 2D `pcurve` normals (`dot3 > cos 25°`), `NurbsSurface` pairs `border ^ 1` seams, and `Mesh` walks polygon rings without diagonals, emitting naked borders and `≥ 25°` creases.
4. **`curves.rs`, `extract.rs`:** Curves default to a `1.5 px` pen, `Element` joinery outlines orient via Newell normals, and `PointCloud` encodes negative 2D manifold spacing `radius_px = -√((e0 · e1) / drawn)`.

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md) (at `L1` alongside [Tutorial 2](tutorial-two-geometry.md), depending only on `laika-viewer-model`, `laika_rs`, and `bytemuck`). Owns **10 files** in `crates/mesh/`:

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
- **Inverse fold:** `oct32_decode` computes `z = 1 - |x| - |y|`, folds `z < 0` corners back across `|x| + |y| = 1` by subtracting `t = -z`, and normalizes `[x, y, z]` within `< 0.014°`.
- **Sentinels:** Scaling by `32,767.0` and `127.0` (with `packed ^ 1` guards) reserves `NO_NORMAL = 0x8000_8000` for unlit CAD `Point` discs and `NO_FACING = 0x8080_8080` for free curves and open borders.

### Byte-exact `Pod` GPU layouts and manifold `PointCloud` spacing (`crates/mesh/src/layout.rs:25:97`, `crates/mesh/src/curves.rs:145:213`)

![Byte layouts of GpuVertex, StrokeSegment, MarkerDot, and InstanceRow](../screenshots/tutorials/explain-03-pod-buffers.png)

```rust
--8<-- "laika_viewer/crates/mesh/src/layout.rs:25:97"
```

- **`GpuVertex` (`24 B`) & `InstanceRow` (`112 B`):** `GpuVertex` packs `position` (`12 B`), `oct32` `normal` (`4 B`), `Unorm8x4` `color_rgba` (`4 B`), and `object_row` (`4 B`), indexing `InstanceRow` (`64 B` zero-translation `model`, `16 B` `tint_rgba`, `12` `FLAG_*` bits, 1-based `entity_slot`, stroke/point multipliers, and `16 B` `reserved`).
- **`StrokeSegment` (`48 B`) & `MarkerDot` (`32 B`):** `StrokeSegment` stores `p0 + width_px`, `p1 + object_row`, and `color_rgba + head_kind + sub_id + facing_oct`; `MarkerDot` stores `position + radius_px` and `color_rgba + normal_oct + object_row + sub_id`.

```rust
--8<-- "laika_viewer/crates/mesh/src/curves.rs:145:213"
```

- **Octree LOD prefix:** When `cloud.has_lod()` and `n > cap`, `(end = cap, step = 1)` reads the coarse octree prefix while `sub_id: cloud.point_id(i)` records the original pre-LOD index.
- **2D manifold spacing:** Sorting AABB extents `e[0] ≥ e[1] ≥ e[2]` estimates `spacing_mm = √((e[0] · e[1]) / drawn)` (with `e[0] / drawn` 1D and `20.0 mm` single-point fallbacks).
- **Signed `radius_px`:** Negative `radius_px = -spacing_mm.max(1e-4)` marks world-space cloud splats (`normal_oct = 0x8000_8001` when unlit), whereas positive `radius_px ∈ [4.0, 16.0]` marks constant-pixel CAD `Point` markers (`NO_NORMAL`).

### Camera-anchored `f64` origin rebasing with `50 m` hysteresis (`crates/mesh/src/rebase.rs:13:75`)

![f32 survey quantization at 10 km vs camera-anchored f64 rebasing](../screenshots/tutorials/explain-03-rebase.png)

```rust
--8<-- "laika_viewer/crates/mesh/src/rebase.rs:13:75"
```

- **Split transform:** At `10,000,000 mm` (`10 km`, `e = 23`), casting directly to `f32` quantizes coordinates to `1.0 mm`; `split_world_xform` zeroes `m[12..15]` in `[f32; 16]` and retains exact `[f64; 3]` `world_translation_mm`.
- **`50 m` hysteresis:** `AnchorRebase` subtracts `anchor_mm` in `f64` before casting to `[f32; 4]` and updates only when target movement exceeds `REANCHOR_STEP_MM = 50_000.0` (`2¹⁵ ≤ 50,000 < 2¹⁶`, keeping `f32` translation `1 ULP ≤ 2⁻⁸ mm ≈ 3.91 µm`).

### 2D `pcurve` seam disambiguation and polygon-ring crease extraction (`crates/mesh/src/brep_ext.rs:201:254`, `crates/mesh/src/mesh_ext.rs:143:171`)

![Trimmed BRep 2D pcurve quartile test and oct16×2 crease culling](../screenshots/tutorials/explain-03-brep-creases.png)

```rust
--8<-- "laika_viewer/crates/mesh/src/brep_ext.rs:201:254"
```

- **2D `pcurve` orientation:** `edge_face_nrm` compares forward `ta = t0 + frac · (t1 - t0)` and reversed `tb = t1 - frac · (t1 - t0)` on `m_curves_2d[ci]` at `frac ∈ {0.25, 0.50, 0.75}`, picking whichever `brep.point_at` lies closer to 3D `mid`.
- **Analytic seam test:** After aligning `brep.normal_at` with outward `ref_n`, `is_smooth_seam` suppresses `G1` seams where `dot3(na, nb) > CREASE_COS` (`cos 25° = 0.906_307_8`), while closed solids pack `pack_facing_oct16(na, nb)`.

```rust
--8<-- "laika_viewer/crates/mesh/src/mesh_ext.rs:143:171"
```

- **Polygon rings:** `collect_polygon_edges` walks `mesh.face` and `mesh.face_holes` without triangulation diagonals, welding unwelded polyhedra across `0.01 mm` canonical keys (`qa ≤ qb`).
- **Shading vs creases:** `smooth_open_shell` averages area-weighted vertex normals on curved open vaults, while edge emission keeps naked `[_boundary]` borders (`NO_FACING`) and interior creases with `dot3(*n0, *n1) < CREASE_COS`.

## Build

### Step 1 · `crates/mesh/Cargo.toml`

Declares `laika-viewer-mesh` depending only on `laika-viewer-model`, `laika_rs`, and `bytemuck` (`derive`) under workspace lints.

```toml
--8<-- "laika_viewer/crates/mesh/Cargo.toml"
```

### Step 2 · `crates/mesh/src/lib.rs`

Wires the eight `mesh` submodules and re-exports `extract_geometry`, `DisplayBatch`, `ExtractLimits`, `Pod` layouts, `oct32`/`oct16` codecs, and `AnchorRebase`.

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

### Step 6 · `crates/mesh/src/curves.rs`

Extracts `Point`, `Line`, `Polyline`, `NurbsCurve`, and `PointCloud` with `1.5 px` pens, reversed `Arrowhead::START` caps, Newell pocket normals, and `-spacing_mm` splats.

```rust
--8<-- "laika_viewer/crates/mesh/src/curves.rs"
```

### Step 7 · `crates/mesh/src/brep_ext.rs`

Tessellates `BRep` faces via `bounded_face_meshes` (`5°` → `15°` → `30°`), aligns analytic `normal_at` vectors, and suppresses `pcurve` tangent and periodic seams.

```rust
--8<-- "laika_viewer/crates/mesh/src/brep_ext.rs"
```

### Step 8 · `crates/mesh/src/nurbs_ext.rs`

Evaluates `NurbsSurface` and `NurbsCurve` knot spans from 4D rational turning angles and suppresses closed or `border ^ 1` smooth borders.

```rust
--8<-- "laika_viewer/crates/mesh/src/nurbs_ext.rs"
```

### Step 9 · `crates/mesh/src/mesh_ext.rs`

Extracts polygonal `Mesh` faces and holes without diagonals, welds `0.01 mm` edge keys, smooths open shells, and emits `≥ 25°` creases.

```rust
--8<-- "laika_viewer/crates/mesh/src/mesh_ext.rs"
```

### Step 10 · `crates/mesh/src/extract.rs`

Defines `ExtractLimits`, `DisplayBatch`, layer colour inheritance, and `extract_geometry` across all `laika_rs::Geometry` variants including `Element` features, `Plane`, and `OBB`.

```rust
--8<-- "laika_viewer/crates/mesh/src/extract.rs"
```

## Run and observe

Lint, run all native unit and doc tests in `laika-viewer-mesh`, and check `wasm32-unknown-unknown`:

```sh
cargo clippy -p laika-viewer-mesh --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-mesh
cargo check -p laika-viewer-mesh --target wasm32-unknown-unknown
```

All seven unit tests across `octahedral`, `rebase`, `curves`, `brep_ext`, `nurbs_ext`, and `extract` pass.

## Predict and try

Predict index/stroke counts and marker fields for the box, open cylinder, perforated oculus vault, and planar `PointCloud`, then run the filters:

```sh
cargo xtest -p laika-viewer-mesh -- brep_box_extracts_twelve_triangles_and_twelve_sharp_creases_without_diagonals --nocapture
cargo xtest -p laika-viewer-mesh -- open_multi_face_brep_suppresses_smooth_seams_while_keeping_sharp_creases --nocapture
cargo xtest -p laika-viewer-mesh -- nurbs_surface_and_curved_vault_mesh_emit_only_outer_and_hole_boundaries --nocapture
cargo xtest -p laika-viewer-mesh -- point_cloud_encodes_negative_spacing_and_lod_point_ids_while_cad_point_is_positive --nocapture
```

- **`BRep::create_box`:** Emits `36` triangle indices and `12` sharp strokes (`0` diagonals), with decoded `oct32` normals satisfying `max(|nx|, |ny|, |nz|) > 0.999`.
- **`BRep::create_cylinder`:** Both closed and open (`m_solids.clear()`) shells emit `0` vertical wall seam strokes (`|p0.z - p1.z| < 10⁻³`) because `adj[0].index == adj[1].index` skips periodic seams.
- **`6×6` oculus vault `Mesh`:** Smooths vertex normals across `32` quads and emits `24` outer + `8` hole = `32` boundary strokes (`0` interior edges).
- **`10×10` planar `PointCloud` (`100 × 100 mm`):** Writes `radius_px = -10.0` (`-√(10,000 / 100)`) and `normal_oct = 0x8000_8001`.

## Question and answer

**Why mesh each `BRep` face separately and test 2D `pcurve` normals (`ta` vs `tb`) instead of welding solid vertices and comparing facet normals?**

??? tip "Answer"
    Welding across `90°` corners averages adjacent face normals (`54.7°` tilt on a box), while chordal facet normals jitter along curved `G1` trims whose 2D `pcurve` may run opposite to the 3D edge. Per-face meshing keeps sharp creases distinct, and matching `ta` vs `tb` against the 3D curve evaluates exact `brep.normal_at(fi, u, v)` normals.

## Validation

Confirm `crates/mesh` compiles cleanly on host and `wasm32-unknown-unknown` targets and passes `cargo xtest -p laika-viewer-mesh` before [Tutorial 4](tutorial-four-render.md).

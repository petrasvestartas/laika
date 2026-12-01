# Tutorial 3 · Octahedral normals, f64 rebasing and analytic NURBS/BRep extraction

## Goal

Create the `L1` `laika-viewer-mesh` crate (`octahedral`, `layout`, `rebase`, `curves`, `brep_ext`, `nurbs_ext`, `mesh_ext`, and `extract`) packing `Pod` GPU records, encoding unit normals into `32` bits, rebasing `f64` world translations around the camera, and extracting `laika_rs` `BRep` solids, rational `NurbsSurface`/`NurbsCurve` patches, and `Mesh` creases with exact analytic normals and `oct16×2` silhouette edge facing.

![Trimmed BRep block-with-hole, analytic BRep torus, and rational NURBS spiral rail extracted with oct32 normals and oct16x2 edge facing](../screenshots/tutorials/t03.png)

> **Preview note:** The render above previews this crate's trimmed BRep and NURBS tessellation inside the finished viewer; you generate your first headless GPU PNG in [Tutorial 5](tutorial-five-picking.md) and open the live interactive 3D window in [Tutorial 9](tutorial-nine-ui.md).

## How it works

Calling a naive welded polygonizer on CAD solids blurs `90°` box corners into `45°` Gouraud pillows, draws ugly vertical periodic seam lines down cylinders, and misses trimmed holes. Instead, `laika-viewer-mesh` splits extraction across dedicated kernel modules:

- **`BRep` (`brep_ext.rs`):** Tessellates each topological face independently via `brep.face_meshes_q_bounded((5.0, 0.001), 250_000)`, evaluates exact analytic surface normals via `brep.normal_at(fi, u, v)` (zero normal bleeding across sharp edges!), walks `brep.m_edges` -> `brep.m_curves_3d`, suppresses both periodic self-seams (`srf.is_closed`) and whole-edge smooth tangent seams (`dot(na, nb) > CREASE_COS` via `pcurve` UV normals on both closed solids and open shells), and packs `(n0, n1)` into `StrokeSegment.facing_oct` (`oct16×2`) for hidden-line culling.
- **`NurbsSurface` & `NurbsCurve` (`nurbs_ext.rs`):** Builds a knot-span-preserving UV parameter schedule from `srf.get_span_vector(dir)` and `srf.iso_curve` turning angles, evaluates exact `srf.point_at(u, v)` and `srf.normal_at(u, v)`, emits outer UV borders only on non-periodic, non-seam sides, and samples rational `NurbsCurve`s per knot span (`~3.5°` per chord).
- **`Mesh`, `Element` & Curves (`mesh_ext.rs`, `curves.rs`, `extract.rs`):** Walks authored polygon rings (`mesh.face` + `mesh.face_holes`, never internal quad/N-gon triangulation diagonals), extracts `25°` (`CREASE_COS = 0.906`) dihedral creases on closed CAD solids while emitting smooth vertex normals and boundary-only strokes on open surface shells, computes Newell outward normals on `ElementFeature` timber joint pockets, and inherits CAD `Layer` colours whenever an object carries `laika_rs`'s default `Color::lightgrey()`.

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

### Per-face bounded `BRep` tessellation and analytic `normal_at` (`crates/mesh/src/brep_ext.rs:18:94`)

```rust
--8<-- "laika_viewer/crates/mesh/src/brep_ext.rs:18:94"
```

`face_meshes_q_bounded` tessellates trimmed BRep faces (such as `BRep::create_block_with_hole`) within a `250,000`-vertex safety budget and attaches `(u, v)` surface parameters to each vertex; `push_brep` evaluates `brep.normal_at(fi, u, v)` per face and aligns orientation against the face's geometric triangle normal so curved cylinders, spheres, and tori shade smoothly right up to razor-sharp `90°` trims.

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

- **What you're building:** Exact `#[repr(C)]` `Pod` GPU records (`GpuVertex` `24 B`, `InstanceRow` `112 B`, `StrokeSegment` `48 B`, `MarkerDot` `32 B`) plus per-instance bitflags (`FLAG_SELECTED`, `FLAG_HIDDEN`, `FLAG_CLOSED_SOLID`, `FLAG_NODE_COLOR = 1 << 11` for inherited `TreeNode` sRGB materials).
- **Key invariant:** Compile-time `const _: () = assert!(size_of::<...>() == ...)` assertions guarantee Rust VBO/SSBO strides never drift from WGSL `@location` offsets.
- **Watch out for:** `StrokeSegment.facing_oct` sits at `@location(7)` (`offset 44`), completing the `16`-byte-aligned `48 B` instance record.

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

- **What you're building:** Extraction of `Point`, `Line`, `Polyline`, rational `NurbsCurve`, `PointCloud`, stroke colour inheritance, and `ElementFeature` Newell polygon facing.
- **Key invariant:** `Arrowhead::{START, END, BOTH}` sets `STROKE_ARROWHEAD` (`head_kind & 1 != 0`) on the terminal segment (and reversed start segment for `START`/`BOTH`) so `ribbon.wgsl` draws crisp Session Viewer `12 px` (`0.60` aspect) SDF vector arrows.
- **Watch out for:** `feature_outline_facing` packs the Newell loop normal `(u, u)` into `oct16×2` so timber joinery pockets on the back face of a beam cull cleanly in opaque views.

```rust
--8<-- "laika_viewer/crates/mesh/src/curves.rs"
```

### Step 7 · `crates/mesh/src/brep_ext.rs`

- **What you're building:** Native `laika_rs::BRep` face & topological edge extractor (`push_brep`).
- **Key invariant:** Suppresses whole-edge internal tangent seams (`is_smooth_seam` via `pcurve` UV normals `dot(na, nb) > CREASE_COS` on both closed solids and open shells) and periodic self-seams (`adj[0] == adj[1]` on `srf.is_closed`) while packing `(na, nb)` into `facing_oct` on closed-solid sharp creases.
- **Watch out for:** Evaluating exact `brep.normal_at(fi, uv[0], uv[1])` along each edge's 2D `pcurve` avoids mesh-vertex discretization jitter that would otherwise leave intermittent inner seam dashes on curved BRep shells.

```rust
--8<-- "laika_viewer/crates/mesh/src/brep_ext.rs"
```

### Step 8 · `crates/mesh/src/nurbs_ext.rs`

- **What you're building:** Knot-span adaptive `laika_rs::NurbsSurface` (`push_nurbs_surface`) and rational `NurbsCurve` (`sample_nurbs_curve`) evaluators.
- **Key invariant:** `build_surface_params` walks `srf.get_span_vector(dir)` and probes `srf.iso_curve` curvature so C0 creases on multi-knot spans stay crisp while smooth bicubic patches emit strokes exclusively along non-periodic outer borders.
- **Watch out for:** Dehomogenize `4D` rational CVs (`cv / w`) when estimating chord turning angles on rational circular/elliptical NURBS arcs!

```rust
--8<-- "laika_viewer/crates/mesh/src/nurbs_ext.rs"
```

### Step 9 · `crates/mesh/src/mesh_ext.rs`

- **What you're building:** Polygonal `laika_rs::Mesh` extractor with polygon-ring topology (`collect_polygon_edges`), `25°` (`CREASE_COS = 0.906`) solid creases, and smooth-shaded boundary-only open surface shells (`push_mesh`).
- **Key invariant:** Walking `mesh.face` + `mesh.face_holes` never emits internal quad/N-gon triangulation diagonals; closed solids draw sharp creases (`> 25°`), whereas open freeform surface shells (`!closed && mesh.face.len() > 16`) shade smoothly and emit only naked outer and hole boundary strokes.
- **Watch out for:** Canonicalize undirected edge keys `(va.min(vb), va.max(vb))` so shared mesh edges pair their two face normals cleanly.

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

All `6` unit tests pass—verifying `< 0.02°` `oct32` accuracy, `10 km` `AnchorRebase` precision, `12` axis-aligned sharp edges with zero normal bleed on `BRep::create_box`, periodic/open-shell seam suppression on `BRep::create_cylinder`, and boundary-only stroke extraction on `Primitives::wave_surface` and doubly-curved oculus vault meshes.

## Predict and try

Predict how many strokes `extract_geometry` emits for `BRep::create_cylinder(100.0, 300.0)` along the vertical `Z` axis versus on the two horizontal `Z = 0` and `Z = 300` cap planes, then verify with:

```sh
cargo xtest -p laika-viewer-mesh -- brep_cylinder_and_nurbs_wave_surface --nocapture
```

Because the cylindrical wall is a single periodic NURBS surface (`srf.is_closed(0) == true`) meeting itself along `adj[0].index == adj[1].index`, `brep_ext.rs` suppresses the vertical seam edge completely—every emitted stroke has `|p0.z - p1.z| < 1e-3` (`2` clean circular cap rings, `0` vertical seam artifacts)!

## Question and answer

**Why must `push_brep` tessellate each `BRep` face separately (`face_meshes_q_bounded`) instead of calling a welded whole-solid `brep.mesh()`?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Consider a corner vertex `(60, 120, 300)` of `BRep::create_box(120, 240, 600)` shared by the `+X`, `+Y`, and `+Z` faces. If those three faces share a single welded vertex, its normal averages to `(1, 1, 1) / sqrt(3)` (`54.7°` off every face!).

    **The answer:** Extracting per topological face keeps separate vertex records along `90°` BRep edges while evaluating exact smooth `brep.normal_at(fi, u, v)` *within* each curved face (cylinders, fillets, spheres, through-holes), giving both razor-sharp planar creases and silky curved NURBS highlights simultaneously.

## Validation

Verified via `cargo clippy -p laika-viewer-mesh -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-mesh` (`6/6` passed), `cargo check -p laika-viewer-mesh --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 03`).

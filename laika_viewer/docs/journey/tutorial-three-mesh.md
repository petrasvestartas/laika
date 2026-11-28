# Tutorial 3 · Octahedral normals, f64 rebasing and analytic NURBS/BRep extraction

## Goal

Create the `L1` `laika-viewer-mesh` crate (`octahedral`, `layout`, `rebase`, `curves`, `surfaces`, and `extract`) packing `Pod` GPU records, encoding unit normals into `32` bits, rebasing `f64` world translations around the camera, and extracting `laika_rs` `BRep` solids and rational `NurbsSurface`/`NurbsCurve` geometry with exact analytic normals and `oct16×2` silhouette edge facing.

![Trimmed BRep block-with-hole, analytic BRep torus, and rational NURBS spiral rail extracted with oct32 normals and oct16x2 edge facing](../screenshots/tutorials/t03.png)

## How it works

Calling a naive welded polygonizer on CAD solids blurs `90°` box corners into `45°` Gouraud pillows, draws ugly vertical periodic seam lines down cylinders, and misses trimmed holes. Instead, `laika-viewer-mesh` calls `laika_rs`'s native evaluators directly:

- **`BRep` (`surfaces.rs`):** Tessellates each topological face independently via `brep.face_meshes_q_bounded((5.0, 0.001), 250_000)`, evaluates exact analytic surface normals via `brep.normal_at(fi, u, v)` (zero normal bleeding across sharp edges!), walks `brep.m_edges` -> `brep.m_curves_3d`, suppresses smooth periodic seam edges (`srf.is_closed`), and packs each chord's two adjacent outward face normals `(n0, n1)` into `StrokeSegment.facing_oct` (`oct16×2`) for hidden-line culling.
- **`NurbsSurface` (`surfaces.rs`):** Builds a knot-span-preserving UV parameter schedule from `srf.get_span_vector(dir)` and `srf.iso_curve` turning angles, evaluates exact `srf.point_at(u, v)` and `srf.normal_at(u, v)`, and emits crisp outer UV boundary curves only on non-periodic sides (`!srf.is_closed(dir)`).
- **`NurbsCurve` & `Element` (`curves.rs`, `extract.rs`):** Samples rational `NurbsCurve`s per knot span (`~3.5°` per chord, `1` chord/span for degree-`1` polylines), computes Newell outward normals on `ElementFeature` timber joint pockets, and inherits CAD `Layer` colours whenever an object carries `laika_rs`'s default `Color::lightgrey()`.

![Cigolle oct32 octahedral normal codec, f64 camera-anchor rebasing, and native laika_rs NURBS/BRep evaluators](../screenshots/tutorials/explain-03-mesh.png)

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md). Owns **8 files** in `crates/mesh/`:

1. `crates/mesh/Cargo.toml`
2. `crates/mesh/src/lib.rs`
3. `crates/mesh/src/octahedral.rs`
4. `crates/mesh/src/layout.rs`
5. `crates/mesh/src/rebase.rs`
6. `crates/mesh/src/curves.rs`
7. `crates/mesh/src/surfaces.rs`
8. `crates/mesh/src/extract.rs`

### Compilable checkpoint slice (`Stage 03`)

Add `bytemuck` and `laika-viewer-mesh` to root `Cargo.toml` and re-export `mesh` in `src/lib.rs`:

```toml
# In root Cargo.toml:
# 1) Append "crates/mesh" to [workspace].members
# 2) Append to [workspace.dependencies]:
laika-viewer-mesh = { path = "crates/mesh" }
bytemuck = { version = "1.20", features = ["derive"] }

# 3) Append to [dependencies]:
laika-viewer-mesh.workspace = true
```

```rust
// Root src/lib.rs at Stage 03:
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
pub use laika_viewer_model as model;
pub use laika_viewer_geometry as geometry;
pub use laika_viewer_mesh as mesh;
```

## Core code walkthrough

### Cigolle `oct32` & `oct16×2` octahedral normal codecs (`crates/mesh/src/octahedral.rs:10:51`)

```rust
--8<-- "laika_viewer/crates/mesh/src/octahedral.rs:10:51"
```

Projecting `(nx, ny, nz)` onto `|x| + |y| + |z| = 1` and unfolding `z < 0` across the diagonals maps the unit sphere onto `[-1, 1]^2`: `oct32_encode` quantizes vertex normals to two `i16` snorms (`< 0.014°` max error), while `pack_facing_oct16(n0, n1)` packs *two* adjacent face normals into a single `u32` (`4 × i8`) on every solid `StrokeSegment`.

### Per-face bounded `BRep` tessellation and analytic `normal_at` (`crates/mesh/src/surfaces.rs:20:98`)

```rust
--8<-- "laika_viewer/crates/mesh/src/surfaces.rs:20:98"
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
- **Watch out for:** Keep `curves` and `surfaces` modular while exposing a single unified `extract_geometry` entry point.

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

- **What you're building:** Exact `#[repr(C)]` `Pod` GPU records: `GpuVertex` (`24 B`), `InstanceRow` (`112 B`), `StrokeSegment` (`48 B`), and `MarkerDot` (`32 B`).
- **Key invariant:** Compile-time `const _: () = assert!(size_of::<...>() == ...)` assertions guarantee Rust VBO/SSBO strides never drift from WGSL `@location` offsets.
- **Watch out for:** `StrokeSegment.facing_oct` sits at `@location(7)` (`offset 44`), completing the `16`-byte-aligned `48 B` instance record.

```rust
--8<-- "laika_viewer/crates/mesh/src/layout.rs"
```

### Step 5 · `crates/mesh/src/rebase.rs`

- **What you're building:** `split_world_xform` and `AnchorRebase` (`50,000 mm` re-anchoring threshold).
- **Key invariant:** Subtracting `anchor_mm` from `world_translations_mm` in `f64` before casting to `f32` preserves sub-micrometre relative accuracy even at `10 km` UTM/survey coordinates.
- **Watch out for:** `laika_rs::Xform` stores its `4×4` matrix column-major (`m[12..15]` is the world translation `[tx, ty, tz]`); zero those slots in the `f32` `InstanceRow.model` matrix so translation isn't applied twice!

```rust
--8<-- "laika_viewer/crates/mesh/src/rebase.rs"
```

### Step 6 · `crates/mesh/src/curves.rs`

- **What you're building:** Extraction of `Point`, `Line`, `Polyline`, rational `NurbsCurve`, `PointCloud`, `Plane`, `OBB`, stroke colour inheritance, and `ElementFeature` Newell polygon facing.
- **Key invariant:** `sample_nurbs_curve` steps along `curve.get_span_vector()` and dehomogenizes `4D` rational control vertices `(x/w, y/w, z/w)` when estimating curvature turning angles.
- **Watch out for:** `Arrowhead::{START, END, BOTH}` emits `head_kind = 1` on the terminal segment (and reversed start segment for `START`/`BOTH`) so `ribbon.wgsl` draws crisp `11 px` vector arrows.

```rust
--8<-- "laika_viewer/crates/mesh/src/curves.rs"
```

### Step 7 · `crates/mesh/src/surfaces.rs`

- **What you're building:** Native `laika_rs::BRep` (`push_brep`) and `laika_rs::NurbsSurface` (`push_nurbs_surface`) evaluators.
- **Key invariant:** `push_brep` suppresses internal tangent seams (`dot(na, nb) > 0.978`) and periodic self-seams (`adj[0] == adj[1]` on closed surfaces) while packing `(na, nb)` into `facing_oct` on true sharp/silhouette edges.
- **Watch out for:** `push_nurbs_surface` checks `srf.is_closed(border / 2)` so closed revolved shells only emit top/bottom rim curves without an artificial vertical seam stripe.

```rust
--8<-- "laika_viewer/crates/mesh/src/surfaces.rs"
```

### Step 8 · `crates/mesh/src/extract.rs`

- **What you're building:** Top-level `extract_geometry` dispatcher, `laika_rs::Mesh` `25°` (`CREASE_COS`) dihedral crease extractor, `Element` joinery combiner, and `Color::lightgrey()` layer inheritance.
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

All `4` unit tests pass—verifying `< 0.02°` `oct32` accuracy, `10 km` `AnchorRebase` precision, `12` axis-aligned sharp edges with zero normal bleed on `BRep::create_box`, periodic seam suppression on `BRep::create_cylinder`, and smooth bicubic grid extraction on `Primitives::wave_surface`.

## Predict and try

Predict how many strokes `extract_geometry` emits for `BRep::create_cylinder(100.0, 300.0)` along the vertical `Z` axis versus on the two horizontal `Z = 0` and `Z = 300` cap planes, then verify with:

```sh
cargo xtest -p laika-viewer-mesh -- brep_cylinder_and_nurbs_wave_surface --nocapture
```

Because the cylindrical wall is a single periodic NURBS surface (`srf.is_closed(0) == true`) meeting itself along `adj[0].index == adj[1].index`, `surfaces.rs` suppresses the vertical seam edge completely—every emitted stroke has `|p0.z - p1.z| < 1e-3` (`2` clean circular cap rings, `0` vertical seam artifacts)!

## Question and answer

**Why must `push_brep` tessellate each `BRep` face separately (`face_meshes_q_bounded`) instead of calling a welded whole-solid `brep.mesh()`?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Consider a corner vertex `(60, 120, 300)` of `BRep::create_box(120, 240, 600)` shared by the `+X`, `+Y`, and `+Z` faces. If those three faces share a single welded vertex, its normal averages to `(1, 1, 1) / sqrt(3)` (`54.7°` off every face!).

    **The answer:** Extracting per topological face keeps separate vertex records along `90°` BRep edges while evaluating exact smooth `brep.normal_at(fi, u, v)` *within* each curved face (cylinders, fillets, spheres, through-holes), giving both razor-sharp planar creases and silky curved NURBS highlights simultaneously.

## Validation

Verified via `cargo clippy -p laika-viewer-mesh -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-mesh` (`4/4` passed), `cargo check -p laika-viewer-mesh --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 03`).

# Tutorial 3 · Octahedral normals, f64 rebasing and 25° crease extraction

## Goal

Create the `L1` `laika-viewer-mesh` crate (`octahedral`, `layout`, `rebase`, and `extract`) packing `Pod` GPU records, encoding unit normals into `32` bits, rebasing `f64` world translations around the camera, and extracting sharp `25°` CAD creases without internal triangulation diagonals.

![Analytical BRep torus, sharp-creased BRep box, and rational NURBS circle extracted by laika-viewer-mesh](../screenshots/tutorials/t03.png)

## How it works

To render large CAD assemblies smoothly on WebGPU, `GpuVertex` packs position, Cigolle `oct32` normal (`< 0.014°` angular error), RGBA8 tint, and `object_row` into `24` bytes, while `InstanceRow` (`112 B`) stores only the upper-left `3×3` rotation/scale matrix. Exact `[f64; 3]` world translations are subtracted against `AnchorRebase::anchor_mm` in `f64` on the CPU before narrowing to `f32`, eliminating vertex wobble even at `10,000,000 mm` (`10 km`) survey coordinates. During mesh/BRep extraction, quantized topological edges compare adjacent triangle normals against `cos(25°) = 0.9063078`, emitting boundary and sharp feature edges while suppressing coplanar internal diagonals.

![Cigolle oct32 octahedral normal codec, f64 camera-anchor rebasing, and 25-degree dihedral crease filter](../screenshots/tutorials/explain-03-mesh.png)

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md). Owns **6 files** in `crates/mesh/`:

1. `crates/mesh/Cargo.toml`
2. `crates/mesh/src/lib.rs`
3. `crates/mesh/src/octahedral.rs`
4. `crates/mesh/src/layout.rs`
5. `crates/mesh/src/rebase.rs`
6. `crates/mesh/src/extract.rs`

### Compilable checkpoint slice (`Stage 03`)

Append `"crates/mesh"` to `[workspace].members` in `Cargo.toml` and `pub use laika_viewer_mesh as mesh;` to `src/lib.rs`.

## Core code walkthrough

### Cigolle `oct32` octahedral normal encoding (`crates/mesh/src/octahedral.rs:10:51`)

```rust
--8<-- "laika_viewer/crates/mesh/src/octahedral.rs:10:51"
```

Projecting `(nx, ny, nz)` onto the `L1` octahedron `|x| + |y| + |z| = 1` and unfolding the southern hemisphere (`z < 0`) across the diagonals maps the entire unit sphere bijectively onto `[-1, 1]^2`, quantized to two `i16` snorms (`32` bits instead of `96` bits) while reserving `NO_NORMAL = 0x8000_8000` for unlit CAD points.

## Build

### Step 1 · `crates/mesh/Cargo.toml`

Create `crates/mesh/Cargo.toml` depending only on `laika-viewer-model`, `laika_rs`, and `bytemuck`.

```toml
--8<-- "laika_viewer/crates/mesh/Cargo.toml"
```

### Step 2 · `crates/mesh/src/lib.rs`

Type `crates/mesh/src/lib.rs` to export `DisplayBatch`, `ExtractLimits`, `extract_geometry`, `Pod` layouts, `oct32` helpers, and `AnchorRebase`.

```rust
--8<-- "laika_viewer/crates/mesh/src/lib.rs"
```

### Step 3 · `crates/mesh/src/octahedral.rs`

Type `crates/mesh/src/octahedral.rs` implementing `oct32_encode` and `oct32_decode`.

```rust
--8<-- "laika_viewer/crates/mesh/src/octahedral.rs"
```

### Step 4 · `crates/mesh/src/layout.rs`

Type `crates/mesh/src/layout.rs` with compile-time byte-size assertions (`24 B`, `112 B`, `48 B`, `32 B`) matching our WGSL shaders.

```rust
--8<-- "laika_viewer/crates/mesh/src/layout.rs"
```

### Step 5 · `crates/mesh/src/rebase.rs`

Type `crates/mesh/src/rebase.rs` to split `laika_rs::Xform` into `f32` rotation/scale plus `f64` world translation and rebase every `50 m`.

```rust
--8<-- "laika_viewer/crates/mesh/src/rebase.rs"
```

### Step 6 · `crates/mesh/src/extract.rs`

Type `crates/mesh/src/extract.rs` to tessellate every `laika_rs::Geometry` variant (`Point`, `Line`, `Polyline`, `NurbsCurve`, `NurbsSurface`, `Mesh`, `BRep`, `Element` + joint `ElementFeature` outlines, `PointCloud`, `Plane`, `OBB`) with hostile-index bounds checks.

```rust
--8<-- "laika_viewer/crates/mesh/src/extract.rs"
```

## Run and observe

Compile and run the `laika-viewer-mesh` tests:

```sh
cargo clippy -p laika-viewer-mesh --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-mesh
cargo check -p laika-viewer-mesh --target wasm32-unknown-unknown
```

`brep_box_extracts_twelve_triangles_and_twelve_sharp_creases_without_diagonals` verifies `36` triangle indices (`12` triangles) and exactly `12` sharp `90°` box edges (`0` internal quad diagonals).

## Predict and try

Predict how many strokes `extract_geometry` produces on `BRep::create_box(120.0, 240.0, 600.0)` if `CREASE_COS` is raised from `cos(25°) = 0.9063` to `1.0001`. Every shared diagonal across the `6` rectangular faces has `dot(n0, n1) = 1.0 < 1.0001`, so `strokes.len()` jumps from `12` clean architectural edges to `18` (`12` box edges + `6` face diagonals).

## Question and answer

**Why does naive `f32` vertex translation jitter visibly at `10,000,000 mm` (`10 km`), and how does `AnchorRebase` cure it without `f64` GPU shaders?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** An IEEE-754 `f32` has `24` bits of significand (`2^23 = 8,388,608`). Between `2^23` (`8,388,608`) and `2^24` (`16,777,216`), adjacent `f32` values are `1.0 mm` apart (`(10_000_000.125_f64 as f32) - (10_000_000.0_f64 as f32) == 0.0`).

    **The answer:** WebGPU shaders do not support native `f64` vertex math. By keeping object `Xform` translations and `camera.eye_mm()` in `f64` on the CPU and subtracting a nearby `anchor_mm` in `f64` *before* casting both `(T_world - anchor_mm)` and `(eye_mm - anchor_mm)` to `f32`, coordinates near the camera have magnitudes around `10^2–10^4 mm`, where `f32` precision is better than `0.001 mm` (`1 µm`).

## Validation

Verified via `cargo clippy -p laika-viewer-mesh -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-mesh` (`3/3` passed), `cargo check -p laika-viewer-mesh --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 03`).

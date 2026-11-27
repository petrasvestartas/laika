# Tutorial 2 · Reverse-Z SI camera, CPlane, OSnap and 13-handle Gumball

## Goal

Build the `L1` `laika-viewer-geometry` crate (`camera`, `cplane`, `coords`, `snap`, and `gizmo`) providing an SI-metre Reverse-Z `OrbitCamera`, orthonormal `CPlane` frames, CAD coordinate parsing, 6-tier `OSnap`, and a 13-handle 3D Gumball solver on top of `laika_rs`.

![Orthographic showcase scene with the 3D Gumball Z-handle active at the beam centroid](../screenshots/tutorials/t02.png)

## How it works

`OrbitCamera` stores `target_m` and `distance_m` in SI metres, matching orthographic half-height `h = d * tan(fov_y / 2)` at the target plane so toggling Perspective and Orthographic never jumps scale, and mapping Infinite Reverse-Z (`z_ndc = z_near / -z_cam`) so `Depth32Float` retains uniform precision from `0.3 mm` joinery details out to kilometre site models. `Gizmo` solves constrained single-axis drags in closed form via the closest-approach parameter `s* = (b*e - c*d) / (a*c - b^2)` between the handle axis and cursor ray.

![Infinite Reverse-Z frustum, orthonormal CPlane frame, and skew-ray 13-handle Gumball solver](../screenshots/tutorials/explain-02-geometry.png)

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md). Owns **7 files** in `crates/geometry/`:

1. `crates/geometry/Cargo.toml`
2. `crates/geometry/src/lib.rs`
3. `crates/geometry/src/camera.rs`
4. `crates/geometry/src/cplane.rs`
5. `crates/geometry/src/coords.rs`
6. `crates/geometry/src/snap.rs`
7. `crates/geometry/src/gizmo.rs`

### Compilable checkpoint slice (`Stage 02`)

Append `"crates/geometry"` to `[workspace].members` in `Cargo.toml` and `pub use laika_viewer_geometry as geometry;` to `src/lib.rs`. `crates/geometry` depends only on `laika-viewer-model`, `laika_rs`, and `serde`.

## Core code walkthrough

### Skew-ray closest-point solver and pivot conjugation (`crates/geometry/src/gizmo.rs:95:160`)

```rust
--8<-- "laika_viewer/crates/geometry/src/gizmo.rs:95:160"
```

`centred_about` conjugates any origin-centred rotation or scale `inner` by `T(pivot) * inner * T(-pivot)`, while `axis_drag_translation` projects both the drag-start ray and current cursor ray onto `self.axes[axis]` via `line_line_parameters`, returning `None` when the view ray is nearly parallel (`denom <= 1e-8`) instead of dividing by zero.

## Build

### Step 1 · `crates/geometry/Cargo.toml`

Create `crates/geometry/Cargo.toml` linking `laika-viewer-model` and `laika_rs` (`viewer-display`).

```toml
--8<-- "laika_viewer/crates/geometry/Cargo.toml"
```

### Step 2 · `crates/geometry/src/lib.rs`

Type `crates/geometry/src/lib.rs` to export `OrbitCamera`, `StandardView`, `CPlane`, `CoordInput`, `SnapConfig`, and `Gizmo`.

```rust
--8<-- "laika_viewer/crates/geometry/src/lib.rs"
```

### Step 3 · `crates/geometry/src/camera.rs`

Type `crates/geometry/src/camera.rs` for SI-metre turntable orbit, pixel-exact pan, cursor-pinned `zoom_at_ndc`, `fit_bounds`, and anchored Infinite Reverse-Z projection.

```rust
--8<-- "laika_viewer/crates/geometry/src/camera.rs"
```

### Step 4 · `crates/geometry/src/cplane.rs`

Type `crates/geometry/src/cplane.rs` for `WorldXY`/`XZ`/`YZ` presets, 3-point Gram-Schmidt orthonormalization, and grazing-guarded ray-plane intersection.

```rust
--8<-- "laika_viewer/crates/geometry/src/cplane.rs"
```

### Step 5 · `crates/geometry/src/coords.rs`

Type `crates/geometry/src/coords.rs` to parse local (`100,200`), world (`w100,200,0`), relative (`@50,0`), and polar (`@120<45`) CAD coordinates.

```rust
--8<-- "laika_viewer/crates/geometry/src/coords.rs"
```

### Step 6 · `crates/geometry/src/snap.rs`

Type `crates/geometry/src/snap.rs` to rank `Endpoint` > `Midpoint` > `Center` > `Perpendicular` > `Nearest` > `Grid` candidates inside a `12 px` screen aperture.

```rust
--8<-- "laika_viewer/crates/geometry/src/snap.rs"
```

### Step 7 · `crates/geometry/src/gizmo.rs`

Type `crates/geometry/src/gizmo.rs` for bijective `0..=12` `GizmoHandle` IDs, screen-constant arm scaling, ray hit-testing, and constrained axis transforms.

```rust
--8<-- "laika_viewer/crates/geometry/src/gizmo.rs"
```

## Run and observe

Compile and run the `laika-viewer-geometry` test suite on native and `wasm32`:

```sh
cargo clippy -p laika-viewer-geometry --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-geometry
cargo check -p laika-viewer-geometry --target wasm32-unknown-unknown
```

All camera, `CPlane`, coordinate-parser, `OSnap`, and skew-ray gizmo unit tests pass with zero warnings.

## Predict and try

Predict what happens to the 3D world point directly beneath an off-centre cursor `ndc = (0.45, -0.30)` when `zoom_at_ndc(0.6, 0.45, -0.30, 16.0 / 9.0)` scales `distance_m` by `0.6`. Because `target_m` shifts by `(1 - 0.6) = 0.4` of the cursor's offset vector on the target plane, unprojecting `ndc = (0.45, -0.30)` before and after zoom hits the exact same millimetre point (`< 1e-6 mm` drift).

## Question and answer

**Why does Infinite Reverse-Z map the near plane to `z_ndc = 1.0` and infinity to `z_ndc = 0.0` instead of standard `[0, 1]` forward depth?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Compare IEEE-754 `f32` exponent spacing near `0.0` versus near `1.0`. Around `1.0`, `f32` has a fixed `2^-23` step (`~1.19e-7`), whereas near `0.0` floating-point exponents cascade (`2^-24`, `2^-25`, ...), matching the `1 / -z_cam` hyperbolic perspective falloff.

    **The answer:** In standard `[0, 1]` depth, `1 - z_near / -z_cam` clusters almost all representable values right next to `z_near` and starves distant CAD geometry, causing coplanar crease lines and thin plates to z-fight. Setting `z_ndc = z_near / -z_cam` cancels hyperbolic compression against `f32`'s floating exponent near `0.0`, keeping depth resolution nearly uniform across six orders of magnitude.

## Validation

Verified via `cargo clippy -p laika-viewer-geometry -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-geometry` (`6/6` passed), `cargo check -p laika-viewer-geometry --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 02`).

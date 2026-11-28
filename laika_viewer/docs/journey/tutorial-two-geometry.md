# Tutorial 2 · Reverse-Z SI camera, CPlane, OSnap and 13-handle Gumball

## Goal

Build the `L1` `laika-viewer-geometry` crate (`camera`, `projection`, `cplane`, `coords`, `snap`, and `gizmo`) providing an SI-metre Reverse-Z `OrbitCamera`, anchored column-major projection matrices, orthonormal `CPlane` frames, CAD coordinate parsing, 6-tier `OSnap`, and a 13-handle 3D Gumball solver on top of `laika_rs`.

![Scale-matched Orthographic isometric pavilion with active 3D Gumball +Z handle at the primary timber beam](../screenshots/tutorials/t02.png)

> **Preview note:** The render above previews scale-matched Orthographic projection and the 3D Gumball inside the finished viewer; you generate your first headless GPU PNG in [Tutorial 5](tutorial-five-picking.md) and open the live interactive 3D window in [Tutorial 9](tutorial-nine-ui.md).

## How it works

`OrbitCamera` stores `target_m` and `distance_m` in SI metres, matching orthographic half-height `h = d * tan(fov_y / 2)` at the target plane so toggling Perspective and Orthographic never jumps scale. Setting `z_near = 0.02 * distance_m` (`NEAR_FRACTION = 2.0e-2`) with Infinite Reverse-Z (`z_ndc = z_near / -z_cam`) in `projection.rs` keeps `Depth32Float` values around `0.02` at the orbit target—`200×` denser mantissa precision than a naive `1e-4` near plane—eliminating hidden-line z-fighting from `0.3 mm` timber joinery out to kilometre site models. `Gizmo` solves constrained single-axis drags in closed form via the closest-approach parameter `s* = (b*e - c*d) / (a*c - b^2)` between the handle axis and cursor ray.

![Infinite Reverse-Z frustum, orthonormal CPlane frame, and skew-ray 13-handle Gumball solver](../screenshots/tutorials/explain-02-geometry.png)

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md) and sibling `../laika_rs`. Owns **8 files** in `crates/geometry/` (every file `<= 231` lines):

1. `crates/geometry/Cargo.toml`
2. `crates/geometry/src/lib.rs`
3. `crates/geometry/src/camera.rs`
4. `crates/geometry/src/projection.rs`
5. `crates/geometry/src/cplane.rs`
6. `crates/geometry/src/coords.rs`
7. `crates/geometry/src/snap.rs`
8. `crates/geometry/src/gizmo.rs`

### Append-only checkpoint slice (`Stage 02`)

Append `laika_rs` and `laika-viewer-geometry` to root `Cargo.toml` and append `pub use laika_viewer_geometry as geometry;` to `src/lib.rs`:

```toml
# Append to [workspace].members in Cargo.toml:
    "crates/geometry",

# Append to [workspace.dependencies]:
laika_rs = { path = "../laika_rs", default-features = false, features = ["viewer-display"] }
laika-viewer-geometry = { path = "crates/geometry" }

# Append to [dependencies]:
laika-viewer-geometry.workspace = true
```

```rust
// Append to src/lib.rs:
pub use laika_viewer_geometry as geometry;
```

## Core code walkthrough

### Anchored Infinite Reverse-Z & scale-matched Ortho matrix (`crates/geometry/src/projection.rs:10:53`)

```rust
--8<-- "laika_viewer/crates/geometry/src/projection.rs:10:53"
```

`view_proj_anchored` subtracts `anchor_mm` from `self.eye_mm()` in `f64` before forming the column-major view matrix, and pairs perspective (`z_ndc = z_near / -z_cam`) with scale-matched orthographic projection (`hh = ortho_half_height_mm()`).

### Skew-ray closest-point solver and pivot conjugation (`crates/geometry/src/gizmo.rs:95:160`)

```rust
--8<-- "laika_viewer/crates/geometry/src/gizmo.rs:95:160"
```

`centred_about` conjugates any origin-centred `laika_rs::Xform` rotation or scale `inner` by `T(pivot) * inner * T(-pivot)`, while `axis_drag_translation` projects both the drag-start ray and current cursor ray onto `self.axes[axis]` via `line_line_parameters`, returning `None` when the view ray is nearly parallel (`denom <= 1e-8`) instead of dividing by zero.

## Build

### Step 1 · `crates/geometry/Cargo.toml`

- **What you're building:** Manifest for `L1` `laika-viewer-geometry` linking `laika-viewer-model`, `laika_rs` (`viewer-display`), and `serde`.
- **Key invariant:** `default-features = false, features = ["viewer-display"]` keeps `laika_rs` `100%` `wasm32`-compatible without pulling native-only filesystem dependencies.
- **Watch out for:** Never add `wgpu` or `egui` here—camera matrices and ray math stay pure CPU `f64`/`f32` data.

```toml
--8<-- "laika_viewer/crates/geometry/Cargo.toml"
```

### Step 2 · `crates/geometry/src/lib.rs`

- **What you're building:** Public API surface re-exporting `OrbitCamera`, `StandardView`, `CPlane`, `CoordInput`, `SnapConfig`, `Gizmo`, and `laika_rs`.
- **Key invariant:** Re-exporting `pub use laika_rs;` lets downstream `render` unit tests construct `BRep` fixtures without duplicating kernel dependencies.
- **Watch out for:** Keep `camera` (turntable state & zoom/pan/fit) and `projection` (anchored Reverse-Z matrices & ray unprojection) cleanly split under `170` lines each.

```rust
--8<-- "laika_viewer/crates/geometry/src/lib.rs"
```

### Step 3 · `crates/geometry/src/camera.rs`

- **What you're building:** Z-up turntable `OrbitCamera` (`StandardView`, `orbit`, `pan_pixels`, cursor-pinned `zoom_at_ndc`, and `fit_bounds`).
- **Key invariant:** `zoom_at_ndc` shifts `target_m` in the camera `(right, up)` plane proportionally to `(1.0 - factor)` so the 3D world point beneath the cursor remains stationary while zooming.
- **Watch out for:** Clamp `pitch_rad` away from `±90°` (`±1.55 rad`) so `Z = (0, 0, 1)` never becomes collinear with the view direction.

```rust
--8<-- "laika_viewer/crates/geometry/src/camera.rs"
```

### Step 4 · `crates/geometry/src/projection.rs`

- **What you're building:** `OrbitCamera::view_proj_anchored` (Infinite Reverse-Z perspective & scale-matched orthographic matrices) and `OrbitCamera::screen_ray_mm` plus matrix/zoom unit tests.
- **Key invariant:** `NEAR_FRACTION = 2.0e-2` places perspective `z_near` at `2%` of target distance (`z_ndc ≈ 0.02` at target), while subtracting `anchor_mm` from `eye_mm()` in `f64` *before* casting to `f32` prevents catastrophic cancellation at kilometre coordinates.
- **Watch out for:** WebGPU matrices are column-major (`[[f32; 4]; 4]` where `col[3]` holds translation / perspective `z_near`).

```rust
--8<-- "laika_viewer/crates/geometry/src/projection.rs"
```

### Step 5 · `crates/geometry/src/cplane.rs`

- **What you're building:** Orthonormal CAD construction planes (`WorldXY`, `WorldXZ`, `WorldYZ`, and 3-point `from_three_points`) plus ray-plane intersection.
- **Key invariant:** Gram-Schmidt orthonormalization rejects collinear input points (`len <= 1e-9`) via `Error::invalid` instead of producing `NaN` basis vectors.
- **Watch out for:** `intersect_ray` guards grazing rays (`|denom| <= 1e-9`) and negative behind-eye intersections (`t < 0.0`).

```rust
--8<-- "laika_viewer/crates/geometry/src/cplane.rs"
```

### Step 6 · `crates/geometry/src/coords.rs`

- **What you're building:** Rhino-style CAD coordinate token parser supporting `CPlane`-local (`100,200`), world (`w100,200,0`), relative (`@50,0`), and polar (`@120<45`) inputs.
- **Key invariant:** Omitted `Z` defaults to `0.0` on the active `CPlane`, so typing `120,240` on `WorldXZ` places a point at `(120, 0, 240)` in world millimetres.
- **Watch out for:** Every parsed coordinate passes through `ensure_bounded_mm` before returning.

```rust
--8<-- "laika_viewer/crates/geometry/src/coords.rs"
```

### Step 7 · `crates/geometry/src/snap.rs`

- **What you're building:** Priority-ordered `OSnap` resolver (`Endpoint` > `Midpoint` > `Center` > `Perpendicular` > `Nearest` > `Grid`) inside a `12 px` screen aperture.
- **Key invariant:** Higher-priority snaps (`Endpoint`) beat lower-priority snaps (`Midpoint`) whenever both project inside `aperture_px`, breaking ties by screen-pixel distance squared.
- **Watch out for:** When no geometric candidate falls inside `12 px`, `snap_point` falls back to grid snapping on `CPlane` when `grid_snap` is active.

```rust
--8<-- "laika_viewer/crates/geometry/src/snap.rs"
```

### Step 8 · `crates/geometry/src/gizmo.rs`

- **What you're building:** 13-handle 3D Gumball (`Origin`, `Translate X/Y/Z`, `Plane XY/XZ/YZ`, `Rotate X/Y/Z`, `Scale X/Y/Z`) with constant `88 px` screen arm length and skew-ray solvers.
- **Key invariant:** `GizmoHandle::shader_id` and `from_shader_id` form a total bijection over `0..=12`, tested exhaustively in `gizmo::tests`.
- **Watch out for:** `arm_length_mm` scales linearly with `camera.distance_m / viewport_h_px` so the Gumball stays effortlessly clickable whether zoomed into a `10 mm` bolt or a `50 m` bridge.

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

All `6` unit tests (`reverse_z_maps_target_between_zero_and_one`, `cursor_pinned_zoom_preserves_world_point_on_target_plane`, `gram_schmidt_cplane_round_trips_and_rejects_collinear_points`, `parses_world_relative_and_polar_coordinates_accurately`, `endpoint_beats_midpoint_inside_aperture`, and `all_13_handle_ids_round_trip_and_skew_solver_guards_parallel_lines`) pass with zero warnings.

## Predict and try

Run the cursor-pinned zoom test with output enabled and predict what `z_ndc` equals at the orbit target `d = 2.5 m`:

```sh
cargo xtest -p laika-viewer-geometry -- reverse_z_maps_target --nocapture
```

Because `z_near = NEAR_FRACTION * d = 0.02 * d` and Infinite Reverse-Z computes `z_ndc = z_near / z_eye`, evaluating at `z_eye = d` yields `z_ndc = 0.02` regardless of whether `d` is `0.05 m` or `500 m`! Try changing `factor` in `cursor_pinned_zoom_preserves_world_point_on_target_plane` from `0.6` to `2.5` (zoom out) and verify the world point beneath `ndc = (0.45, -0.30)` still stays pinned below `1e-6 mm`.

## Question and answer

**Why does Infinite Reverse-Z map the near plane to `z_ndc = 1.0` and infinity to `z_ndc = 0.0` instead of standard `[0, 1]` forward depth?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Compare IEEE-754 `f32` exponent spacing near `0.0` versus near `1.0`. Around `1.0`, `f32` has a fixed `2^-23` step (`~1.19e-7`), whereas near `0.0` floating-point exponents cascade (`2^-24`, `2^-25`, ...), matching the `1 / -z_cam` hyperbolic perspective falloff.

    **The answer:** In standard `[0, 1]` depth, `1 - z_near / -z_cam` clusters almost all representable values right next to `z_near` and starves distant CAD geometry, causing coplanar crease lines and thin plates to z-fight. Setting `z_ndc = z_near / -z_cam` cancels hyperbolic compression against `f32`'s floating exponent near `0.0`, keeping depth resolution nearly uniform across six orders of magnitude.

## Validation

Verified via `cargo clippy -p laika-viewer-geometry -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-geometry` (`6/6` passed), `cargo check -p laika-viewer-geometry --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 02`).

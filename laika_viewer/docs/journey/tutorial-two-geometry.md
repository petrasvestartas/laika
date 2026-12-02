# Tutorial 2 · Reverse-Z SI camera, CPlane, OSnap and 13-handle Gumball

## Goal

Build the `L1` `laika-viewer-geometry` crate (`camera`, `projection`, `cplane`, `coords`, `snap`, `gizmo`, and `gizmo_drag`) providing an SI-metre Reverse-Z `OrbitCamera`, anchored column-major projection matrices, orthonormal `CPlane` frames, CAD coordinate parsing, manipulation-only 7-tier `OSnap`, and a 13-handle 3D Gumball hit-tester and closed-form drag solver on top of `laika_rs`.

![Scale-matched Orthographic isometric pavilion with active 3D Gumball +Z handle at the primary timber beam](../screenshots/tutorials/t02.png)

> **Preview note:** The render above previews scale-matched Orthographic projection and the 3D Gumball inside the finished viewer; you generate your first headless GPU PNG in [Tutorial 5](tutorial-five-picking.md) and open the live interactive 3D window in [Tutorial 9](tutorial-nine-ui.md).

## How it works

`OrbitCamera` stores `target_m` and `distance_m` in SI metres, matching orthographic half-height `h = d * tan(fov_y / 2)` at the target plane so toggling Perspective and Orthographic never jumps scale. Setting `z_near = 0.02 * distance_m` (`NEAR_FRACTION = 2.0e-2`) with Infinite Reverse-Z (`z_ndc = z_near / -z_cam`) in `projection.rs` keeps `Depth32Float` values around `0.02` at the orbit target—`200×` denser mantissa precision than a naive `1e-4` near plane—eliminating hidden-line z-fighting from `0.3 mm` timber joinery out to kilometre site models. Alongside camera math, `snap.rs` resolves a **7-tier `OSnap` hierarchy** (`Endpoint > Vertex > Midpoint > Center > Perpendicular > Nearest > Grid`) within a `12 px` screen aperture that is **strictly manipulation-only**—never firing during idle cursor hover or orbit motion, and activating solely during active move, draw, or control-point drags. Finally, `Gizmo` and `GizmoDrag` hit-test all `13` constant-screen-size handles (`ARM = 96 px`) and solve axis moves, planar slides, `15°`-snapped rotations, softened axis/uniform scales, and typed numeric inputs in closed form without frame-to-frame drift.

![Infinite Reverse-Z frustum, orthonormal CPlane frame, and skew-ray 13-handle Gumball solver](../screenshots/tutorials/explain-02-geometry.png)

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md) and sibling `../laika_rs`. Owns **9 files** in `crates/geometry/` (every file `<= 280` lines):

1. `crates/geometry/Cargo.toml`
2. `crates/geometry/src/lib.rs`
3. `crates/geometry/src/camera.rs`
4. `crates/geometry/src/projection.rs`
5. `crates/geometry/src/cplane.rs`
6. `crates/geometry/src/coords.rs`
7. `crates/geometry/src/snap.rs`
8. `crates/geometry/src/gizmo.rs`
9. `crates/geometry/src/gizmo_drag.rs`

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

### Anchored Infinite Reverse-Z & scale-matched Ortho matrix (`crates/geometry/src/projection.rs:10:52`)

```rust
--8<-- "laika_viewer/crates/geometry/src/projection.rs:10:52"
```

`view_proj_anchored` subtracts `anchor_mm` from `self.eye_mm()` in `f64` before forming the column-major view matrix, and pairs perspective (`z_ndc = z_near / -z_cam`) with scale-matched orthographic projection (`hh = ortho_half_height_mm()`).

### 13-handle constant-screen-size Gumball ray hit-tester (`crates/geometry/src/gizmo.rs:193:248`)

```rust
--8<-- "laika_viewer/crates/geometry/src/gizmo.rs:193:248"
```

`hit_with_scale` converts CSS-pixel proportions (`ARM = 96 px`, `BALL_AT = 48 px`, `HUB = 6 px`, `PLANE_MIN..=PLANE_MAX = 22..=34 px`) into millimetres via `mm_per_px`, exposing both `hit_handle` (`GRAB_PX = 8 px` desktop mouse aperture) and `hit_handle_touch` (`TOUCH_GRAB_PX = 18 px` mobile fingertip aperture with expanded centre-hub and planar-slab padding), testing the centre hub sphere, scale balls, skew-ray translation shafts, planar squares, and `-u, -v` quarter-circle rotation arcs in priority order while guarding grazing rays (`|dot(d, u)| <= 0.97`, `|dot(d, n)| >= 0.12`).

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
- **Watch out for:** Keep `camera` (turntable state & zoom/pan/fit) and `projection` (anchored Reverse-Z matrices & ray unprojection) cleanly split `<= 180` lines each.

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

- **What you're building:** Priority-ordered **7-tier** `OSnap` resolver (`Endpoint` > `Vertex` > `Midpoint` > `Center` > `Perpendicular` > `Nearest` > `Grid`) inside a `12 px` screen aperture (`End`, `Vtx`, `Mid`, `Cen`, `Perp`, `Near`, `Grid` drafting badges).
- **Key invariant:** Higher-priority snaps (`Endpoint`, `Vertex`) beat lower-priority snaps (`Midpoint`, `Center`) whenever both project inside `aperture_px`, breaking ties by screen-pixel distance; in the interactive UI (`ui-egui`), `OSnap` is **strictly manipulation-only**—completely hidden during idle hover and orbit cursor motion, and activated only during active move, draw, or control-point drags.
- **Watch out for:** When no geometric candidate falls inside `12 px`, `snap_point` falls back to grid snapping on `CPlane` when `grid_snap` is active (or `Nearest` on `CPlane` otherwise).

```rust
--8<-- "laika_viewer/crates/geometry/src/snap.rs"
```

### Step 8 · `crates/geometry/src/gizmo.rs`

- **What you're building:** 13-handle 3D Gumball (`Translate X/Y/Z`, `Rotate X/Y/Z`, `Scale X/Y/Z`, `ScaleUniform`, `TranslatePlane X/Y/Z`), `GizmoAlign` (`World`, `Object`, `CPlane`), Gram-Schmidt `orthonormal_basis` / `basis_from_xform`, and constant-`96 px` ray hit-testing (`hit_handle` at `GRAB_PX = 8 px` for desktop pointers plus `hit_handle_touch` at `TOUCH_GRAB_PX = 18 px` for mobile touchscreens).
- **Key invariant:** `GizmoHandle::shader_id` and `from_shader_id` form a total bijection over `0..=12` matching the procedural GPU Gumball mesh handle IDs `1:1`.
- **Watch out for:** `mm_per_px` scales linearly with target depth or `ortho_half_height_mm() / vh_px` so all `13` handles stay effortlessly clickable on desktop mice and mobile fingertips at any zoom scale.

```rust
--8<-- "laika_viewer/crates/geometry/src/gizmo.rs"
```

### Step 9 · `crates/geometry/src/gizmo_drag.rs`

- **What you're building:** Immutable grab-start `GizmoDrag` solver (`begin_drag`, `update_delta`, `typed_transform`, `typed_value`) for skew-ray axis moves, planar slides, `15°` `Shift`-snapped rotations, softened axis/uniform scales (`MIN_SCALE = 0.01`), and typed numerical commits.
- **Key invariant:** Every drag frame computes a single closed-form world `Xform` relative to `start_gizmo` and the pre-drag entity placements, preventing floating-point drift across 60 fps gestures.
- **Watch out for:** Soften 1D scale ratios near the hub (`SCALE_SOFTENING = 0.5`) and clamp `>= 0.01` so dragging through the origin never singularizes `InstanceRow.model`.

```rust
--8<-- "laika_viewer/crates/geometry/src/gizmo_drag.rs"
```

## Run and observe

Compile and run the `laika-viewer-geometry` test suite on native and `wasm32`:

```sh
cargo clippy -p laika-viewer-geometry --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-geometry
cargo check -p laika-viewer-geometry --target wasm32-unknown-unknown
```

All `6` unit tests (`reverse_z_maps_target_between_zero_and_one`, `cursor_pinned_zoom_preserves_world_point_on_target_plane`, `gram_schmidt_cplane_round_trips_and_rejects_collinear_points`, `parses_world_relative_and_polar_coordinates_accurately`, `endpoint_beats_midpoint_inside_aperture`, and `all_13_handles_hit_test_and_solve_drags_snap_and_typed_transforms`) pass with zero warnings.

## Predict and try

Before running the projection and Gumball tests below, work out two concrete predictions:

1. **Depth precision at `d = 100 m` (`100,000 mm`):** Compare standard `[0, 1]` forward-Z with a fixed `z_near = 40 mm` (`0.04 m`) against `projection.rs`'s dynamic Infinite Reverse-Z (`z_near = NEAR_FRACTION * d = 0.02 * d`). How many millimetres wide is `1 ULP` of `f32` depth at `z_eye = 100,000 mm` in each scheme, and what exact `z_ndc` does `OrbitCamera` produce at *any* target distance `d`?
2. **13-handle Gumball `Shift`-snap & scale clamp:** In `gizmo_drag.rs`, what angle does a `22°` `Rotate(Z)` drag snap to when `snap = true`, and what scale factor does `Scale(X)` clamp to if you drag past `-2 * BALL_AT`?

Run the matching unit filters to verify:

```sh
cargo xtest -p laika-viewer-geometry -- reverse_z_maps_target_between_zero_and_one --nocapture
cargo xtest -p laika-viewer-geometry -- all_13_handles_hit_test_and_solve_drags_snap_and_typed_transforms --nocapture
```

- **Forward-Z `~15 mm` z-fighting vs Reverse-Z `0.009 mm` sub-millimetre precision:** With forward-Z (`z_ndc = 1 - 40 / 100,000 = 0.9996`), `f32` sits near `1.0` where `1 ULP = 2^-24 ≈ 5.96e-8`, so `Δz_eye ≈ (z_eye^2 / z_near) * ULP = (10^10 / 40) * 2^-24 ≈ 14.9 mm` (`~15–16 mm` quantization steps—thick timber gussets and crease lines violently z-fight!). With `OrbitCamera`'s Infinite Reverse-Z, `z_near = 0.02 * d = 2,000 mm` maps the target to `z_ndc = z_near / z_eye = 0.02` at *every* zoom scale (`0.05 m` or `500 m`). Inside `[2^-6, 2^-5)`, `f32`'s exponent drops to `2^-6` (`1 ULP = 2^-29 ≈ 1.86e-9`), shrinking `Δz_eye = (100,000 / 0.02) * 2^-29 ≈ 0.0093 mm` (`9.3 µm`—over `1,600×` finer!).
- **Closed-form Gumball invariants:** A `22°` rotation with `Shift` (`snap = true`) rounds `(22° / 15°).round() * 15°` to `15°`, while reversing `Scale(X)` across the origin clamps cleanly to `MIN_SCALE = 0.01`. Try changing `0.6` to `2.5` (zoom out) in `cursor_pinned_zoom_preserves_world_point_on_target_plane` (`projection.rs:150`) and re-running `cargo xtest -p laika-viewer-geometry -- cursor_pinned_zoom` to verify the world point beneath `ndc = (0.45, -0.30)` stays pinned within `< 1e-6 mm`!

## Question and answer

**Why does Infinite Reverse-Z map the near plane to `z_ndc = 1.0` and infinity to `z_ndc = 0.0` instead of standard `[0, 1]` forward depth?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Compare IEEE-754 `f32` exponent spacing near `0.0` versus near `1.0`. Around `1.0`, `f32` has a fixed `2^-23` step (`~1.19e-7`), whereas near `0.0` floating-point exponents cascade (`2^-24`, `2^-25`, ...), matching the `1 / -z_cam` hyperbolic perspective falloff.

    **The answer:** In standard `[0, 1]` depth, `1 - z_near / -z_cam` clusters almost all representable values right next to `z_near` and starves distant CAD geometry, causing coplanar crease lines and thin plates to z-fight. Setting `z_ndc = z_near / -z_cam` cancels hyperbolic compression against `f32`'s floating exponent near `0.0`, keeping depth resolution nearly uniform across six orders of magnitude.

## Validation

Verified via `cargo clippy -p laika-viewer-geometry -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-geometry` (`6/6` passed), `cargo check -p laika-viewer-geometry --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 02`).

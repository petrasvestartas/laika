# Tutorial 2 · Reverse-Z SI camera, CPlane, OSnap and 13-handle Gumball

## Goal

Build `laika-viewer-geometry` (`camera`, `projection`, `cplane`, `coords`, `snap`, `gizmo`, `gizmo_drag`) with a Z-up SI `OrbitCamera`, camera-anchored Infinite Reverse-Z projection, Gram-Schmidt `CPlane` frames, CAD coordinate parsing, 7-tier `OSnap`, and a 13-handle skew-ray `Gizmo`.

![Orthographic isometric pavilion with active 3D Gumball +Z handle](../screenshots/tutorials/t02.png)

## How it works

`laika-viewer-geometry` solves camera optics, construction planes, snapping, and Gumball transforms on the CPU without `wgpu` or UI dependencies:

1. **`camera.rs`:** `OrbitCamera` orbits in SI `Metres` around world `+Z` (`|pitch_rad| ≤ MAX_PITCH_RAD`, `89.4°`), matches orthographic half-height `h = d · tan(fov_y / 2)`, and pins cursor rays in `zoom_at_ndc`.
2. **`projection.rs`:** `view_proj_anchored` subtracts `anchor_mm` in `f64` before emitting Reverse-Z perspective (`z_ndc = z_near / (-z_cam)`, `z_near = 0.02 · d`) or `[-8d, +8d]` orthographic (`z_ndc = (z_e + 8d) / (16d)`) matrices.
3. **`cplane.rs`, `coords.rs`, `snap.rs`:** `CPlane` orthonormalizes 3-point frames, `resolve_coord` evaluates `x,y`, `w`, `@`, and `r<deg` tokens, and `snap_point` picks the minimal `(SnapKind, dist_px)` pair inside `12 px`.
4. **`gizmo.rs`, `gizmo_drag.rs`:** `Gizmo` scales `13` handles (`0..=12`) by `mm_per_px`, solves skew-ray axis bridges via `line_line_parameters`, and evaluates closed-form world `Xform` updates from `start_gizmo`.

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md) and sibling `../laika_rs`. Owns **9 files** in `crates/geometry/`:

1. `crates/geometry/Cargo.toml`
2. `crates/geometry/src/lib.rs`
3. `crates/geometry/src/camera.rs`
4. `crates/geometry/src/projection.rs`
5. `crates/geometry/src/cplane.rs`
6. `crates/geometry/src/coords.rs`
7. `crates/geometry/src/snap.rs`
8. `crates/geometry/src/gizmo.rs`
9. `crates/geometry/src/gizmo_drag.rs`

### Appending `geometry` to the root workspace

Append `"crates/geometry"`, `laika_rs` (`viewer-display`), and `laika-viewer-geometry` to root `Cargo.toml`, and re-export `geometry` in `src/lib.rs`:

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

### Spherical Z-up turntable, cursor-pinned zoom, and bounding-sphere framing (`crates/geometry/src/camera.rs:119:176`)

![Spherical Z-up OrbitCamera basis and fit_bounds framing](../screenshots/tutorials/explain-02-geometry.png)

```rust
--8<-- "laika_viewer/crates/geometry/src/camera.rs:119:176"
```

- **Turntable basis:** `eye_m = target_m + d · [cos(pitch)·cos(yaw), cos(pitch)·sin(yaw), sin(pitch)]` builds `(right, up, fwd)` with `|pitch_rad| ≤ MAX_PITCH_RAD` (`1.560_324_3 rad ≈ 89.4°`); `StandardView::Top` uses `(-π/2, MAX_PITCH_RAD)` so `fwd × [0, 0, 1]` aligns `right` with `+X` and `up` with `+Y`.
- **Pan:** `pan_pixels` shifts `target_m += (-dx_px · right + dy_px · up) · (2 · d · tan(fov_y / 2) / vh)`.
- **Cursor-pinned zoom:** `zoom_at_ndc` clamps `d' = clamp(d · clamp(scale, 0.05, 20.0), 10⁻³, 10⁵)` with `k_actual = d' / d` and shifts `t' = t + (1 - k_actual) · Δ(d)` so `P(t', d') = P(t, d)` holds even against distance stops.
- **Bounding sphere:** `fit_bounds` sets `d = 0.88 · R / sin(min(α_v, α_h))` for radius `R = max(0.5 · diagonal / 1,000, 0.05)` m, leaving an ≈ 15% viewport margin.

### Anchored Infinite Reverse-Z and scale-matched orthographic projection (`crates/geometry/src/projection.rs:8:73`)

![Infinite Reverse-Z perspective vs scale-matched orthographic frustum](../screenshots/tutorials/explain-02-reverse-z.png)

```rust
--8<-- "laika_viewer/crates/geometry/src/projection.rs:8:73"
```

- **`f64` camera anchor:** Subtracting `anchor_mm` from `eye_mm()` in `f64` (`eye_rel`) before casting `Proj · View_anchored` to `[f32; 16]` maps `p_rel = p_world - anchor_mm` to eye space (`z_cam < 0` in front); both modes emit `[0, 1]` Reverse-Z depth (`CompareFunction::GreaterEqual`).
- **Infinite Reverse-Z perspective:** `z_near = max(0.02 · dist_mm, 0.05)` writes `w_clip = -z_cam` and `z_clip = z_near`, giving `z_ndc = z_near / (-z_cam)` (`1.0` at `z_near`, `0.02` at `target_mm`, `0.0` at `+∞`).
- **Scale-matched orthographic:** `hh = d · tan(fov_y / 2)` matches perspective scale at `target_mm`, while `z_e ∈ [-8d, +8d]` maps linearly to `z_ndc = (z_e + 8d) / (16d)` (`0.4375` at `-d`).

### 3-point Gram-Schmidt `CPlane`, CAD coordinates, and 7-tier `OSnap` (`crates/geometry/src/cplane.rs:65:131`, `crates/geometry/src/snap.rs:60:122`)

![3-point Gram-Schmidt CPlane and 12 px 7-tier OSnap priority](../screenshots/tutorials/explain-02-cplane-osnap.png)

```rust
--8<-- "laika_viewer/crates/geometry/src/cplane.rs:65:131"
```

- **Orthonormal frame:** `CPlane::from_3_points` checks `ensure_bounded_mm`, normalizes `x_axis = unit3(x_pt - origin)` (`‖ux‖ > 10⁻⁹`), crosses `z_axis = unit3(x_axis × (y_pt - origin))`, and sets `y_axis = z_axis × x_axis`; `intersect_ray` rejects `|ray_dir · z_axis| < 1.0e-6` or `t ∉ [0.0, 1.0e10]`.
- **Coordinate parser:** `coords.rs` parses `x,y[,z]` (`Local`), `wx,y[,z]` (`World`), `@dx,dy[,dz]` (`Relative` in `CPlane` axes from `last_world_mm`), and `[@]r<deg[,z]` (`Polar`).

```rust
--8<-- "laika_viewer/crates/geometry/src/snap.rs:60:122"
```

- **Aperture priority:** `snap_point` projects candidates with `project_anchored_pixels` (`cw > 10⁻⁶`) and picks the lexicographically minimal `(SnapKind, dist_px)` pair inside `aperture_px` (`12.0 px`).
- **7-tier order:** `Endpoint (0) < Vertex (1) < Midpoint (2) < Center (3) < Perpendicular (4) < Nearest (5) < Grid (6)`, falling back to `CPlane` `grid_step_mm` rounding (`Grid`) or raw ray hit (`Nearest`).

### 13-handle constant-screen-size Gumball and skew-ray drag math (`crates/geometry/src/gizmo.rs:193:248`, `crates/geometry/src/gizmo.rs:264:270`)

![13-handle 3D Gumball layout and skew-ray closest-point bridge](../screenshots/tutorials/explain-02-gumball-skew.png)

```rust
--8<-- "laika_viewer/crates/geometry/src/gizmo.rs:193:248"
```

```rust
--8<-- "laika_viewer/crates/geometry/src/gizmo.rs:264:270"
```

- **Handle layout (`0..=12`):** `0..=2` `Translate` (`6..=96 px`), `3..=5` `Rotate` (`(-u, -v)` quadrant at `ARM = 96 px`), `6..=8` `Scale` (`BALL_AT = 48 px`), `9` `ScaleUniform` (`HUB = 6 px`), and `10..=12` `TranslatePlane` (`22..=34 px` in `(+u, +v)`), scaled by `s = mm_per_px`.
- **Ray hit-testing:** `hit_with_scale` uses `GRAB_PX = 8 px` (`TOUCH_GRAB_PX = 18 px` on touch) with grazing guards `|d · u| ≤ 0.97` on shafts/balls and `|d · n| ≥ 0.12` on planes.
- **Skew-ray normal equations:** `line_line_parameters` minimizes `‖(p - q) + s · u - t · v‖²`, returning `s* = (b · e - c · d) / (a · c - b²)` and `t* = (a · e - b · d) / (a · c - b²)` when `a · c - b² > 10⁻⁸`.
- **Closed-form drags:** `Gizmo::in_frame` conjugates `M` via `T(o) · B · M · Bᵀ · T(-o)`, while `GizmoDrag` evaluates from `start_gizmo` with `atan2` rotation (`15°` snap), softened scale `r^0.5 ≥ 0.01`, and `typed_value` validation.

## Build

### Step 1 · `crates/geometry/Cargo.toml`

Declares `laika-viewer-geometry` depending only on `laika-viewer-model`, `laika_rs`, and `serde` under workspace lints.

```toml
--8<-- "laika_viewer/crates/geometry/Cargo.toml"
```

### Step 2 · `crates/geometry/src/lib.rs`

Exposes the seven geometry submodules and re-exports `OrbitCamera`, `StandardView`, `CPlane`, `CoordInput`, `SnapConfig`, `Gizmo`, `GizmoDrag`, and `laika_rs`.

```rust
--8<-- "laika_viewer/crates/geometry/src/lib.rs"
```

### Step 3 · `crates/geometry/src/camera.rs`

Implements `OrbitCamera` in SI metres with pole-clamped `orbit`, `pan_pixels`, cursor-pinned `zoom_at_ndc`, `StandardView` presets, and bounding-sphere `fit_bounds`.

```rust
--8<-- "laika_viewer/crates/geometry/src/camera.rs"
```

### Step 4 · `crates/geometry/src/projection.rs`

Builds camera-anchored Reverse-Z perspective and orthographic `view_proj_anchored` matrices and unprojects NDC coordinates into world rays via `screen_ray_mm`.

```rust
--8<-- "laika_viewer/crates/geometry/src/projection.rs"
```

### Step 5 · `crates/geometry/src/cplane.rs`

Defines right-handed `CPlane` frames (`world_xy`, `world_xz`, `world_yz`, `from_3_points`), `local_to_world` / `world_to_local` transforms, and grazing-guarded `intersect_ray`.

```rust
--8<-- "laika_viewer/crates/geometry/src/cplane.rs"
```

### Step 6 · `crates/geometry/src/coords.rs`

Parses `Local`, `World`, `Relative`, and `Polar` CAD coordinate tokens (`parse_coord`) and resolves them into bounded world millimetres (`resolve_coord`).

```rust
--8<-- "laika_viewer/crates/geometry/src/coords.rs"
```

### Step 7 · `crates/geometry/src/snap.rs`

Implements 7-tier screen-space `OSnap` (`SnapKind`, `project_anchored_pixels`, `snap_point`) with `12 px` aperture priority and `CPlane` grid fallback.

```rust
--8<-- "laika_viewer/crates/geometry/src/snap.rs"
```

### Step 8 · `crates/geometry/src/gizmo.rs`

Defines the 13-handle constant-screen-size `Gizmo`, `0..=12` `shader_id` bijection, `in_frame` conjugation, `line_line_parameters`, and desktop/touch ray hit-testing.

```rust
--8<-- "laika_viewer/crates/geometry/src/gizmo.rs"
```

### Step 9 · `crates/geometry/src/gizmo_drag.rs`

Solves drift-free `GizmoDrag` gestures (`begin_drag`, `update_delta`), `15°` rotation snapping, softened non-singular scaling, and `typed_value` / `typed_transform` entry.

```rust
--8<-- "laika_viewer/crates/geometry/src/gizmo_drag.rs"
```

## Run and observe

Lint, run native unit and doc tests, and verify `wasm32-unknown-unknown` compilation:

```sh
cargo clippy -p laika-viewer-geometry --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-geometry
cargo check -p laika-viewer-geometry --target wasm32-unknown-unknown
```

All six unit tests (`cursor_pinned_zoom_preserves_world_point_on_target_plane`, `reverse_z_maps_target_between_zero_and_one`, `gram_schmidt_cplane_round_trips_and_rejects_collinear_points`, `parses_world_relative_and_polar_coordinates_accurately`, `endpoint_beats_midpoint_inside_aperture`, `all_13_handles_hit_test_and_solve_drags_snap_and_typed_transforms`) pass.

## Predict and try

Predict Reverse-Z ULP depth at `100 m`, `@100,200` on `WorldXZ`, and Gumball snap/scale bounds, then run the filters:

```sh
cargo xtest -p laika-viewer-geometry -- reverse_z_maps_target_between_zero_and_one --nocapture
cargo xtest -p laika-viewer-geometry -- parses_world_relative_and_polar_coordinates_accurately --nocapture
cargo xtest -p laika-viewer-geometry -- all_13_handles_hit_test_and_solve_drags_snap_and_typed_transforms --nocapture
```

- **Depth ULP at `100,000 mm`:** Forward-Z (`z_near = 40 mm`) maps `-z_cam = 100,000 mm` to `z_ndc = 0.9996` (`Δz ≈ 14.9 mm`), whereas Reverse-Z (`z_near = 2,000 mm`) maps to `z_ndc = 0.02` (`f32` step `2⁻²⁹`, `Δz ≈ 9.3 µm`).
- **`WorldXZ` relative offset:** From `[500.0, 0.0, 300.0]` (`local = [500, 300, 0]`), `@100,200` resolves to world `[600.0, 0.0, 500.0]`.
- **Gumball guards:** `22°` `Rotate(Z)` with `snap == true` rounds to `15°`, negative reach clamps to `MIN_SCALE = 0.01`, and `typed_value` returns `Ok(None)` on `"1"` and `Err` on `"0"`.

## Question and answer

**Why solve 1D axis drags via `line_line_parameters` from an immutable `start_gizmo` snapshot instead of helper planes and incremental matrices?**

??? tip "Answer"
    Helper planes fail near grazing view angles (`ray · n → 0`) even when the axis itself is perpendicular to the view ray, while multiplying per-frame matrices accumulates rounding shear and loses the initial angle. `line_line_parameters` stays conditioned whenever `|d · u| ≤ 0.97`, and `start_gizmo` computes drift-free poses with exact `15°` snapping.

## Validation

Confirm `crates/geometry` compiles cleanly on host and `wasm32-unknown-unknown` targets and passes `cargo xtest -p laika-viewer-geometry` before [Tutorial 3](tutorial-three-mesh.md).

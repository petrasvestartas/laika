# Tutorial 2 · Reverse-Z SI camera, CPlane, OSnap and 13-handle Gumball

## Goal

Build `laika-viewer-geometry` (`camera`, `projection`, `cplane`, `coords`, `snap`, `gizmo`, `gizmo_hit`, `gizmo_drag`) with a Z-up SI `OrbitCamera`, camera-anchored Infinite Reverse-Z projection, Gram-Schmidt `CPlane` frames, CAD coordinate parsing, 7-tier `OSnap`, and a 13-handle skew-ray `Gizmo`.

![Orthographic isometric pavilion with active 3D Gumball +Z handle](../screenshots/tutorials/t02.png)

## How it works

`laika-viewer-geometry` sits at `L1` and solves camera optics, construction planes, snapping, and 3D Gumball manipulation in `f64` on the CPU without `wgpu` or UI dependencies:

1. **Turntable camera (`camera.rs`):** `OrbitCamera` orbits in SI `Metres` around world `+Z` (`|pitch_rad| ≤ MAX_PITCH_RAD`, `89.4°`), matches orthographic half-height `h = d · tan(fov_y / 2)`, and keeps the world point under the cursor stationary in `zoom_at_ndc`.
2. **Anchored Reverse-Z frusta (`projection.rs`):** `view_proj_anchored` subtracts `anchor_mm` in `f64` before casting to `[f32; 16]`, mapping near depths to `1.0` and far depths toward `0.0` in both perspective (`z_ndc = z_near / (-z_cam)`) and `[-8d, +8d]` orthographic modes.
3. **Construction planes & snapping (`cplane.rs`, `coords.rs`, `snap.rs`):** `CPlane` orthonormalizes 3-point frames, `resolve_coord` evaluates `x,y`, `w`, `@`, and `r<deg` CAD tokens, and `snap_point` selects the highest-priority `(SnapKind, dist_px)` candidate inside a `12 px` aperture.
4. **13-handle Gumball (`gizmo.rs`, `gizmo_hit.rs`, `gizmo_drag.rs`):** `Gizmo` scales `13` handles (`0..=12`) by `mm_per_px` for constant screen size, `gizmo_hit.rs` tests pointer and touch rays against hubs, balls, skew-line shafts, plane tabs, and arcs, and `GizmoDrag` computes drift-free world `Xform` updates from an immutable `start_gizmo` pose.

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md) and sibling `../laika_rs`. Owns **10 files** in `crates/geometry/`:

1. `crates/geometry/Cargo.toml`
2. `crates/geometry/src/lib.rs`
3. `crates/geometry/src/camera.rs`
4. `crates/geometry/src/projection.rs`
5. `crates/geometry/src/cplane.rs`
6. `crates/geometry/src/coords.rs`
7. `crates/geometry/src/snap.rs`
8. `crates/geometry/src/gizmo.rs`
9. `crates/geometry/src/gizmo_hit.rs`
10. `crates/geometry/src/gizmo_drag.rs`

### Appending `geometry` to the root workspace

Append `"crates/geometry"`, `laika_rs` (`viewer-display`), and `laika-viewer-geometry` to root `Cargo.toml`, and re-export `geometry` in `src/lib.rs`:

```toml
# Append to [workspace].members in root Cargo.toml:
    "crates/geometry",

# Append to [workspace.dependencies]:
laika_rs = { path = "../laika_rs", default-features = false, features = ["viewer-display"] }
laika-viewer-geometry = { path = "crates/geometry" }

# Append to [dependencies] in root Cargo.toml:
laika-viewer-geometry.workspace = true
```

```rust
// Append to root src/lib.rs (not crates/*/src/lib.rs):
pub use laika_viewer_geometry as geometry;
```

## Core code walkthrough

Each code block below is a read-only excerpt that explains an idea. Type the full files in **Build**.

### Spherical Z-up turntable, cursor-pinned zoom, and bounding-sphere framing (`crates/geometry/src/camera.rs:119:176`)

Zooming toward an off-centre detail should keep that 3D point fixed under the cursor even when camera distance hits its minimum or maximum stop. `OrbitCamera` measures the cursor's offset on the target plane and shifts `target_m` by the exact clamped distance ratio `1 - d' / d`.

![Spherical Z-up OrbitCamera basis and fit_bounds framing](../screenshots/tutorials/explain-02-geometry.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 119–176 of `crates/geometry/src/camera.rs`. Type the full file in [Step 3 · `camera.rs`](#step-3-cratesgeometrysrccamerars).

```rust
--8<-- "laika_viewer/crates/geometry/src/camera.rs:119:176"
```

- **Turntable basis:** `eye_m = target_m + d · [cos(pitch)·cos(yaw), cos(pitch)·sin(yaw), sin(pitch)]` builds `(right, up, fwd)` with `|pitch_rad| ≤ MAX_PITCH_RAD` (`89.4°`). `StandardView::Top` sets `(-π/2, MAX_PITCH_RAD)` so `right` aligns with `+X` and `up` with `+Y`.
- **Cursor-pinned zoom:** `zoom_at_ndc` clamps `d' = clamp(d · clamp(scale, 0.05, 20.0), 10⁻³, 10⁵)` and shifts `target_m += (1 - d' / d) · offset`.
- **Bounding-sphere fit:** `fit_bounds` places the camera at `d = 0.88 · R / sin(min(α_v, α_h))` for bounding radius `R = max(0.5 · diagonal / 1,000, 0.05)` m, leaving a comfortable framing margin.

### Anchored Infinite Reverse-Z and scale-matched orthographic projection (`crates/geometry/src/projection.rs:8:73`)

Standard `[0, 1]` forward-Z perspective crowds nearly all floating-point exponents near `1.0`, causing coplanar CAD faces to shimmer at architectural distances. Mapping the near plane to `1.0` and `+∞` to `0.0` aligns perspective `1 / (-z_cam)` non-linearity with IEEE-754 `f32` exponent density near zero.

![Infinite Reverse-Z perspective vs scale-matched orthographic frustum](../screenshots/tutorials/explain-02-reverse-z.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 8–73 of `crates/geometry/src/projection.rs`. Type the full file in [Step 4 · `projection.rs`](#step-4-cratesgeometrysrcprojectionrs).

```rust
--8<-- "laika_viewer/crates/geometry/src/projection.rs:8:73"
```

- **`f64` camera anchor:** Subtracting `anchor_mm` from `eye_mm()` in `f64` before casting `Proj · View_anchored` to `[f32; 16]` pairs directly with rebased object translations (`p_world - anchor_mm`) under `CompareFunction::GreaterEqual`.
- **Infinite Reverse-Z perspective:** `z_near = max(0.02 · dist_mm, 0.05)` sets `w_clip = -z_cam` and `z_clip = z_near`, giving `z_ndc = z_near / (-z_cam)` (`1.0` at `z_near`, `0.02` at `target_mm`, `0.0` at `+∞`).
- **Scale-matched orthographic:** `hh = d · tan(fov_y / 2)` matches perspective scale on the target plane, while `z_e ∈ [-8d, +8d]` maps linearly to `z_ndc = (z_e + 8d) / (16d)`.

### 3-point Gram-Schmidt `CPlane`, CAD coordinates, and 7-tier `OSnap` (`crates/geometry/src/cplane.rs:65:131`, `crates/geometry/src/snap.rs:60:123`)

Drafting happens on an oriented construction plane (`CPlane`) rather than raw screen pixels. Three non-collinear points define an exact right-handed basis via Gram-Schmidt orthogonalization, and object snapping ranks nearby geometric features in screen pixels before falling back to plane intersection.

![3-point Gram-Schmidt CPlane and 12 px 7-tier OSnap priority](../screenshots/tutorials/explain-02-cplane-osnap.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 65–131 of `crates/geometry/src/cplane.rs`. Type the full file in [Step 5 · `cplane.rs`](#step-5-cratesgeometrysrccplaners).

```rust
--8<-- "laika_viewer/crates/geometry/src/cplane.rs:65:131"
```

- **Orthonormal frame:** `CPlane::from_3_points` normalizes `x_axis = unit3(x_pt - origin)`, crosses `z_axis = unit3(x_axis × (y_pt - origin))`, and sets `y_axis = z_axis × x_axis`. `intersect_ray` rejects grazing rays (`|ray_dir · z_axis| < 1.0e-6`) and unbounded hits (`t ∉ [0.0, 1.0e10]`).
- **Coordinate grammar (`coords.rs`):** `parse_coord` and `resolve_coord` evaluate `x,y[,z]` (`Local`), `wx,y[,z]` (`World`), `@dx,dy[,dz]` (`Relative` from `last_world_mm` along `CPlane` axes), and `[@]r<deg[,z]` (`Polar`).

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 60–123 of `crates/geometry/src/snap.rs`. Type the full file in [Step 7 · `snap.rs`](#step-7-cratesgeometrysrcsnaprs).

```rust
--8<-- "laika_viewer/crates/geometry/src/snap.rs:60:123"
```

- **7-tier aperture priority:** `snap_point` projects candidates into pixel space via `project_anchored_pixels` and chooses the lexicographically minimal `(SnapKind, dist_px²)` pair within `12.0 px` (`Endpoint < Vertex < Midpoint < Center < Perpendicular < Nearest < Grid`), falling back to `grid_step_mm` rounding or raw `CPlane` ray intersection.

### 13-handle Gumball frames, ray hit-testing, and skew-ray bridges (`crates/geometry/src/gizmo.rs:175:206`, `crates/geometry/src/gizmo_hit.rs:38:116`, `131:151`)

A 3D manipulator stays readable at any zoom level when its world-space geometry scales by `mm_per_px`. Splitting frame algebra (`gizmo.rs`), ray hit-testing (`gizmo_hit.rs`), and drag solvers (`gizmo_drag.rs`) keeps each stage small and testable.

![13-handle 3D Gumball layout and skew-ray closest-point bridge](../screenshots/tutorials/explain-02-gumball-skew.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 175–206 of `crates/geometry/src/gizmo.rs`. Type the full file in [Step 8 · `gizmo.rs`](#step-8-cratesgeometrysrcgizmors).

```rust
--8<-- "laika_viewer/crates/geometry/src/gizmo.rs:175:206"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 38–116 of `crates/geometry/src/gizmo_hit.rs`. Type the full file in [Step 9 · `gizmo_hit.rs`](#step-9-cratesgeometrysrcgizmo_hitrs).

```rust
--8<-- "laika_viewer/crates/geometry/src/gizmo_hit.rs:38:116"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 131–151 of `crates/geometry/src/gizmo_hit.rs`. Type the full file in [Step 9 · `gizmo_hit.rs`](#step-9-cratesgeometrysrcgizmo_hitrs).

```rust
--8<-- "laika_viewer/crates/geometry/src/gizmo_hit.rs:131:151"
```

- **Handle layout (`0..=12`):** `GizmoHandle` maps `0..=2` `Translate` shafts (`6..=96 px`), `3..=5` `Rotate` quarter-arcs (`(-u, -v)` quadrant at `96 px`), `6..=8` `Scale` balls (`48 px`), `9` `ScaleUniform` hub (`6 px`), and `10..=12` `TranslatePlane` tabs (`22..=34 px`).
- **Priority & grazing guards (`gizmo_hit.rs`):** `hit_with_scale` tests hub → scale balls → translate shafts → plane tabs → rotate arcs using `GRAB_PX = 8 px` (`TOUCH_GRAB_PX = 18 px` on touch), rejecting end-on axes (`|d · u| > 0.97`) and edge-on plane tabs (`|d · n| < 0.12`).
- **Skew-ray normal equations & closed-form drags:** `line_line_parameters` solves the `2×2` normal system minimizing `‖(line_a + s · dir_a) - (line_b + t · dir_b)‖²` whenever `aa · bb - ab² > 10⁻⁸`. `Gizmo::in_frame` conjugates local transforms around `origin_mm`, and `GizmoDrag` evaluates every frame from `start_gizmo` with `15°` angle snapping and softened scale `r^0.5 ≥ 0.01`.

## Build

### Step 1 · `crates/geometry/Cargo.toml`

Declares `laika-viewer-geometry` depending only on `laika-viewer-model`, `laika_rs`, and `serde` under workspace lints.

```toml
--8<-- "laika_viewer/crates/geometry/Cargo.toml"
```

### Step 2 · `crates/geometry/src/lib.rs`

Exposes all eight geometry submodules and re-exports `OrbitCamera`, `StandardView`, `CPlane`, `CoordInput`, `SnapConfig`, `Gizmo`, `GizmoDrag`, and `laika_rs`.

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

Defines the 13-handle constant-screen-size `Gizmo`, `0..=12` `shader_id` bijection, orthonormal basis helpers, `mm_per_px` scaling, and `in_frame` transform conjugation.

```rust
--8<-- "laika_viewer/crates/geometry/src/gizmo.rs"
```

### Step 9 · `crates/geometry/src/gizmo_hit.rs`

Implements desktop and touch ray hit-testing (`hit_handle`, `hit_handle_touch`, `hit_with_scale`), skew-line `line_line_parameters`, and `plane_hit`.

```rust
--8<-- "laika_viewer/crates/geometry/src/gizmo_hit.rs"
```

### Step 10 · `crates/geometry/src/gizmo_drag.rs`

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

All six unit tests (`cursor_pinned_zoom_preserves_world_point_on_target_plane`, `reverse_z_maps_target_between_zero_and_one`, `gram_schmidt_cplane_round_trips_and_rejects_collinear_points`, `parses_world_relative_and_polar_coordinates_accurately`, `endpoint_beats_midpoint_inside_aperture`, `all_13_handles_hit_test_and_solve_drags_snap_and_typed_transforms`) and the `lib.rs` doc-test pass.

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

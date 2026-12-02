# Tutorial 2 · Reverse-Z SI camera, CPlane, OSnap and 13-handle Gumball

## Goal

Build the pure-CPU `laika-viewer-geometry` crate (`camera`, `projection`, `cplane`, `coords`, `snap`, `gizmo`, and `gizmo_drag`) implementing a Z-up SI-metre turntable `OrbitCamera`, camera-anchored Infinite Reverse-Z perspective and scale-matched orthographic matrices, 3-point Gram-Schmidt `CPlane` frames, CAD coordinate parsing, 7-tier screen-space `OSnap`, and a constant-screen-size 13-handle 3D Gumball hit-tester and closed-form drag solver.

![Scale-matched Orthographic isometric pavilion with active 3D Gumball +Z handle at the primary timber beam](../screenshots/tutorials/t02.png)

## How it works

Interactive 3D CAD navigation and direct manipulation rest on four tightly coupled geometric problems—none of which require a GPU driver or windowing toolkit to formulate or test:

1. **Singularity-free Z-up turntable kinematics (`camera.rs`):** Rather than accumulating an unconstrained quaternion that rolls the horizon sideways as the user orbits, an architectural turntable parameterizes the eye on a sphere of SI radius `distance_m` around `target_m` using azimuth `yaw_rad` around world `+Z` and elevation `pitch_rad` clamped to `±MAX_PITCH_RAD` (`±1.560_324_3 rad ≈ ±89.4°`). Matching the orthographic frustum half-height `h = d · tan(fov_y / 2)` to the perspective cone width at `target_m` ensures toggling Perspective and Orthographic preserves exact on-screen scale, while translating `target_m` by `(1 - k_actual) · Δ` during scroll-zoom pins the 3D point beneath the cursor across both projection modes.
2. **Camera-anchored Infinite Reverse-Z projection (`projection.rs`):** Subtracting an `f64` world `anchor_mm` from `eye_mm()` *before* building the column-major `[f32; 16]` view-projection matrix eliminates `f32` catastrophic cancellation at kilometre coordinates. Mapping near-plane depth to `z_ndc = 1` and infinity to `z_ndc = 0` via `z_ndc = z_near / (-z_cam)` with dynamic `z_near = 0.02 · d` places the orbit target at `z_ndc = 0.02` at every zoom scale—aligning `1 / (-z_cam)` perspective falloff with IEEE-754 `f32`'s cascading binary exponents near `0.0` so `0.3 mm` joinery plates never z-fight `100 m` away.
3. **Orthonormal construction planes, CAD coordinate expressions, and 7-tier `OSnap` (`cplane.rs`, `coords.rs`, `snap.rs`):** Every 2D mouse pick or typed coordinate (`100,200`, `w100,200,0`, `@50,-20`, `@120<45`) resolves against a right-handed `CPlane` (`WorldXY`, `WorldXZ`, `WorldYZ`, or a custom 3-point Gram-Schmidt plane). During point picking, `snap_point` projects geometric candidates into anchored viewport pixels and selects the lexicographically smallest `(SnapKind, dist_px)` pair within a `12 px` screen aperture (`Endpoint > Vertex > Midpoint > Center > Perpendicular > Nearest > Grid`).
4. **Constant-screen-size 13-handle Gumball & skew-ray solver (`gizmo.rs`, `gizmo_drag.rs`):** Multiplying CSS-pixel handle dimensions (`ARM = 96 px`, `BALL_AT = 48 px`, `HUB = 6 px`) by `mm_per_px` keeps all `13` handles (`0..=12`) invariant in screen size. Axis translation and scaling solve the `2 × 2` normal equations for the closest bridge between skew 3D lines (`s* = (b·e - c·d) / (a·c - b²)`), while `GizmoDrag` computes a single closed-form world `Xform` (`T(o) · B · M · Bᵀ · T(-o)`) relative to immutable grab-start state so 60 fps gestures never accumulate floating-point drift.

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md) and the sibling `../laika_rs` kernel repository cloned during workspace bootstrap. This chapter owns **9 files** in `crates/geometry/`:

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

Append `"crates/geometry"` along with `laika_rs` (`default-features = false, features = ["viewer-display"]`, which keeps the geometry kernel `wasm32`-compatible without native filesystem I/O) and `laika-viewer-geometry` to your root `Cargo.toml`, and re-export `geometry` in `src/lib.rs`:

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

![Spherical Z-up OrbitCamera basis and bounding-sphere fit_bounds framing](../screenshots/tutorials/explain-02-geometry.png)

```rust
--8<-- "laika_viewer/crates/geometry/src/camera.rs:119:176"
```

`OrbitCamera` represents the eye in spherical coordinates around `target_m`:
`eye_m = target_m + d · [cos(pitch) · cos(yaw), cos(pitch) · sin(yaw), sin(pitch)]`
and builds its right-handed camera basis `(right, up, fwd)` from `fwd = normalize3(target_m - eye_m)`, `right = normalize3(fwd × [0, 0, 1])`, and `up = normalize3(right × fwd)`. Clamping `pitch_rad` to `[-MAX_PITCH_RAD, +MAX_PITCH_RAD]` (`MAX_PITCH_RAD = 1.560_324_3 rad ≈ 89.4°`) keeps `fwd` at least `0.6°` away from `[0, 0, ±1]` so `fwd × [0, 0, 1]` never degenerates to `[0, 0, 0]`. That same non-degeneracy explains the six `StandardView` presets in `set_standard_view`:

- **`Isometric` (`yaw = -2π/3`, `pitch = π/6`):** Places the eye `120°` clockwise from `+X` toward `-Y` and `30°` above the horizon.
- **`Top` (`yaw = -π/2`, `pitch = MAX_PITCH_RAD`):** Nudging the zenith view `0.6°` toward `-Y` gives `fwd` a tiny `+Y` horizontal component, so `fwd × [0, 0, 1]` aligns `right` cleanly with world `+X` and `up = right × fwd` with world `+Y` (standard plan orientation) without hitting the north-pole singularity.
- **`Front` (`-π/2, 0`), `Right` (`0, 0`), `Back` (`+π/2, 0`), and `Left` (`π, 0`):** Align the eye with `-Y`, `+X`, `+Y`, and `-X` at zero elevation (`+Z` up on screen).

Three closed-form invariants govern `pan_pixels`, `zoom_at_ndc`, and `fit_bounds`:

- **Pixel-exact panning (`pan_pixels`):** At distance `d`, the viewport height `vh` spans `2 · d · tan(fov_y / 2)` metres (`metres_per_px`). Because screen `+Y` points downward while camera `up` points upward, dragging the pointer by `(dx_px, dy_px)` keeps the grabbed 3D point glued to the cursor by shifting `target_m += (-dx_px · right + dy_px · up) · metres_per_px`.
- **Fixed-point proof for `zoom_at_ndc`:** At normalized device coordinates `(ndc_x, ndc_y) ∈ [-1, 1]²`, the ray through the cursor pierces the plane through `t = target_m` perpendicular to `fwd` at `P(t, d) = t + Δ(d)`, where `Δ(d) = d · tan(fov_y / 2) · (ndc_x · aspect · right + ndc_y · up)` is homogeneous of degree `1` in `d`. Scaling `d` to `d' = clamp(d · clamp(scale, 0.05, 20.0), 10⁻³, 10⁵)` with effective ratio `k_actual = d' / d` shrinks the offset to `Δ(d') = k_actual · Δ(d)`. Enforcing `P(t', d') = P(t, d)` gives:
  `t' + k_actual · Δ(d) = t + Δ(d)  ⟹  t' = t + (1 - k_actual) · Δ(d)`.
  Computing `k_actual` *after* clamping `d'` to `[10⁻³ m, 10⁵ m]` guarantees that if the user scrolls against the `1 mm` or `100 km` distance stops, `k_actual` becomes `1.0` and `target_m` stops translating.
- **Bounding-sphere framing (`fit_bounds`):** Given a valid millimetre `AABB` of half-diagonal radius `R = max(0.5 · diagonal / 1,000, 0.05)` m, the narrower frustum half-angle across vertical `α_v = fov_y / 2` and horizontal `α_h = atan(tan(α_v) · max(aspect, 0.1))` is `α = max(min(α_v, α_h), 0.05)`. Tangent geometry places a sphere of radius `R` inside a cone of half-angle `α` at center distance `R / sin(α)` (not `R / tan(α)`, which would clip the sphere's front cap); multiplying by `0.88` (`d = 0.88 · R / sin(α)`) tightens loose box-corner slack to leave an even ≈ 15% breathing margin around rectangular solids.

### Anchored Infinite Reverse-Z and scale-matched orthographic projection (`crates/geometry/src/projection.rs:8:73`)

![Infinite Reverse-Z perspective vs scale-matched orthographic frustum and cursor-pinned zoom](../screenshots/tutorials/explain-02-reverse-z.png)

```rust
--8<-- "laika_viewer/crates/geometry/src/projection.rs:8:73"
```

`view_proj_anchored` constructs a column-major `[f32; 16]` `Proj · View_anchored` matrix for geometry already rebased around `anchor_mm`. Subtracting `anchor_mm` from `self.eye_mm()` in `f64` (`eye_rel`) before computing `-dot3(right, eye_rel)`, `-dot3(up, eye_rel)`, and `-dot3(back, eye_rel)` with `back = -fwd` maps any rebased point `p_rel = p_world - anchor_mm` into right-handed eye coordinates where points in front of the camera satisfy `z_cam = back · (p_rel - eye_rel) < 0`.

Both projection branches emit WebGPU `[0, 1]` **Reverse-Z** depth (`1.0` near, `0.0` far, tested with `CompareFunction::GreaterEqual`):

- **Infinite Reverse-Z Perspective (`orthographic == false`):** With focal scale `f = 1 / tan(fov_y / 2)` and dynamic near plane `z_near = max(dist_mm · NEAR_FRACTION, 0.05)` (`NEAR_FRACTION = 0.02`), column `2` writes `w_clip = -z_cam` and column `3` writes `z_clip = z_near`, producing:
  `z_ndc = z_clip / w_clip = z_near / (-z_cam)`.
  At `-z_cam = z_near`, `z_ndc = 1.0`; at the orbit target `-z_cam = d`, `z_ndc = 0.02` regardless of whether `d` is `50 mm` or `500 m`; and as `-z_cam → +∞`, `z_ndc → 0.0` with zero far-plane clipping. Because IEEE-754 `f32`'s binary exponent decrements every power of two as `z_ndc → 0`, `z_near / (-z_cam)` cancels `1 / (-z_cam)` perspective compression across the entire scene.
- **Scale-matched Reverse-Z Orthographic (`orthographic == true`):** Using `hh = max(ortho_half_height_mm(), 10⁻³)` and `hw = hh · safe_aspect`, eye-space `z_e = z_cam` runs from `-8d` (far ahead of the eye along `+fwd`) through `-d` (the orbit target) and `0` (the eye) to `+8d` (behind the eye along `+back`, preventing tall isometric roofs extending behind `eye_mm` from clipping). Setting `z_near = -8d`, `z_far = +8d`, and `span = 16d` maps `z_e ∈ [-8d, +8d]` linearly to:
  `z_ndc = (z_e + 8d) / (16d) ∈ [0.0, 1.0]`
  (`z_ndc = 1.0` at the near bound `+8d`, `0.4375` at the target `-d`, and `0.0` at the far bound `-8d`), sharing the exact same `GreaterEqual` depth pipeline as Perspective. Meanwhile, `screen_ray_mm` unprojects `(ndc_x, ndc_y)` into `(eye_mm + ndc_x · hw · right + ndc_y · hh · up, fwd)` in Orthographic mode and `(eye_mm, normalize3(fwd + ndc_x · aspect · tan(fov_y / 2) · right + ndc_y · tan(fov_y / 2) · up))` in Perspective mode.

### 3-point Gram-Schmidt `CPlane`, CAD coordinates, and 7-tier `OSnap` (`crates/geometry/src/cplane.rs:65:131`, `crates/geometry/src/snap.rs:60:122`)

![3-point Gram-Schmidt CPlane coordinates and 12 px 7-tier OSnap priority](../screenshots/tutorials/explain-02-cplane-osnap.png)

```rust
--8<-- "laika_viewer/crates/geometry/src/cplane.rs:65:131"
```

A construction plane (`CPlane`) defines a local right-handed frame `(origin_mm, x_axis, y_axis, z_axis)` with `x_axis × y_axis = z_axis` (`world_xy` has `z = +Z`; front elevation `world_xz` maps local `(u, v)` to `(X, Z)` so `z = x × y = [0, -1, 0]`; right elevation `world_yz` maps `(u, v)` to `(Y, Z)` so `z = [1, 0, 0]`). `CPlane::from_3_points(origin, x_pt, y_pt)` validates all three points with `ensure_bounded_mm`, normalizes `x_axis = unit3(x_pt - origin)` (`‖ux‖ > 10⁻⁹`), crosses `z_axis = unit3(x_axis × (y_pt - origin))` (rejecting collinear triples via `Error::invalid`), and completes the orthogonal in-plane axis `y_axis = z_axis × x_axis`. Because `R = [x_axis, y_axis, z_axis]` is orthonormal (`R⁻¹ = Rᵀ`), `local_to_world` and `world_to_local` invert each other to machine precision. For mouse picking on the construction grid, `CPlane::intersect_ray` evaluates `t = ((origin_mm - ray_origin) · z_axis) / (ray_dir · z_axis)`, rejecting horizon-grazing rays where `|ray_dir · z_axis| < GRAZING_DOT_MIN` (`1.0e-6`, `≈ 0.00006°`) and restricting hits to forward bounded rays `t ∈ [0.0, 1.0e10]`.

On top of `CPlane`, `coords.rs` parses compact CAD tokens into `CoordInput` and resolves them via `resolve_coord`: bare `x,y[,z]` (`Local`) evaluates `cplane.local_to_world([x, y, z])` (with omitted `z = 0.0`), `w`-prefixed `wx,y[,z]` (`World`) bypasses the `CPlane` directly into world millimetres, `@`-prefixed `@dx,dy[,dz]` (`Relative`) projects `last_world_mm` (or `cplane.origin_mm`) into CPlane-local space via `world_to_local` before adding `duvw` along the active `CPlane` axes, and `[@]r<deg[,z]` (`Polar`) offsets `(r · cos θ, r · sin θ, z)` in the `CPlane` relative to `last_world_mm` when present (or `[0, 0, 0]` otherwise).

```rust
--8<-- "laika_viewer/crates/geometry/src/snap.rs:60:122"
```

When snapping to scene geometry, `snap_point` anchors `mvp = camera.view_proj_anchored(aspect, anchor)` at `anchor = camera.target_mm()`, projects each 3D `SnapCandidate` into CSS pixels via `project_anchored_pixels` (discarding behind-eye points with `cw ≤ 10⁻⁶`), and compares `(cand.kind, dist_px) < (k, d)` for candidates within `aperture_px` (`12.0 px` default). Because `SnapKind` orders its 7 tiers from sharpest topological locus to coarsest fallback (`Endpoint = 0`, `Vertex = 1`, `Midpoint = 2`, `Center = 3`, `Perpendicular = 4`, `Nearest = 5`, `Grid = 6`—paired with badge labels `"End"`, `"Vtx"`, `"Mid"`, `"Cen"`, `"Perp"`, `"Near"`, `"Grid"`), a curve `Endpoint` `11 px` away deterministically wins over a `Midpoint` `1 px` away, while equal-tier candidates break ties by Euclidean pixel distance. When no candidate falls inside `12 px`, `snap_point` intersects the cursor ray with `cplane` and rounds local `(u, v)` to `grid_step_mm` (`SnapKind::Grid`) when `grid_snap` is enabled, or returns the exact plane hit (`SnapKind::Nearest`).

### 13-handle constant-screen-size Gumball and skew-ray drag math (`crates/geometry/src/gizmo.rs:193:248`, `crates/geometry/src/gizmo.rs:264:270`)

![13-handle constant-screen-size 3D Gumball anatomy and skew-ray closest-point bridge](../screenshots/tutorials/explain-02-gumball-skew.png)

```rust
--8<-- "laika_viewer/crates/geometry/src/gizmo.rs:193:248"
```

```rust
--8<-- "laika_viewer/crates/geometry/src/gizmo.rs:264:270"
```

`Gizmo` maps all `13` manipulation handles bijectively onto shader/mesh IDs `0..=12` (`GizmoHandle::shader_id` / `from_shader_id`):

- **`0..=2` · `Translate(X | Y | Z)`:** Arrow shafts spanning `[HUB · s, ARM · s]` (`6..=96 px`) along `+X`, `+Y`, `+Z`.
- **`3..=5` · `Rotate(X | Y | Z)`:** Quarter-circle arcs of radius `ARM · s` (`96 px`) tucked into the negative `(-u, -v)` quadrant (`rel · u < 0` and `rel · v < 0`) of each axis's normal plane so rotation arcs never collide with the positive-quadrant shafts, scale balls, or plane squares.
- **`6..=8` · `Scale(X | Y | Z)`:** Axis scale handles positioned halfway up each shaft at `BALL_AT · s` (`48 px`).
- **`9` · `ScaleUniform`:** Central hub at `origin_mm` (`HUB = 6 px`, expanded to `0.65 · r_px` on touch).
- **`10..=12` · `TranslatePlane(X | Y | Z)`:** Planar slide squares normal to `X` (`YZ`), `Y` (`XZ`), and `Z` (`XY`) spanning `[PLANE_MIN, PLANE_MAX] · s` (`22..=34 px`) in the `(+u, +v)` quadrant.

Here `s = mm_per_px(cam, vh_px)` converts CSS pixels to world millimetres at `origin_mm` (`2 · depth · tan(fov_y / 2) / vh` in Perspective, `2 · ortho_half_height_mm() / vh` in Orthographic), while `hit_handle` (`GRAB_PX = 8.0 px`) and `hit_handle_touch` (`TOUCH_GRAB_PX = 18.0 px`, which also widens planar square bounds by `pad = 0.45 · (r_px - GRAB_PX) = 4.5 px`) test handles in priority order with grazing guards (`|d · u| ≤ 0.97` on shafts/balls, `|d · n| ≥ 0.12` on planes).

To hit-test and drag a 1D axis `L₁(s) = p + s · u` with a 3D cursor ray `L₂(t) = q + t · v`, `line_line_parameters` minimizes the squared length of the bridge vector `‖(p - q) + s · u - t · v‖²` (`w₀ = p - q`). Setting `∂/∂s = 0` and `∂/∂t = 0` yields the `2 × 2` normal system `(a · s - b · t = -d, -b · s + c · t = e)` where `a = u · u`, `b = u · v`, `c = v · v`, `d = u · w₀`, and `e = v · w₀`. When `denom = a · c - b² = ‖u × v‖² > 10⁻⁸`, Cramer's rule gives the closest-point parameters:
`s* = (b · e - c · d) / (a · c - b²)`,  `t* = (a · e - b · d) / (a · c - b²)`.

Whenever a local rotation or axis scale `M` is solved in the Gumball's orthonormal basis `B = [x, y, z]` (`World`, `Object` extracted via Gram-Schmidt `basis_from_xform`, or `CPlane`) around pivot `o = origin_mm`, `Gizmo::in_frame` conjugates `M` into world space via `T(o) · B · M · Bᵀ · T(-o)`. In `gizmo_drag.rs`, `GizmoDrag` evaluates every frame from immutable grab-start anchors: `Rotate` wraps `Δθ` via `sin(Δθ).atan2(cos(Δθ))` and snaps to `15°` (`π / 12`) when `snap == true`; `Scale` and `ScaleUniform` apply square-root softening `r^0.5` (`SCALE_SOFTENING = 0.5`) clamped at `MIN_SCALE = 0.01` so dragging through the origin never singularizes object matrices; and `typed_value` + `typed_transform` commit exact numeric `mm`, `deg`, or positive `factor` inputs.

## Build

### Step 1 · `crates/geometry/Cargo.toml`

`crates/geometry/Cargo.toml` links `laika-viewer-model`, `laika_rs`, and `serde` under workspace lints—keeping camera, snapping, and Gumball math pure CPU code with zero GPU or UI dependencies.

```toml
--8<-- "laika_viewer/crates/geometry/Cargo.toml"
```

### Step 2 · `crates/geometry/src/lib.rs`

`lib.rs` exposes the seven geometry modules alongside flat re-exports of `OrbitCamera`, `StandardView`, `CPlane`, `CoordInput`, `SnapConfig`, `Gizmo`, `GizmoDrag`, and `laika_rs` so downstream crates share one consistent kernel version.

```rust
--8<-- "laika_viewer/crates/geometry/src/lib.rs"
```

### Step 3 · `crates/geometry/src/camera.rs`

`camera.rs` implements the SI-metre Z-up `OrbitCamera`: spherical `eye_m()`/`eye_mm()` evaluation, pole-clamped `orbit` (`MAX_PITCH_RAD = 1.560_324_3`, `89.4°`), orthonormal `(right, up, fwd)` `basis()`, scale-matched `ortho_half_height_mm()`, pixel-exact `pan_pixels`, fixed-point cursor-pinned `zoom_at_ndc`, all six `StandardView` presets (`Isometric`, `Top`, `Front`, `Right`, `Back`, `Left`), and bounding-sphere `fit_bounds` (`0.88 · R / sin α`).

```rust
--8<-- "laika_viewer/crates/geometry/src/camera.rs"
```

### Step 4 · `crates/geometry/src/projection.rs`

`projection.rs` builds the camera-anchored column-major `[f32; 16]` `view_proj_anchored` matrix—pairing dynamic Infinite Reverse-Z perspective (`NEAR_FRACTION = 2.0e-2`, `z_ndc = z_near / (-z_cam)`) with symmetric `[-8d, +8d]` scale-matched Reverse-Z orthographic projection (`z_ndc = (z_e + 8d) / (16d)`)—and unprojects NDC screen coordinates into world millimetre rays via `screen_ray_mm`.

```rust
--8<-- "laika_viewer/crates/geometry/src/projection.rs"
```

### Step 5 · `crates/geometry/src/cplane.rs`

`cplane.rs` defines right-handed `CPlane` construction frames (`world_xy`, `world_xz`, `world_yz`, and `from_3_points` using Gram-Schmidt cross-product orthonormalization that rejects coincident or collinear inputs), invertible `local_to_world` / `world_to_local` transforms, and `intersect_ray` guarded by `GRAZING_DOT_MIN = 1.0e-6` and forward range `t ∈ [0.0, 1.0e10]`.

```rust
--8<-- "laika_viewer/crates/geometry/src/cplane.rs"
```

### Step 6 · `crates/geometry/src/coords.rs`

`coords.rs` parses CAD coordinate tokens (`parse_coord`) across four modes—`CPlane`-local `x,y[,z]`, `w`-prefixed `World`, `@`-prefixed `CPlane`-local `Relative`, and `r<deg[,z]` `Polar`—and resolves them into `ensure_bounded_mm`-checked world millimetres (`resolve_coord`) against the active `CPlane` and optional `last_world_mm` reference point.

```rust
--8<-- "laika_viewer/crates/geometry/src/coords.rs"
```

### Step 7 · `crates/geometry/src/snap.rs`

`snap.rs` implements the 7-tier screen-space `OSnap` resolver (`SnapKind`: `Endpoint`, `Vertex`, `Midpoint`, `Center`, `Perpendicular`, `Nearest`, `Grid`). `project_anchored_pixels` projects world millimetre candidates through the camera-anchored clip matrix, and `snap_point` selects the lexicographically minimal `(SnapKind, dist_px)` candidate inside `config.aperture_px` (`12 px` default), falling back to `CPlane` grid rounding (`SnapKind::Grid`) or raw ray-plane hit (`SnapKind::Nearest`).

```rust
--8<-- "laika_viewer/crates/geometry/src/snap.rs"
```

### Step 8 · `crates/geometry/src/gizmo.rs`

`gizmo.rs` defines the 13-handle constant-screen-size 3D Gumball (`ARM = 96 px`, `BALL_AT = 48 px`, `HUB = 6 px`, `PLANE_MIN..=PLANE_MAX = 22..=34 px`), its `0..=12` `shader_id` bijection, `GizmoAlign` frames (`orthonormal_basis`, `basis_from_xform`), conjugated local transforms `in_frame` (`T(o) · B · M · Bᵀ · T(-o)`), skew-ray solver `line_line_parameters`, and grazing-guarded desktop (`GRAB_PX = 8 px`) and mobile touch (`TOUCH_GRAB_PX = 18 px`) ray hit-testing.

```rust
--8<-- "laika_viewer/crates/geometry/src/gizmo.rs"
```

### Step 9 · `crates/geometry/src/gizmo_drag.rs`

`gizmo_drag.rs` solves drift-free closed-form gestures (`begin_drag`, `update_delta`) from immutable grab-start anchors across skew-ray axis translations, planar slides, `15°`-snappable `atan2`-wrapped rotations, softened non-singular axis and view-facing uniform scales (`SCALE_SOFTENING = 0.5`, `MIN_SCALE = 0.01`), plus validated numeric entry (`typed_value`, `typed_transform`).

```rust
--8<-- "laika_viewer/crates/geometry/src/gizmo_drag.rs"
```

## Run and observe

Lint, run the native `laika-viewer-geometry` unit and doc tests, and verify `wasm32-unknown-unknown` compilation:

```sh
cargo clippy -p laika-viewer-geometry --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-geometry
cargo check -p laika-viewer-geometry --target wasm32-unknown-unknown
```

All six unit tests execute cleanly: `cursor_pinned_zoom_preserves_world_point_on_target_plane`, `reverse_z_maps_target_between_zero_and_one`, `gram_schmidt_cplane_round_trips_and_rejects_collinear_points`, `parses_world_relative_and_polar_coordinates_accurately`, `endpoint_beats_midpoint_inside_aperture`, and `all_13_handles_hit_test_and_solve_drags_snap_and_typed_transforms`.

## Predict and try

Before running the targeted test filters below, calculate predictions for three geometric scenarios:

1. **Depth buffer resolution at `d = 100 m` (`100,000 mm`):** Compare a conventional `[0, 1]` forward-Z perspective matrix with fixed `z_near = 40 mm` (`z_ndc = 1 - z_near / (-z_cam)`) against `projection.rs`'s dynamic Infinite Reverse-Z (`z_near = 0.02 · d`, `z_ndc = z_near / (-z_cam)`). How many millimetres wide is `1 ULP` of `f32` depth at `-z_cam = 100,000 mm` in each scheme?
2. **`CPlane`-relative coordinate entry on tilted planes:** If the active `CPlane` is `CPlane::world_xz()` and `last_world_mm` is `Some([500.0, 0.0, 300.0])`, what world `[X, Y, Z]` point does `resolve_coord(parse_coord("@100,200")?, &CPlane::world_xz(), Some([500.0, 0.0, 300.0]))` produce?
3. **Gumball `15°` rotation snap, scale floor, and no-op `typed_value`:** In `gizmo_drag.rs`, what angle does a `22°` `Rotate(Z)` drag snap to when `snap == true`, what factor does `Scale(X)` clamp to when dragged across the origin to `-2 · BALL_AT`, and what do `typed_value(GizmoHandle::ScaleUniform, "1")` versus `"0"` return?

Run the projection, coordinate, and Gumball test filters to verify:

```sh
cargo xtest -p laika-viewer-geometry -- reverse_z_maps_target_between_zero_and_one --nocapture
cargo xtest -p laika-viewer-geometry -- parses_world_relative_and_polar_coordinates_accurately --nocapture
cargo xtest -p laika-viewer-geometry -- all_13_handles_hit_test_and_solve_drags_snap_and_typed_transforms --nocapture
```

- **Forward-Z `≈ 14.9 mm` quantization vs Reverse-Z `9.3 µm` precision:** Under forward-Z, `-z_cam = 100,000 mm` maps to `z_ndc = 1 - 40 / 100,000 = 0.9996` inside `[0.5, 1.0)`, where `f32` has `1 ULP = 2⁻²⁴ ≈ 5.96 × 10⁻⁸`. Differentiating `z_ndc` gives eye-space step `Δz ≈ (z_cam² / z_near) · ULP = (10¹⁰ / 40) · 2⁻²⁴ ≈ 14.9 mm`—causing `10 mm` steel gusset plates to violently z-fight! Under `OrbitCamera`'s Infinite Reverse-Z, `z_near = 0.02 · d = 2,000 mm` maps the target to `z_ndc = 0.02 ∈ [2⁻⁶, 2⁻⁵)`, where `f32`'s step shrinks to `2⁻²⁹ ≈ 1.86 × 10⁻⁹`, giving `Δz = (100,000 / 0.02) · 2⁻²⁹ ≈ 0.0093 mm = 9.3 µm` (`1,600×` finer!).
- **`WorldXZ` relative offset:** On `WorldXZ`, `x_axis = [1, 0, 0]` and `y_axis = [0, 0, 1]`, so `[500, 0, 300]` has local coordinates `[500, 300, 0]`. Adding `@100,200` gives local `[600, 500, 0]`, which maps back to world `[600.0, 0.0, 500.0]`.
- **Closed-form Gumball guards:** `(22° / 15°).round() * 15° = 1.0 * 15° = 15°`; negative axis reach `r = -2.0 ≤ 0` clamps in `softened(r)` to `MIN_SCALE = 0.01`; and `typed_value` returns `Ok(None)` for the multiplicative identity `"1"` while rejecting `"0"` with `Err("scale wants a factor above zero")`.

## Question and answer

**Why does `Gizmo` solve 1D axis drags via skew-ray normal equations (`line_line_parameters`) relative to an immutable `start_gizmo` snapshot instead of intersecting a helper plane or multiplying per-frame incremental matrices?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Consider two failure modes during a 60 fps mouse drag along the `+X` shaft: (1) if you intersect the cursor ray with an arbitrary helper plane containing `+X` (such as `XY`), viewing near `pitch = 0°` makes the ray nearly parallel to `XY` (`ray · n → 0`), shooting the intersection to infinity even though the `+X` shaft itself is perpendicular to the view ray (`|d · X| = 0`); and (2) if each frame multiplies `entity_xform = delta_frame * entity_xform`, 600 frames of floating-point rounding shear orthonormal rotation columns and make toggling `Shift` (`15°` snap) mid-drag impossible because the original angle is lost.

    **The answer:** Minimizing `‖(p + s · u) - (q + t · v)‖²` directly between the 3D axis line and the cursor ray depends only on `denom = ‖u × v‖² = 1 - (d · u)²`, remaining well-conditioned from *every* camera elevation as long as the user is not looking straight down the shaft (`|d · u| ≤ 0.97`). Pairing `s* = (b · e - c · d) / (a · c - b²)` with an immutable grab-start `GizmoDrag` snapshot produces an exact, drift-free world `Xform` at every cursor position and lets `Shift` snap cleanly to exact `15°` increments from the initial pose.

## Validation

Confirm before advancing to [Tutorial 3](tutorial-three-mesh.md) that:

- `crates/geometry/Cargo.toml` compiles cleanly on both host and `wasm32-unknown-unknown` targets while depending only on `laika-viewer-model`, `laika_rs`, and `serde`.
- Perspective and Orthographic projections share Reverse-Z depth ordering (`z_ndc ∈ (0, 1)` at `target_mm`), cursor-pinned zoom holds the target-plane point stationary to `< 10⁻⁶ mm`, `CPlane::from_3_points` rejects collinear triples, `snap_point` enforces the 7-tier `OSnap` hierarchy within `12 px`, and all `13` Gumball handles round-trip `0..=12` shader IDs, ray hits, and closed-form drags.

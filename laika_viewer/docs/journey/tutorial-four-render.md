# Tutorial 4 · WebGPU Reverse-Z studio passes, analytical edge anti-aliasing, Potree EDL splats, CPlane grid and Arctic GTAO

## Goal

Build the core passes and seven WGSL studio shaders of `laika-viewer-render` for camera-rebased Reverse-Z solids, analytical pixel-square edge ribbons, world-spaced Potree EDL splats, multi-plane `R16Float` section caps, the `123`-line `CPlane` grid, `Arctic` GTAO, and the `4×` MSAA Gumball.

![McNeel Rhino3D-style Arctic GTAO crease and floor contact shadows over a bicubic NURBS wave canopy, revolved NURBS vessel, cylindrical BRep columns, and finite CPlane grid](../screenshots/tutorials/t04.png)

> **Preview note:** [Tutorial 5](tutorial-five-picking.md) connects offscreen `RGBA8` PNG readback (`target/tutorial-05-pick.png`) and `19×19` `Rg32Uint` picking; [Tutorial 8](tutorial-eight-commands.md) and [Tutorial 9](tutorial-nine-ui.md) drive these passes interactively.

## How it works

`RenderDevice` clamps buffer limits to `256 MiB` for native and browser WebGPU parity, and a 6-stage Reverse-Z frame graph renders over a shared color target and one `Depth32Float` attachment cleared to `0.0` (`CompareFunction::GreaterEqual`, `z_ndc = 1.0` near, `0.0` far):

- **Stage 1 (`SceneGpu::draw_base_pass`):** Clears color and `Depth32Float` (`0.0`), draws the `123`-instance `CPlane` grid (`grid.wgsl`, `depth_write = false` so floor pixels remain at `z == 0.0`), then opaque triangles (`mesh.wgsl`, zero polygon depth bias), then translucent or `XRay` surfaces (`depth_write = false`, alpha-blended).
- **Stage 2 (`SectionPass::encode_caps`):** Accumulates `-1/+1` closed-solid ray crossings per active clip plane (`0..6`) into offscreen `R16Float` `counts_tex` (`clip.wgsl` `vs_count`/`fs_count`), then resolves hatched caps (`fs_cap`) with `@builtin(frag_depth) = z_ndc` into `Depth32Float` before ambient occlusion runs.
- **Stage 3 (`SsaoPass::encode`):** Detaches the hardware depth attachment so `ssao.wgsl` reads smooth solid and cap `Depth32Float` at `@group(0) @binding(0)` without a WebGPU read/write hazard, evaluating half-DPR `R8Unorm` Jimenez GTAO (`z > 0`), 3D floor contact rays (`z ≤ 0`), bilateral `ping` → `pong` filtering, and exterior-only (`zc ≤ 0`) silhouettes.
- **Stage 4 (`SectionPass::encode_points_edl`):** Rasterizes integer-snapped Potree splats (`alpha = 1.0`) and ringed CAD points (`alpha = 0.5`) via `point.wgsl` into isolated `cloud_color_tex` and `cloud_depth_tex` after SSAO, then composites scale-invariant logarithmic Eye-Dome Lighting (`clip.wgsl` `fs_edl`) into main color and depth.
- **Stage 5 (`SceneGpu::encode_overlay_pass`):** Detaches hardware depth again to bind `Depth32Float` read-only as `scene_depth`, drawing `9`-vertex `ribbon.wgsl` curves, creases, and `12 px` SDF arrowheads against 2-tap screen-affine plane depth (`plane_z`).
- **Stage 6 (`SceneGpu::draw_gizmo_pass`):** Renders the 13-handle 3D Gumball (`gizmo.wgsl`) into a cropped, `64 px`-aligned, `2×`-supersampled `4× MSAA` tile with private `Depth32Float` (`Clear(0.0)`), then un-premultiplies and composites the resolved tile over the viewport.

![6-stage WebGPU frame attachment and Reverse-Z Depth32Float evolution](../screenshots/tutorials/explain-04-render.png)

## Prerequisites and owned files

Requires [Tutorial 2](tutorial-two-geometry.md) (`OrbitCamera`, `CPlane`, `Gizmo`) and [Tutorial 3](tutorial-three-mesh.md) (`GpuVertex`, `InstanceRow`, `StrokeSegment`, `MarkerDot`, `AnchorRebase`, octahedral codecs). This chapter owns **18 files** in `crates/render/`:

1. `crates/render/Cargo.toml`
2. `crates/render/src/device.rs`
3. `crates/render/src/shaders/mesh.wgsl`
4. `crates/render/src/shaders/ribbon.wgsl`
5. `crates/render/src/shaders/point.wgsl`
6. `crates/render/src/shaders/grid.wgsl`
7. `crates/render/src/shaders/clip.wgsl`
8. `crates/render/src/shaders/ssao.wgsl`
9. `crates/render/src/shaders/gizmo.wgsl`
10. `crates/render/src/shaders.rs`
11. `crates/render/src/pipelines.rs`
12. `crates/render/src/pass_util.rs`
13. `crates/render/src/widget_mesh.rs`
14. `crates/render/src/packet.rs`
15. `crates/render/src/gizmo_gpu.rs`
16. `crates/render/src/scene_gpu.rs`
17. `crates/render/src/clip.rs`
18. `crates/render/src/ssao.rs`

### Append-only checkpoint slice (`Stage 04`)

Append `crates/render` and its workspace dependencies to root `Cargo.toml`, write the 10-module Stage 04 `crates/render/src/lib.rs` stub ([Tutorial 5](tutorial-five-picking.md) adds the remaining 6 picking, snapshot, and diagram modules), and re-export `render` from `src/lib.rs`:

```toml
# Append to [workspace].members in Cargo.toml:
    "crates/render",
# Append to [workspace.dependencies]:
laika-viewer-render = { path = "crates/render" }
wgpu = "29.0"
pollster = "0.4"
png = "0.17"
ab_glyph = "0.2"
# Append to [dependencies]:
laika-viewer-render.workspace = true
```

```rust
// Initial crates/render/src/lib.rs for Stage 04 (expanded to all 16 modules in Tutorial 5 Step 8):
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
pub mod clip;
pub mod device;
pub mod gizmo_gpu;
pub mod packet;
pub(crate) mod pass_util;
pub mod pipelines;
pub mod scene_gpu;
pub mod shaders;
pub mod ssao;
pub mod widget_mesh;
```

```rust
// Append to src/lib.rs:
pub use laika_viewer_render as render;
```

## Core code walkthrough

### `304 B` `FrameUniform`, rebased clip planes & Arvo `O(1)` bounds (`crates/render/src/device.rs:113:216`, `crates/render/src/packet.rs:29:127`)

```rust
--8<-- "laika_viewer/crates/render/src/device.rs:113:216"
```

- **`FrameUniform` (`19 × 16 B = 304 B`, `@group(0) @binding(0)`):** Aligns every slot to `16 B` by packing scalar controls into `.w`: `eye_rel` holds `(eye_mm - anc, style.code())`, `light_dir` holds `([0.4851, -0.3790, 0.7880], opacity)`, and `viewport_px` holds `(vw, vh, grid_step_mm, major_every)`.
- **Double-precision plane rebasing:** `from_options_ppp` rebases up to `MAX_CLIP_PLANES = 6` normalized half-spaces `u · p_world + d ≥ 0` around `anc` in `f64` via `dr = d + ux * anc[0] + uy * anc[1] + uz * anc[2]` before casting to `f32`, keeping `u · p_rel + dr ≥ 0` sub-millimetre accurate at kilometre coordinates.
- **`CPlane` & signed DPR flags:** `cplane_origin`, `cplane_x`, and `cplane_y` pack `(cp.origin_mm - anc, clip_count)`, `(cp.x_axis, 30.0)`, and `(cp.y_axis, step * maj)`; `view_flags` packs `[lighting, backfaces, ±dpr, point_size]` where negative `-dpr` hides surface edges while `abs(view_flags.z)` preserves physical Retina scale, and `clip_opts` packs `[clip_fill, edl_strength, orthographic, outlines]`.

```rust
--8<-- "laika_viewer/crates/render/src/packet.rs:29:127"
```

`ScenePacket::row_world_bounds` transforms `local_bounds[row]` in `18` scalar multiplications via Arvo's interval rule: `lo[k] = min(M[k]*x0, M[k]*x1) + min(M[4+k]*y0, M[4+k]*y1) + min(M[8+k]*z0, M[8+k]*z1) + t[k]` and `hi[k]` with `max`. Excluding `FLAG_HIDDEN | FLAG_CLIPPING_PLANE` rows, `ambient()` assigns each solid `r_i = max(0.025 * diag_i, 0.01)` and returns `[r_ao, r_gnd, floor]`, where `r_ao` is the area-weighted median (`Σ r_i² ≥ 0.5 * Σ_all r_j²`), `r_gnd` is `max_i r_i`, and `floor` is `min_i lo_i[2]`. `floor_footprint(r_gnd)` bounds all visible solids inside an XY circle `[cx, cy, half_diag + 6.5 * r_gnd]` so `ssao.wgsl` skips distant floor pixels in one branch.

### `3×3` cofactor normals, mirrored winding, half-space clip & shading (`crates/render/src/device.rs:15:110`, `crates/render/src/shaders/mesh.wgsl:75:176`)

![3×3 cofactor normal transform under non-uniform scale and camera-rebased half-space clipping](../screenshots/tutorials/explain-04-cofactor-clip.png)

```rust
--8<-- "laika_viewer/crates/render/src/device.rs:15:110"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/mesh.wgsl:75:176"
```

- **Cofactor normal (`cofactor_normal`):** Tangents transform by `M`, so preserving `n' · (M * t) = 0` requires `(M^-1)^T = cof(M) / det(M)`; `world = (c1 × c2) * n.x + (c2 × c0) * n.y + (c0 × c1) * n.z` normalized by `length(world)` divides out `|det(M)|` without inverting `M`.
- **Mirrored winding parity (`eff_front`):** Reflections (`det = c0 · (c1 × c2) < 0`) flip both rasterizer winding (`front == false`) and `cof(M)` sign, so `eff_front = front != (in.mirrored != 0u)` restores true outward parity and negates `n` only on geometric backfaces (`!eff_front`).
- **Coordinate-scaled clip (`CLIP_SLACK = 2^-17`):** `dot(pl.xyz, in.world_rel) + pl.w - slack < 0.0` scales `slack = 7.62939453125e-6 * (|x| + |y| + |z| + |pl.w|)` to retain coplanar faces cleanly, tinting cut open-shell backfaces `55%` toward terracotta `vec3(0.76, 0.34, 0.28)` (or red `BACKFACE_COLOR` when `backfaces` is enabled).
- **Display styles:** `RenderOptions::default()` uses flat unlit `ShadedEdges` (`lit = base`, `uses_post_pass() == false`); `view_flags.x ≥ 0.5` adds Z-up hemisphere, key/fill Lambert, and Blinn-Phong (`0.09 * max(n · half_v, 0)^28`); `Arctic` (`|style - 3.0| < 0.25`) paints `0.865` chalk while keeping `FLAG_FACE_OVERRIDE | FLAG_NODE_COLOR` (`2304u`) colors; `XRay` (`|style - 4.0| < 0.25`) applies quadratic Fresnel opacity `clamp(0.32 + 0.35 * (1 - clamp(n · view_dir, 0, 1))², 0.25, 0.78)`.

### Pixel-square `band_area` AA, screen-affine `plane_z` seams & SDF arrowheads (`crates/render/src/shaders/ribbon.wgsl:69:94`, `100:195`, `197:277`)

![Analytical pixel-square band_area coverage, 2-tap Reverse-Z plane_z board seams, and 9-vertex SDF arrowhead](../screenshots/tutorials/explain-04-ribbon-aa.png)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl:69:94"
```

Projecting a unit pixel square `[-0.5, +0.5]²` onto unit stroke normal `g = (gx, gy)` (`a = |gx|`, `b = |gy|`) convolves two uniform intervals into a symmetric trapezoid density on `[-hi, +hi]` with `hi = 0.5 * (a + b)`, plateau `lo = 0.5 * |a - b|` of height `1 / m` (`m = max(a, b)`), and corner ramps of slope `1 / (a * b)`. `box_cdf(t, hi, lo, m, q)` (`q = 2 * a * b`) evaluates the exact integral (`0.5 + s / m` on `|s| ≤ lo`, `e² / q` and `1 - e² / q` on the tails with `e = hi - |s|`). `band_area(d, hw, g) = box_cdf(hw - d) + box_cdf(hw + d) - 1.0` returns exact pixel-square coverage with `0.00%` diagonal ripple inside `FILTER_REACH = √2 / 2 ≈ 0.70711`.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl:100:195"
```

`vs_main` culls opaque uncut solid creases whose `det`-oriented `oct16×2` adjacent normals (`face_normal`) both point away from the eye (`dot(n0, to_eye) < -0.035 && dot(n1, to_eye) < -0.035`), then clips `(c0, c1)` in 4D homogeneous space against the Reverse-Z near plane `f = c.z - c.w ≤ 0` (`t0 = f0 / (f0 - f1)`). Vertices `0..6` extrude the capsule quad expanded by `hw + FILTER_REACH`, tucking the shaft `tuck = min(0.25 * head_len, 1.25 * dpr)` inside the arrowhead base when `has_head` is true. Vertices `6..9` set sentinel `hw_fade.x = -1.0` and emit one bounding triangle around tip `s1` (`head_len = min(max(12 * pen, 3.5 * pen), 0.6 * seg_len)`, `head_half = 0.30 * head_len`).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl:197:277"
```

Across any planar triangle `nx * x_c + ny * y_c + nz * z_c = k` (`k ≠ 0`), substituting `x_c = (-z_c) * sx * x_ndc` and `y_c = (-z_c) * sy * y_ndc` yields `z_ndc = z_near / (-z_c) = z_near * (nx * sx * x_ndc + ny * sy * y_ndc - nz) / k`, so Reverse-Z `z_ndc(x_s, y_s)` is strictly affine in screen pixels in both perspective and orthographic modes, letting `mesh_pipe` run with zero polygon bias. `plane_z` samples `scene_depth` on both sides of the seam at `centre ± nrm * reach` (`reach = 0.52 * (|nrm.x| + |nrm.y|) + 0.16`), computes cliff-guarded slopes `(gx, gy)` via `axis_grad` (`jump = max(0.20 * z0, 2e-3)`), and extrapolates both tangent planes back to `centre` (`z_straddle = min(plane_left, plane_right)`), resolving coplanar and `90°` concave seams while `z_wing` trims outer ribbon wings behind foreground occluders. On arrowheads (`hw_fade.x ≤ 0`), `tri_dist_px` evaluates signed 2D triangle distance and maps `clamp(0.5 - td, 0.0, 1.0)` to coverage.

### World-spaced Potree splats & Reverse-Z Eye-Dome Lighting (`crates/render/src/shaders/point.wgsl:91:192`, `crates/render/src/shaders/clip.wgsl:197:230`)

![Integer pixel-snapped Potree splat discs and scale-invariant Reverse-Z Eye-Dome Lighting](../screenshots/tutorials/explain-04-potree-edl.png)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/point.wgsl:91:192"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/clip.wgsl:197:230"
```

- **Unified world-radius projection (`proj_y`):** Negative `d.radius_px = -spacing_mm` marks `PointCloud` splats; row 1 norm `proj_y = length(vec3(view_proj[0].y, view_proj[1].y, view_proj[2].y))` equals `cot(fov_y / 2)` in perspective (`c.w = -z_cam`) and `1 / ortho_hh` in orthographic (`c.w = 1`), projecting `world_r = (-d.radius_px) * mscale * (eff_px / 6.0)` to pixel radius `rad` without branching.
- **Integer pixel snapping & `alpha = 0.5` CAD tag:** `point.wgsl` snaps splat centers to `px_i = vec2<i32>(i32(sx), i32(sy))`, expands `[px_i - ir, px_i + ir + 1]` (`ir = i32(ceil(rad - 0.5))`), trims diagonal corners via `corner_rr = 2 * ir² - 0.001` at unbiased `ndc.z` (`alpha = 1.0`), and writes `alpha = 0.5` on ringed CAD `Point` markers (`d.radius_px ≥ 0.0`).
- **Scale-invariant Reverse-Z EDL (`fs_edl`):** With `d = z_near / z_e` and `log_d(d) = -log2(max(d, 1e-7))`, 4-neighbor steps `me - log_d(nd) = log2(z_e / z'_e)` cancel `z_near` identically across zoom and scene scales, skipping sky (`nd ≤ 0`) and CAD points (`a ≤ 0.75`) before applying `rgb *= max(exp(-sum * 75.0 * edl), 0.25)`.

### `R16Float` ray-crossing section caps & `123`-line `CPlane` grid (`crates/render/src/shaders/clip.wgsl:60:93`, `114:195`, `crates/render/src/shaders/grid.wgsl:27:130`)

![R16Float ray-crossing parity section caps and 123-instance AA CPlane grid](../screenshots/tutorials/explain-04-section-caps.png)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/clip.wgsl:60:93"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/clip.wgsl:114:195"
```

For each active clip plane `idx`, `count_pipe` disables depth testing and blends additively (`One + One`) over opaque `FLAG_CLOSED_SOLID` (`64u`) triangles in the retained half-space, writing `-w` on entry faces and `+w` on exit faces (`leaves = front == (in.mirrored != 0u)`, `w = select(1.0, 64.0, selected)`). Uncut closed solids cancel (`-w + w = 0`), while solids whose entry face was clipped away leave `count_val ≥ +1.0` (`≥ +64.0` when selected) in `R16Float` `counts_tex`. `fs_cap` intersects eye rays with plane `idx` where `count_val > 0.5`, discards points clipped by any other plane `j ≠ idx`, shades `45°` hatch plus `8`-neighbor borders and inter-plane creases (`d_other / (px_mm * |pl_idx × pl_j|)`), and writes `@builtin(frag_depth) = z_ndc`.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/grid.wgsl:27:130"
```

`grid.wgsl` generates `GRID_INSTANCE_COUNT = 123` lines directly from `(vertex_index, instance_index)` with zero vertex buffers: instances `0..60` and `60..120` draw X- and Y-parallel minor (`0.85 px`) and major/border (`1.02 px`) lines at `k ∈ [-30, -1] ∪ [1, 30]`, while `120..123` draw the Red `X`, Green `Y`, and one-major-unit Blue `+Z` axes. Endpoints clip in 4D homogeneous space against `c.w - c.z ≥ 0` before screen-pixel extrusion so horizon-crossing lines never invert.

### Jimenez GTAO, 3D floor shadows & `4× MSAA` Gumball tile (`crates/render/src/shaders/ssao.wgsl:76:270`, `crates/render/src/widget_mesh.rs:174:252`, `crates/render/src/shaders/gizmo.wgsl:44:94`)

![Jimenez GTAO cosine horizon integration, 3D floor contact shadow rays, and exterior silhouettes](../screenshots/tutorials/explain-04-arctic-gtao.png)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ssao.wgsl:76:192"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ssao.wgsl:194:270"
```

- **One-sided 4-tap `solid_normal`:** Unprojects `p` and axial neighbors `c ± (1, 0)`, `c ± (0, 1)` from `Depth32Float`, selecting the smaller depth jump (`|zr - z| < |zl - z|`, `|zd - z| < |zu - z|`) to form silhouette-safe normals without a G-buffer.
- **Cosine-sector GTAO (`gtao_arc`, `z > 0`):** Marches `3` IGN-rotated slices × `4` quadratic steps per side (`sn = sgn * n_ang`) to find maximum horizon cosine `hor`, integrating `sin(h) * cos(h - sn)` analytically via `gtao_arc(h, sn) = 0.25 * (cos(sn) + 2 * h * sin(sn) - cos(2 * h - sn))` from `acos(hor)` to `sn + π/2`.
- **3D floor contact rays (`z ≤ 0`):** Intersects rays with `z = ground_height_rel_mm` inside the XY `footprint` circle and marches `12 × 4` steps (`reach = 6 * r_gnd`), requiring `0 < delta.z < reach` in 3D so foreground objects never cast false screen-space halos onto distant floors.
- **Bilateral upsample & exterior silhouettes:** `fs_blur_x` (`7`-tap) and `fs_composite_y` (`2 × 5` upsample) reject solid/floor boundary crossings (`(zq > 0) != is_solid`) and weight depth steps by `exp(-diff²)`, while `silhouette` darkens only background pixels (`zc ≤ 0`) adjacent to `load_z > 0` solids.

```rust
--8<-- "laika_viewer/crates/render/src/widget_mesh.rs:174:252"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/gizmo.wgsl:44:94"
```

`compute_gizmo_placement` projects all `8` corners of `(±(ARM + 8) * mm_per_px)³`, pads `[rx, rx + rw] × [ry, ry + rh]` by `2 px`, supersamples by `2×`, and rounds up to `64 px` multiples (`div_ceil(64).clamp(1, 16) * 64`) so dragging reuses cached `GizmoTile` textures. `tile_xform` maps `[rx, rx + rw] × [ry, ry + rh]` onto sub-tile NDC `[-1, +1]²` via `c.xy * tile_xform.xy + c.w * tile_xform.zw`, while `vs_main` highlights active handle `gizmo.axis_x.w` in gold `vec3(0.96, 0.68, 0.08)` and `fs_main` writes `vec4(in.base_rgb, 1.0)` into the `TRANSPARENT`-cleared `4× MSAA` tile. `fs_composite` divides `pixel.rgb / max(pixel.a, 0.00001)` before `PREMULTIPLIED_ALPHA_BLENDING` so MSAA edge samples keep full RGB saturation without dark fringes.

## Build

### Step 1 · `crates/render/Cargo.toml`

Declares `L1` `laika-viewer-render` dependencies without UI crates, gating `pollster` off `wasm32` and validating WGSL shaders offline with `naga`.

```toml
--8<-- "laika_viewer/crates/render/Cargo.toml"
```

### Step 2 · `crates/render/src/device.rs`

Defines `DisplayStyle`, `RenderOptions`, the 16-byte-aligned `304 B` `FrameUniform` with camera-rebased clip planes, and the `256 MiB`-clamped `RenderDevice`.

```rust
--8<-- "laika_viewer/crates/render/src/device.rs"
```

### Step 3 · `crates/render/src/shaders/mesh.wgsl`

Shades instanced `GpuVertex` triangles with cofactor normals, mirrored winding parity, 6-plane `CLIP_SLACK` discard, and five CAD display styles.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/mesh.wgsl"
```

### Step 4 · `crates/render/src/shaders/ribbon.wgsl`

Extrudes `9`-vertex `StrokeSegment` capsules and SDF arrowheads with unit-square `band_area` coverage and 2-tap Reverse-Z `plane_z` seam visibility.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl"
```

### Step 5 · `crates/render/src/shaders/point.wgsl`

Renders integer-snapped world-radius Potree splats at unbiased `ndc.z` alongside smooth-ringed CAD `Point` markers tagged with `alpha = 0.5`.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/point.wgsl"
```

### Step 6 · `crates/render/src/shaders/grid.wgsl`

Generates `123` procedural `CPlane` minor, major, border, and RGB axis lines clipped in homogeneous Reverse-Z clip space.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/grid.wgsl"
```

### Step 7 · `crates/render/src/shaders/clip.wgsl`

Implements `R16Float` ray-crossing parity accumulation (`vs_count`, `fs_count`), multi-plane hatched section caps (`fs_cap`), and logarithmic Eye-Dome Lighting (`fs_edl`).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/clip.wgsl"
```

### Step 8 · `crates/render/src/shaders/ssao.wgsl`

Computes 4-tap `Depth32Float` normals, 3-slice Jimenez GTAO, `12×4` 3D floor contact rays, bilateral upsampling, and exterior silhouettes.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ssao.wgsl"
```

### Step 9 · `crates/render/src/shaders/gizmo.wgsl`

Projects CSS-pixel Gumball handles into the cropped `4× MSAA` sub-tile and composites un-premultiplied resolved texels onto the viewport.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/gizmo.wgsl"
```

### Step 10 · `crates/render/src/shaders.rs`

Embeds all seven studio WGSL sources via `include_str!` and validates every module and entry point under `naga`.

```rust
--8<-- "laika_viewer/crates/render/src/shaders.rs"
```

### Step 11 · `crates/render/src/pipelines.rs`

Builds vertex buffer layouts, dummy-safe GPU buffers, `GreaterEqual` Reverse-Z pipelines, `4× MSAA` gizmo pipelines, and `begin_cad_pass`.

```rust
--8<-- "laika_viewer/crates/render/src/pipelines.rs"
```

### Step 12 · `crates/render/src/pass_util.rs`

Provides shared 2D texture descriptors, fragment texture bind-group entries, depth-detached color passes, and custom entry-point pipeline builders.

```rust
--8<-- "laika_viewer/crates/render/src/pass_util.rs"
```

### Step 13 · `crates/render/src/widget_mesh.rs`

Lathes the `19,116`-vertex 13-handle Gumball mesh, computes `64 px`-aligned `2×` sub-tile bounds, and tests finiteness and handle coverage.

```rust
--8<-- "laika_viewer/crates/render/src/widget_mesh.rs"
```

### Step 14 · `crates/render/src/packet.rs`

Defines `ScenePacket`, Arvo `O(1)` world AABBs, area-median ambient radii, XY floor footprints, `GizmoDrawState`, and GPU geometry buffer uploads.

```rust
--8<-- "laika_viewer/crates/render/src/packet.rs"
```

### Step 15 · `crates/render/src/gizmo_gpu.rs`

Manages cached `4× MSAA` Gumball tile textures and implements `SceneGpu` helper passes for opaque meshes, points, ribbons, and picking.

```rust
--8<-- "laika_viewer/crates/render/src/gizmo_gpu.rs"
```

### Step 16 · `crates/render/src/scene_gpu.rs`

Owns `SceneGpu` pipelines and buffers, updating instance rows and `AnchorRebase` translations in place via `queue.write_buffer` when geometry is unchanged.

```rust
--8<-- "laika_viewer/crates/render/src/scene_gpu.rs"
```

### Step 17 · `crates/render/src/clip.rs`

Implements `SectionPass` with seven independent `80 B` `CapUniform` slots and lazy `R16Float` cap-count and point-cloud EDL attachments.

```rust
--8<-- "laika_viewer/crates/render/src/clip.rs"
```

### Step 18 · `crates/render/src/ssao.rs`

Implements the `144 B` `SsaoUniform` and `SsaoPass`, driving DPR-scaled `R8Unorm` ping-pong targets across `fs_ao`, `fs_blur_x`, and `fs_composite_y`.

```rust
--8<-- "laika_viewer/crates/render/src/ssao.rs"
```

## Run and observe

Check Clippy lints, run offline `naga` shader and Gumball mesh unit tests, and verify `wasm32` compilation:

```sh
cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-render
cargo check -p laika-viewer-render --target wasm32-unknown-unknown
```

Both Stage 04 tests (`all_seven_studio_wgsl_shaders_parse_cleanly_under_naga` and `gizmo_mesh_is_finite_bounded_and_covers_all_13_handles`) run headlessly without a display server.

## Predict and try

Predict how `grid_pipe` depth writes and Gumball camera distance affect Stage 3 and Stage 6, then run each test filter:

1. **Grid `depth_write` vs floor shadows (`scene_gpu.rs:112`):** Predict what happens in `ssao.wgsl` (`fs_ao` and `fs_blur_x`) if `grid_pipe` sets `depth_write = true`.
2. **Zoom-invariant `GizmoTile` size (`widget_mesh.rs:174`):** Predict how the `64 px`-aligned `tile` dimensions change when zooming `100×` closer to the Gumball origin.

```sh
cargo xtest -p laika-viewer-render -- all_seven_studio_wgsl_shaders_parse_cleanly_under_naga --nocapture
cargo xtest -p laika-viewer-render -- gizmo_mesh_is_finite_bounded_and_covers_all_13_handles --nocapture
```

- **Floor depth invariant:** `ssao.wgsl` classifies `z > 0.0` as solid GTAO and `z ≤ 0.0` as ground plane; writing `z > 0.0` on grid lines would reject bilateral taps across `(zq > 0.0) != is_solid` and carve bright grid tracks through floor shadows.
- **Constant pixel span:** Shrinking camera distance by `100×` shrinks `mm_per_px` by `100×`, cancelling `1 / c.w` perspective magnification so `[rw, rh]` stays near `200–260 px` (`1×` DPR) and reuses the same `GizmoTile` textures.

## Question and answer

**Why does `SectionPass` pre-allocate `MAX_CLIP_PLANES + 1` (`7`) `CapUniform` buffers instead of calling `queue.write_buffer` on one `80 B` buffer inside `for p in 0..n`?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Trace when `rd.queue.write_buffer` executes relative to `enc.begin_render_pass(...)` when encoding multiple clip planes plus `encode_points_edl` before `rd.queue.submit(...)`.

    **The answer:** All `queue.write_buffer` calls queued before `queue.submit` resolve before the GPU executes any pass in `enc`. Reusing one `80 B` buffer would overwrite earlier planes with the final write (`plane = 0, edl = 0.25`); indexing `ubo_bufs[0..6]` per plane and `ubo_bufs[6]` for `fs_edl` preserves each pass's uniform state.

## Validation

Confirm zero warnings from `cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, passing `naga` and Gumball tests from `cargo xtest -p laika-viewer-render`, clean `wasm32-unknown-unknown` compilation, and isolated `Stage 04` verification via `laika-viewer-cli verify-stages`.

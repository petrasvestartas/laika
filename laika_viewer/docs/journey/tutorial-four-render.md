# Tutorial 4 · WebGPU Reverse-Z studio passes, analytical edge anti-aliasing, Potree EDL splats, CPlane grid and Arctic GTAO

## Goal

Build the core passes and nine WGSL studio shaders of `laika-viewer-render` (`21` files) for camera-rebased Reverse-Z solids, GPU vertex-shader NURBS surfaces and curves, `128 MiB`-paged `TriangleStrip` Potree EDL splats, analytical pixel-square edge ribbons, multi-plane `R16Float` section caps, the `123`-line `CPlane` grid, `Arctic` GTAO, and the `4×` MSAA Gumball.

![McNeel Rhino3D-style Arctic GTAO crease and floor contact shadows over a bicubic NURBS wave canopy, revolved NURBS vessel, cylindrical BRep columns, and finite CPlane grid](../screenshots/tutorials/t04.png)

> **Preview note:** [Tutorial 5](tutorial-five-picking.md) connects offscreen `RGBA8` PNG readback (`target/tutorial-05-pick.png`) and cropped `19×19` `Rg32Uint` picking; [Tutorial 8](tutorial-eight-commands.md) and [Tutorial 9](tutorial-nine-ui.md) drive these passes interactively.

## How it works

`RenderDevice` clamps buffer limits to `256 MiB` for native and browser WebGPU parity, `upload_vbo_chunks` pages large stroke and marker VBOs into `≤ 128 MiB` chunks, and a 6-stage Reverse-Z frame graph renders over a shared color target and one `Depth32Float` attachment cleared to `0.0` (`CompareFunction::GreaterEqual`, `z_ndc = 1.0` near, `0.0` far):

- **Stage 1 (`SceneGpu::draw_base_pass` + `NurbsGpuPass::draw_surfaces`):** Clears color and `Depth32Float` (`0.0`), draws the `123`-instance `CPlane` grid (`grid.wgsl`, `depth_write = false`), draws indexed `mesh.wgsl` opaque then translucent triangles, and evaluates standalone NURBS surfaces directly in `nurbs_surf.wgsl` (`draw(0..6, 0..opaque_q)` then `opaque_q..total_q`) with zero CPU VBOs.
- **Stage 2 (`SectionPass::encode_caps`):** Accumulates `-1/+1` closed-solid ray crossings per active clip plane (`0..6`) into offscreen `R16Float` `counts_tex` (`clip.wgsl` `vs_count`/`fs_count`), then resolves hatched caps (`fs_cap`) with `@builtin(frag_depth) = z_ndc` into `Depth32Float` before ambient occlusion runs.
- **Stage 3 (`SsaoPass::encode`):** Detaches hardware depth so `ssao.wgsl` reads `Depth32Float` at `@group(0) @binding(0)`, evaluating DPR-scaled `R8Unorm` Jimenez GTAO (`z > 0`), `24`-tap (`8×3`) 3D floor contact shadows (`z ≤ 0`), bilateral `ping` → `pong` filtering, sky `discard`, and exterior (`zc ≤ 0`) silhouettes, shrinking `ping`/`pong` back to `16×16` (`512 B`) via `release_if_idle` when inactive.
- **Stage 4 (`SectionPass::encode_points_edl`):** Draws `4`-vertex `TriangleStrip` (`0..4`, `-33.3%` VS invocations) `MarkerDot` chunks directly into the main pass when EDL is off (`edl ≤ 10⁻⁴` or `!has_point_cloud()`, shrinking `cloud_*_tex` to `4×4`), or into isolated `cloud_color_tex` + `cloud_depth_tex` followed by scale-invariant logarithmic `fs_edl`.
- **Stage 5 (`SceneGpu::encode_overlay_pass` + `NurbsGpuPass::draw_curves`):** Detaches hardware depth to bind `Depth32Float` read-only as `scene_depth`, drawing paged `9`-vertex `ribbon.wgsl` strokes and GPU-evaluated `nurbs_curve.wgsl` curves against 2-tap screen-affine plane depth (`plane_z`).
- **Stage 6 (`SceneGpu::draw_gizmo_pass`):** Renders the 13-handle 3D Gumball (`gizmo.wgsl`) into a cropped, `64 px`-aligned, `2×`-supersampled `4× MSAA` tile with private `Depth32Float` (`Clear(0.0)`), then un-premultiplies and composites the resolved tile over the viewport.

![6-stage WebGPU frame attachment and Reverse-Z Depth32Float evolution](../screenshots/tutorials/explain-04-render.png)

## Prerequisites and owned files

Requires [Tutorial 2](tutorial-two-geometry.md) (`OrbitCamera`, `CPlane`, `Gizmo`) and [Tutorial 3](tutorial-three-mesh.md) (`GpuVertex`, `InstanceRow`, `StrokeSegment`, `MarkerDot`, `NurbsGpuTable`, `AnchorRebase`). This chapter owns **21 files** in `crates/render/`:

1. `crates/render/Cargo.toml`
2. `crates/render/src/device.rs`
3. `crates/render/src/shaders/mesh.wgsl`
4. `crates/render/src/shaders/nurbs_surf.wgsl`
5. `crates/render/src/shaders/nurbs_curve.wgsl`
6. `crates/render/src/shaders/ribbon.wgsl`
7. `crates/render/src/shaders/point.wgsl`
8. `crates/render/src/shaders/grid.wgsl`
9. `crates/render/src/shaders/clip.wgsl`
10. `crates/render/src/shaders/ssao.wgsl`
11. `crates/render/src/shaders/gizmo.wgsl`
12. `crates/render/src/shaders.rs`
13. `crates/render/src/pipelines.rs`
14. `crates/render/src/pass_util.rs`
15. `crates/render/src/nurbs_pass.rs`
16. `crates/render/src/widget_mesh.rs`
17. `crates/render/src/packet.rs`
18. `crates/render/src/gizmo_gpu.rs`
19. `crates/render/src/scene_gpu.rs`
20. `crates/render/src/clip.rs`
21. `crates/render/src/ssao.rs`

### Append-only checkpoint slice (`Stage 04`)

Append `crates/render` and its workspace dependencies to root `Cargo.toml`, write the 11-module interim Stage 04 `crates/render/src/lib.rs` stub ([Tutorial 5](tutorial-five-picking.md) expands it to all `18` modules), and re-export `render` from `src/lib.rs`:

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
// Interim crates/render/src/lib.rs for Stage 04 (expanded to all 18 modules in Tutorial 5 Step 10):
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
pub mod clip;
pub mod device;
pub mod gizmo_gpu;
pub mod nurbs_pass;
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

### `304 B` `FrameUniform`, `RowSpan` slicing & single-pass `ambient_and_footprint` (`crates/render/src/device.rs:113:216`, `crates/render/src/packet.rs:14:65`, `68:155`)

```rust
--8<-- "laika_viewer/crates/render/src/device.rs:113:216"
```

- **`FrameUniform` (`19 × 16 B = 304 B`, `@group(0) @binding(0)`):** Packs `(eye_mm - anc, style.code())` in `eye_rel`, `([0.4851, -0.3790, 0.7880], opacity)` in `light_dir`, `(vw, vh, grid_step_mm, major_every)` in `viewport_px`, `[lighting, backfaces, ±dpr, point_size]` in `view_flags` (negative `-dpr` hides surface edges while preserving `abs(dpr)`), and rebases up to `MAX_CLIP_PLANES = 6` half-spaces in `f64` via `dr = d + u · anc`.

```rust
--8<-- "laika_viewer/crates/render/src/packet.rs:14:65"
```

```rust
--8<-- "laika_viewer/crates/render/src/packet.rs:68:155"
```

- **`RowSpan` & Arvo `O(1)` bounds:** `RowSpan` records per-instance `[start, end)` ranges across `vertices`, `indices`, `strokes`, `markers`, `nurbs_crv`, and `nurbs_srf` for `O(hit)` CPU marquee/lasso culling, while `row_world_bounds` transforms `local_bounds[row]` in `18` multiplications and `ambient_and_footprint` computes `[r_ao, r_gnd, floor]` plus the XY `footprint` circle in one `O(instances)` pass.

### WGSL vertex-shader NURBS evaluation & `128 MiB`-paged VBO chunks (`crates/render/src/nurbs_pass.rs:12:38`, `188:229`, `crates/render/src/shaders/nurbs_surf.wgsl:99:207`, `crates/render/src/shaders/nurbs_curve.wgsl:94:120`)

![GPU rational 4×4 NURBS surface and curve evaluation and 128 MiB paged VBO chunking](../screenshots/tutorials/explain-04-gpu-nurbs-eval.png)

```rust
--8<-- "laika_viewer/crates/render/src/nurbs_pass.rs:12:38"
```

```rust
--8<-- "laika_viewer/crates/render/src/nurbs_pass.rs:188:229"
```

- **`128 MiB` VBO paging (`MAX_VBO_CHUNK_BYTES`):** A single `32 B` `MarkerDot` buffer hits WebGPU's `256 MiB` `maxBufferSize` wall at `8,388,608` (`8.38M`) points; `upload_vbo_chunks` splits `strokes` and `markers` into `≤ 128 MiB` (`4.19M`-splat / `2.79M`-stroke) `VERTEX` chunks so `12M+` point clouds upload without validation errors.
- **`NurbsGpuPass` (`@group(1)` SSBOs):** Binds `nurbs_cvs`, `nurbs_knots`, `nurbs_curves`, and `nurbs_surfaces` once and issues zero-VBO `draw(0..6, 0..opaque_q)`, `draw(0..6, opaque_q..total_q)`, and `draw(0..9, 0..curve_segs)` calls.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/nurbs_surf.wgsl:99:207"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/nurbs_curve.wgsl:94:120"
```

- **Analytical `Su × Sv` surface quads (`nurbs_surf.wgsl`):** `vs_main` binary-searches `prefix_quads` (`find_surface_span`), maps `(quad_idx, corner ∈ 0..6)` to `(u, v) ∈ [u0, u1] × [v0, v1]`, evaluates rational `cox_de_boor` (`order ≤ 8`) and quotient-rule partials `du`, `dv`, steps `10⁻³` inward at degenerate poles (`|du × dv| ≤ 10⁻⁸`), transforms `local_n` by `cofactor_normal`, and runs the exact 6-plane `CLIP_SLACK` discard and studio/Arctic/XRay lighting in `fs_main`.
- **Subpixel AA NURBS curve ribbons (`nurbs_curve.wgsl`):** `vs_main` binary-searches `prefix_segs` (`find_curve_span`), evaluates `eval_curve_pt(sp, local_s)` and `eval_curve_pt(sp, local_s + 1u)`, clips against Reverse-Z `c.z - c.w ≤ 0`, and extrudes the same `9`-vertex `box_cdf` AA capsule + `tri_dist_px` arrowhead straddling `scene_depth` via `plane_z`.

### `3×3` cofactor normals, mirrored winding & half-space clip (`crates/render/src/device.rs:15:110`, `crates/render/src/shaders/mesh.wgsl:75:176`)

![3×3 cofactor normal transform under non-uniform scale and camera-rebased half-space clipping](../screenshots/tutorials/explain-04-cofactor-clip.png)

```rust
--8<-- "laika_viewer/crates/render/src/device.rs:15:110"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/mesh.wgsl:75:176"
```

- **Cofactor normal & mirrored parity:** `cofactor_normal` computes `(c1 × c2) · nx + (c2 × c0) · ny + (c0 × c1) · nz` without matrix inversion, while `eff_front = front != (in.mirrored != 0u)` (`det < 0`) restores outward orientation under mirror transforms and tints cut open-shell backfaces `55%` toward terracotta `vec3(0.76, 0.34, 0.28)`.

### Pixel-square `band_area` AA, screen-affine `plane_z` seams & SDF arrowheads (`crates/render/src/shaders/ribbon.wgsl:69:94`, `100:195`, `197:277`)

![Analytical pixel-square band_area coverage, 2-tap Reverse-Z plane_z board seams, and 9-vertex SDF arrowhead](../screenshots/tutorials/explain-04-ribbon-aa.png)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl:69:94"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl:100:195"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl:197:277"
```

- **Trapezoid `box_cdf` & 2-tap `plane_z`:** `band_area(d, hw, g)` integrates the exact projection of `[-0.5, +0.5]²` onto unit normal `g` (`FILTER_REACH = 0.70711`), `vs_main` culls solid creases whose `oct16×2` adjacent normals both face away (`dot < -0.035`), and `plane_z` extrapolates cliff-guarded depth slopes from `centre ± nrm · reach` so `mesh_pipe` needs zero polygon depth bias.

### `4`-vertex `TriangleStrip` Potree splats & Reverse-Z Eye-Dome Lighting (`crates/render/src/shaders/point.wgsl:91:192`, `crates/render/src/shaders/clip.wgsl:197:230`)

![Integer pixel-snapped Potree splat discs and scale-invariant Reverse-Z Eye-Dome Lighting](../screenshots/tutorials/explain-04-potree-edl.png)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/point.wgsl:91:192"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/clip.wgsl:197:230"
```

- **`4`-vertex `TriangleStrip` (`-33.3%` VS invocations):** `point_pipe` uses `PrimitiveTopology::TriangleStrip` (`d.corner ∈ 0..4` mapped via bit tests `(corner & 1u)` and `(corner & 2u)`), snapping world-radius splats (`d.radius_px < 0`) to integer `[px_i - ir, px_i + ir + 1]` boxes (`alpha = 1.0`) and tagging ringed CAD `Point`s with `alpha = 0.5`.
- **Direct EDL-off fast path & logarithmic `fs_edl`:** When `edl ≤ 10⁻⁴` or `!gpu.has_point_cloud()`, `encode_points_edl` (`clip.rs`) shrinks `cloud_color_tex` / `cloud_depth_tex` to `4×4` via `release_cloud_targets` and draws directly into the main pass; otherwise `fs_edl` evaluates scale-invariant `log2(z_e / z'_e)` steps (`rgb *= max(exp(-sum * 75.0 * edl), 0.25)`).

### `R16Float` ray-crossing section caps & `123`-line `CPlane` grid (`crates/render/src/shaders/clip.wgsl:60:93`, `114:195`, `crates/render/src/shaders/grid.wgsl:27:130`)

![R16Float ray-crossing parity section caps and 123-instance AA CPlane grid](../screenshots/tutorials/explain-04-section-caps.png)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/clip.wgsl:60:93"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/clip.wgsl:114:195"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/grid.wgsl:27:130"
```

- **Additive `R16Float` parity & zero-VBO `CPlane` grid:** `count_pipe` accumulates `-w` entry and `+w` exit crossings on `FLAG_CLOSED_SOLID` (`64u`) meshes (`counts_tex` released to `4×4` when unclipped), `fs_cap` shades `45°`-hatched multi-plane caps at `@builtin(frag_depth) = z_ndc`, and `grid.wgsl` generates `123` homogeneous-clipped grid and RGB axis lines with zero vertex buffers.

### Jimenez GTAO, `24`-tap floor shadows, idle release & `4× MSAA` Gumball (`crates/render/src/shaders/ssao.wgsl:76:192`, `194:277`, `crates/render/src/ssao.rs:169:239`, `crates/render/src/widget_mesh.rs:174:252`, `crates/render/src/shaders/gizmo.wgsl:44:94`)

![Jimenez GTAO cosine horizon integration, 3D floor contact shadow rays, and exterior silhouettes](../screenshots/tutorials/explain-04-arctic-gtao.png)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ssao.wgsl:76:192"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ssao.wgsl:194:277"
```

```rust
--8<-- "laika_viewer/crates/render/src/ssao.rs:169:239"
```

- **GTAO (`z > 0`), `24`-tap floor shadow (`z ≤ 0`), sky `discard` & `release_if_idle`:** `fs_ao` integrates `3` IGN-jittered cosine sectors (`gtao_arc`) on solids and marches `8` directions × `3` quadratic taps (`24` taps) inside the XY `footprint` circle on the floor (`0 < delta.z < 6 * r_gnd`); `fs_composite_y` `discard`s unoccluded sky/interior pixels (`alpha ≤ 0.002`), and `SsaoPass::release_if_idle` shrinks `ping_tex` / `pong_tex` back to `16×16` (`512 B`) outside `Arctic`.

```rust
--8<-- "laika_viewer/crates/render/src/widget_mesh.rs:174:252"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/gizmo.wgsl:44:94"
```

- **`64 px`-aligned `4× MSAA` Gumball sub-tile:** `compute_gizmo_placement` bounds the 13-handle widget inside a `2×`-supersampled `64 px`-quantized tile, and `fs_composite` un-premultiplies `pixel.rgb / max(pixel.a, 1e-5)` before `PREMULTIPLIED_ALPHA_BLENDING`.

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

### Step 4 · `crates/render/src/shaders/nurbs_surf.wgsl`

Evaluates rational Cox-de Boor `GpuSurfaceSpan` quads (`order ≤ 8`) in the vertex shader with exact quotient-rule `Su × Sv` normals and 6-plane section clipping.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/nurbs_surf.wgsl"
```

### Step 5 · `crates/render/src/shaders/nurbs_curve.wgsl`

Evaluates rational `GpuCurveSpan` segments (`order ≤ 8`) in the vertex shader and extrudes subpixel `box_cdf` AA ribbons and SDF arrowheads against Reverse-Z `plane_z`.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/nurbs_curve.wgsl"
```

### Step 6 · `crates/render/src/shaders/ribbon.wgsl`

Extrudes `9`-vertex `StrokeSegment` capsules and SDF arrowheads with unit-square `band_area` coverage and 2-tap Reverse-Z `plane_z` seam visibility.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl"
```

### Step 7 · `crates/render/src/shaders/point.wgsl`

Renders `4`-vertex `TriangleStrip` integer-snapped Potree splats at unbiased `ndc.z` alongside smooth-ringed CAD `Point` markers tagged with `alpha = 0.5`.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/point.wgsl"
```

### Step 8 · `crates/render/src/shaders/grid.wgsl`

Generates `123` procedural `CPlane` minor, major, border, and RGB axis lines clipped in homogeneous Reverse-Z clip space.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/grid.wgsl"
```

### Step 9 · `crates/render/src/shaders/clip.wgsl`

Implements `R16Float` ray-crossing parity accumulation (`vs_count`, `fs_count`), multi-plane hatched section caps (`fs_cap`), and logarithmic Eye-Dome Lighting (`fs_edl`).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/clip.wgsl"
```

### Step 10 · `crates/render/src/shaders/ssao.wgsl`

Computes 4-tap `Depth32Float` normals, 3-slice Jimenez GTAO, `24`-tap (`8×3`) 3D floor contact rays, bilateral upsampling, sky `discard`, and exterior silhouettes.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ssao.wgsl"
```

### Step 11 · `crates/render/src/shaders/gizmo.wgsl`

Projects CSS-pixel Gumball handles into the cropped `4× MSAA` sub-tile and composites un-premultiplied resolved texels onto the viewport.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/gizmo.wgsl"
```

### Step 12 · `crates/render/src/shaders.rs`

Embeds all nine studio WGSL sources (`mesh`, `ribbon`, `point`, `grid`, `gizmo`, `ssao`, `clip`, `nurbs_surf`, `nurbs_curve`) via `include_str!` and validates them under `naga`.

```rust
--8<-- "laika_viewer/crates/render/src/shaders.rs"
```

### Step 13 · `crates/render/src/pipelines.rs`

Builds vertex buffer layouts, dummy-safe GPU buffers, `GreaterEqual` Reverse-Z pipelines (`TriangleStrip` on `"point"`), `4× MSAA` gizmo pipelines, and `begin_cad_pass`.

```rust
--8<-- "laika_viewer/crates/render/src/pipelines.rs"
```

### Step 14 · `crates/render/src/pass_util.rs`

Provides shared 2D texture descriptors, fragment texture bind-group entries, depth-detached color passes, and custom entry-point pipeline builders.

```rust
--8<-- "laika_viewer/crates/render/src/pass_util.rs"
```

### Step 15 · `crates/render/src/nurbs_pass.rs`

Implements `128 MiB` `upload_vbo_chunks` paging and `NurbsGpuPass` (`@group(1)` SSBOs and pipelines for GPU NURBS surfaces and curves).

```rust
--8<-- "laika_viewer/crates/render/src/nurbs_pass.rs"
```

### Step 16 · `crates/render/src/widget_mesh.rs`

Lathes the `19,116`-vertex 13-handle Gumball mesh, computes `64 px`-aligned `2×` sub-tile bounds, and tests finiteness and handle coverage.

```rust
--8<-- "laika_viewer/crates/render/src/widget_mesh.rs"
```

### Step 17 · `crates/render/src/packet.rs`

Defines `RowSpan`, `ScenePacket`, Arvo `O(1)` world AABBs, single-pass `ambient_and_footprint`, `GizmoDrawState`, and paged GPU buffer uploads.

```rust
--8<-- "laika_viewer/crates/render/src/packet.rs"
```

### Step 18 · `crates/render/src/gizmo_gpu.rs`

Manages cached `4× MSAA` Gumball tile textures and implements `SceneGpu` helper passes for opaque triangles, paged `0..4` point strips, and paged `0..9` + NURBS curve overlays.

```rust
--8<-- "laika_viewer/crates/render/src/gizmo_gpu.rs"
```

### Step 19 · `crates/render/src/scene_gpu.rs`

Owns `SceneGpu` pipelines, paged stroke/marker chunks, and `NurbsGpuPass`, updating instance rows and `AnchorRebase` translations in place via `queue.write_buffer`.

```rust
--8<-- "laika_viewer/crates/render/src/scene_gpu.rs"
```

### Step 20 · `crates/render/src/clip.rs`

Implements `SectionPass` with seven independent `80 B` `CapUniform` slots, lazy `R16Float` cap-count targets, and direct EDL-off bypass (`release_cloud_targets`).

```rust
--8<-- "laika_viewer/crates/render/src/clip.rs"
```

### Step 21 · `crates/render/src/ssao.rs`

Implements the `144 B` `SsaoUniform` and `SsaoPass` (`release_if_idle`), driving DPR-scaled `R8Unorm` ping-pong targets across `fs_ao`, `fs_blur_x`, and `fs_composite_y`.

```rust
--8<-- "laika_viewer/crates/render/src/ssao.rs"
```

## Run and observe

Check Clippy lints, run offline `naga` shader (`9` studio shaders) and Gumball mesh unit tests, and verify `wasm32` compilation:

```sh
cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-render
cargo check -p laika-viewer-render --target wasm32-unknown-unknown
```

Both Stage 04 tests (`all_seven_studio_wgsl_shaders_parse_cleanly_under_naga`, validating all `9` WGSL modules, and `gizmo_mesh_is_finite_bounded_and_covers_all_13_handles`) run headlessly without a display server.

## Predict and try

Predict how `upload_vbo_chunks` and `grid_pipe` behave at scale, then run each test filter:

1. **`10M`-point `MarkerDot` upload (`nurbs_pass.rs:15`):** How many `VERTEX` buffers does `upload_vbo_chunks` allocate for `10,000,000` `MarkerDot` records (`320,000,000 B`), and how many vertex shader invocations run per frame via `TriangleStrip`?
2. **Grid `depth_write` vs floor shadows (`scene_gpu.rs:115`):** What happens in `ssao.wgsl` (`fs_ao` and `fs_blur_x`) if `grid_pipe` sets `depth_write = true`?

```sh
cargo xtest -p laika-viewer-render -- all_seven_studio_wgsl_shaders_parse_cleanly_under_naga --nocapture
cargo xtest -p laika-viewer-render -- gizmo_mesh_is_finite_bounded_and_covers_all_13_handles --nocapture
```

- **`128 MiB` VBO chunks & `TriangleStrip`:** `MAX_VBO_CHUNK_BYTES / 32 = 4,194,304` points per chunk splits `10M` points into `3` buffers (`4.19M + 4.19M + 1.61M`, each `≤ 128 MiB < 256 MiB`) and invokes `40M` vertices (`0..4`) instead of `60M` (`-33.3%`).
- **Floor depth invariant:** `ssao.wgsl` classifies `z > 0.0` as solid GTAO and `z ≤ 0.0` as ground plane; writing `z > 0.0` on grid lines would reject bilateral taps across `(zq > 0.0) != is_solid` and carve bright grid tracks through floor shadows.

## Question and answer

**Why evaluate standalone `NurbsSurface` and `NurbsCurve` spans inside `nurbs_surf.wgsl` and `nurbs_curve.wgsl` instead of caching CPU-tessellated `GpuVertex` and `StrokeSegment` arrays?**

??? tip "Answer"
    A `100`-surface CAD model subdivided to `64×64` quads requires `1.64M` `GpuVertex` structs (`39.3 MB`) plus CPU Cox-de Boor allocation latency, whereas `NurbsGpuTable` uploads only `4×4` homogeneous CVs and `64 B` `GpuSurfaceSpan` descriptors (`< 40 KB`) and evaluates exact `Su × Sv` quotient-rule normals per vertex in parallel on the GPU.

## Validation

Confirm zero warnings from `cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, passing `naga` and Gumball tests from `cargo xtest -p laika-viewer-render`, clean `wasm32-unknown-unknown` compilation, and isolated `Stage 04` verification via `laika-viewer-cli verify-stages`.

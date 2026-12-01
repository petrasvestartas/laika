# Tutorial 4 · WGPU 29 Reverse-Z passes, Rhino3D CPlane grid and GTAO Arctic shadows

## Goal

Build the core rendering pipelines of `L1` `laika-viewer-render` (`device`, `packet`, `pipelines`, `shaders`, `ssao`, `scene_gpu`, and six WGSL passes: `mesh`, `ribbon`, `point`, `grid`, `ssao`, and `gizmo`) with `naga` shader validation, a **finite McNeel Rhino3D `CPlane` construction grid** (`grid.wgsl`, zero radial fade!), **`Depth32Float`-driven Jimenez GTAO + 3D ground-contact `Arctic` shadows** (`ssao.wgsl` + `SsaoPass`), cofactor normal lighting, translucent/X-Ray passes, and backface-culled screen-space strokes.

![McNeel Rhino3D-style Arctic GTAO crease & floor contact shadows over a bicubic NURBS wave canopy, revolved NURBS vessel, cylindrical BRep columns, and finite CPlane grid](../screenshots/tutorials/t04.png)

> **Preview note:** The render above previews the finite Rhino3D `CPlane` grid and `SsaoPass` Arctic contact shadows you write in this tutorial; in the very next lesson ([Tutorial 5](tutorial-five-picking.md)) you wire offscreen PNG readback (`target/tutorial-05-pick.png`), and in [Tutorial 8](tutorial-eight-commands.md)–[Tutorial 9](tutorial-nine-ui.md) typing **`arctic`** in the Command Dock (or pressing `G`) toggles these shadows live at `60 fps`!

## How it works

`RenderDevice` wraps `(wgpu::Device, wgpu::Queue)` capped to portable `256 MiB` WebGPU buffer limits so the exact same `SceneGpu` and `SsaoPass` run headlessly in the CLI and interactively inside `eframe` on desktop and WebAssembly:

- **McNeel Rhino3D Finite `CPlane` Grid (`grid.wgsl`):** Instead of a fullscreen fog-faded quad that blurs and disappears at grazing angles, `grid.wgsl` extrudes `123` instanced screen-space anti-aliased physical hairlines (`±30` minor `100 mm` cells = `6 m × 6 m`, major `1,000 mm` lines including the crisp rectangular outer perimeter, full Rhino Red `X` and Green `Y` axes, and a Blue `+Z` `CPlane` normal tick) with exact homogeneous near-plane clipping (`c.w - c.z >= 0`) and **zero radial distance fade**.
- **Half-Res `R8Unorm` Jimenez GTAO + 3D Floor Contact Shadows (`ssao.wgsl`, `ssao.rs`):** After `draw_base_pass` writes full-resolution `Depth32Float`, `SsaoPass::encode` evaluates AO at `scale = (1.0 / ppp).clamp(0.25, 0.5)` inside two tiny `1 byte/px` `R8Unorm` ping-pong targets (`~4 ms/frame` on the `654`-object connected Wood floor!): `fs_ao` skips empty floor pixels outside the cached scene XY `footprint`, integrates IGN-jittered `3`-slice Jimenez GTAO on solids (`z > 0`) and `12`-direction × `4`-step 3D `CPlane` floor contact shadows (`z == 0`), `fs_blur_x` filters horizontally, and `fs_composite_y` performs a `4`-tap depth-aware bilateral upsample while compositing full-resolution crisp silhouettes before `draw_overlay_pass` draws Session Viewer `12 px` (`0.60`-aspect) SDF vector arrowheads and `4x MSAA` 3D Gumball handles on top!

![304-byte FrameUniform, Rhino3D CPlane grid + half-res GTAO Arctic floor shadows, and SDF ribbon arrowheads](../screenshots/tutorials/explain-04-render.png)

## Prerequisites and owned files

Requires [Tutorial 2](tutorial-two-geometry.md) and [Tutorial 3](tutorial-three-mesh.md). Owns **17 files** in `crates/render/` (every file `<= 280` lines):

1. `crates/render/Cargo.toml`
2. `crates/render/src/device.rs`
3. `crates/render/src/widget_mesh.rs`
4. `crates/render/src/gizmo_gpu.rs`
5. `crates/render/src/clip.rs`
6. `crates/render/src/packet.rs`
7. `crates/render/src/pipelines.rs`
8. `crates/render/src/shaders.rs`
9. `crates/render/src/shaders/mesh.wgsl`
10. `crates/render/src/shaders/ribbon.wgsl`
11. `crates/render/src/shaders/point.wgsl`
12. `crates/render/src/shaders/grid.wgsl`
13. `crates/render/src/shaders/ssao.wgsl`
14. `crates/render/src/shaders/gizmo.wgsl`
15. `crates/render/src/shaders/clip.wgsl`
16. `crates/render/src/ssao.rs`
17. `crates/render/src/scene_gpu.rs`

### Append-only checkpoint slice (`Stage 04`)

Append `wgpu`, `png`, `ab_glyph`, `pollster`, and `laika-viewer-render` to root `Cargo.toml`, write the 7-module `Stage 04` `crates/render/src/lib.rs` stub below ([Tutorial 5](tutorial-five-picking.md) expands `crates/render/src/lib.rs` with `snapshot`, `pick`, `canvas`, `visuals`, and `diagram`), and append `pub use laika_viewer_render as render;` to `src/lib.rs`:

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
// Interim crates/render/src/lib.rs for Stage 04 (completed in Tutorial 5 Step 7):
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
pub mod clip;
pub mod device;
pub mod gizmo_gpu;
pub mod packet;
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

### 16-byte-aligned `304 B` `FrameUniform` with `CPlane` basis & `6` clip planes (`crates/render/src/device.rs:115:205`)

```rust
--8<-- "laika_viewer/crates/render/src/device.rs:115:205"
```

`FrameUniform` packs `cplane_x` (`[xx, xy, xz, GRID_HALF_CELLS]`), `cplane_y` (`[yx, yy, yz, major_step_mm]`), and up to `MAX_CLIP_PLANES = 6` camera-anchored `clip_planes`, allowing `grid.wgsl`, `mesh.wgsl`, `ribbon.wgsl`, and `clip.wgsl` to orient the finite Rhino3D drafting grid and evaluate arbitrary solid cross-sections in a single uniform bind.

### Finite McNeel Rhino3D `CPlane` grid with homogeneous near-plane clip (`crates/render/src/shaders/grid.wgsl:27:124`)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/grid.wgsl:27:124"
```

Instances `0..120` draw all non-axis minor (`100 mm`) and major (`1,000 mm` + outer border `±3,000 mm`) lines first, followed by instance `120` (Red `X`-axis), `121` (Green `Y`-axis), and `122` (Blue `+Z` normal tick) so colored axes sit cleanly above grey intersections. Clipping `c0` and `c1` against `d = c.w - c.z >= 0` prevents long `6 m` grid lines from flipping when one endpoint passes behind the eye!

### Half-res `Depth32Float` GTAO & footprint-culled floor contact shadows (`crates/render/src/shaders/ssao.wgsl:101:192`)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ssao.wgsl:101:192"
```

Because `grid_pipe` disables `depth_write`, bare floor and grid-line pixels both carry `z == 0.0` in `Depth32Float`: `fs_ao` tests the ray-`CPlane` hit against `u.footprint` (returning `1.0` immediately on distant empty sky/floor) and marches `12 × 4` IGN-jittered samples against `z > 0` solid occluders (`h = dot(delta, n_up) > 0.8 mm`), while solid pixels (`z > 0`) integrate `3` cosine-weighted Jimenez GTAO horizon slices (`gtao_arc`) before bilateral upsampling in `fs_composite_y`.

### Session Viewer `12 px` (`0.60`-aspect) SDF arrowheads & tucked shafts (`crates/render/src/shaders/ribbon.wgsl:128:232`)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl:128:232"
```

Matching Session Viewer's `arrow.wgsl`, `vs_main` sizes each arrowhead to `head_len = 12.0 * pen` with half-width `head_half = 0.30 * head_len` (`0.60` full-width/length), shortens `along_end` so the rectangular shaft tucks cleanly inside the triangle base instead of poking past the sharp tip, and evaluates exact signed pixel distance `tri_dist_px` in `fs_main` for subpixel anti-aliased edges and bright yellow (`#ffff00`) selection highlights.

## Build

### Step 1 · `crates/render/Cargo.toml`

- **What you're building:** `L1` render manifest linking `wgpu 29`, `png`, `ab_glyph`, native-only `pollster`, and test-only `naga`.
- **Key invariant:** Zero `egui`, `eframe`, `winit`, or `rfd` dependencies—`crates/render` compiles identically for headless servers and browser WASM.
- **Watch out for:** Gate `pollster` behind `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]` because WebAssembly cannot block the browser main thread.

```toml
--8<-- "laika_viewer/crates/render/Cargo.toml"
```

### Step 2 · `crates/render/src/device.rs`

- **What you're building:** `DisplayStyle` (`ShadedEdges`, `Shaded`, `Wireframe`, `Arctic`, `XRay`), `GRID_INSTANCE_COUNT` (`123`), `304 B` `FrameUniform` (`as_bytes`), and `RenderDevice`.
- **Key invariant:** `DisplayStyle::Arctic.draws_edges()` returns `true` so standalone curves, load arrows, and delicate crease outlines remain visible in Arctic shadow mode.
- **Watch out for:** Every field in `FrameUniform` is `16`-byte aligned (`19 × 16 = 304 B`), verified at compile time by `size_of::<FrameUniform>() == 304`.

```rust
--8<-- "laika_viewer/crates/render/src/device.rs"
```

### Step 3 · `crates/render/src/widget_mesh.rs`

- **What you're building:** Procedural 3D lathed Gumball mesh (`GizmoVertex`, 24-sided `2.2 px` shafts, `5.5 px` cones, `5 px` scale spheres, `1.8 px` quarter-torus rotation arcs, `[22..38]^2 px` planar slabs, and `7 px` grey centre hub) across all `13` handles (`0..=12`).
- **Key invariant:** Mesh coordinates are authored once in constant CSS pixels and scaled on the GPU by `mm_per_px` inside `gizmo.wgsl`.

```rust
--8<-- "laika_viewer/crates/render/src/widget_mesh.rs"
```

### Step 4 · `crates/render/src/packet.rs`

- **What you're building:** `ScenePacket` (`geom_revision`, cached per-row `local_bounds` & `solid_rows`, Arvo's `9`-multiply `row_world_bounds`, `O(instances)` `ambient()` & `floor_footprint()`) and `GizmoDrawState`.
- **Key invariant:** Computing `ambient()` and `floor_footprint()` from cached `local_bounds` instead of scanning `200,000+` vertices keeps per-frame drag updates under `5 µs`!

```rust
--8<-- "laika_viewer/crates/render/src/packet.rs"
```

### Step 5 · `crates/render/src/pipelines.rs`

- **What you're building:** `DEPTH_FORMAT` (`Depth32Float`), VBO attribute layouts, `build_pipeline`, `build_gizmo_pipelines` (`4x MSAA` 3D mesh + premultiplied tile composite), and `begin_cad_pass`.
- **Key invariant:** `begin_cad_pass` clears `Depth32Float` to `0.0` on the base pass (`Some(clear)`) and reloads both color and depth (`None`) on the post-SSAO overlay pass!

```rust
--8<-- "laika_viewer/crates/render/src/pipelines.rs"
```

### Step 6 · `crates/render/src/shaders.rs`

- **What you're building:** Compile-time `include_str!` WGSL constants for all `6` core studio passes (`mesh`, `ribbon`, `point`, `grid`, `gizmo`, `ssao`) plus a `naga` front-end parser test.
- **Key invariant:** `all_six_studio_wgsl_shaders_parse_cleanly_under_naga` catches WGSL syntax or type errors on every `cargo xtest` run even on headless runners without a GPU.

```rust
--8<-- "laika_viewer/crates/render/src/shaders.rs"
```

### Step 7 · `crates/render/src/shaders/mesh.wgsl`

- **What you're building:** Solid surface shader with `oct32_decode`, `cofactor_normal`, multi-plane section discard, Studio lighting, `Arctic` shading preserving authored `FLAG_NODE_COLOR` materials (such as `#AD8D68` timber connectors), and bright Session Viewer yellow selection (`mix(lit, vec3(1.0, 0.95, 0.08), 0.70)`).
- **Key invariant:** Keeping unoccluded `Arctic` surfaces crisp lets `SsaoPass`'s alpha-blended GTAO and ground contact shadows sculpt concave creases and floor junctions with clean architectural contrast.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/mesh.wgsl"
```

### Step 8 · `crates/render/src/shaders/ribbon.wgsl`

- **What you're building:** Screen-space anti-aliased quad extrusion (`corners 0..6` with tucked shaft end `along_end`) + Session Viewer `12 px` (`0.60`-aspect) SDF vector arrowheads (`corners 6..9`, `tri_dist_px`) with `oct16×2` hidden-line culling.
- **Key invariant:** Tucking the shaft inside `head_len` prevents rectangular line caps from protruding past sharp vector tips while `tri_dist_px` anti-aliases all three triangle edges cleanly.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl"
```

### Step 9 · `crates/render/src/shaders/point.wgsl`

- **What you're building:** Dual-mode billboard shader drawing crisp `1 px`-ringed CAD reference points (`0x80008000u`) and lit spherical `PointCloud` splats (`oct32` normal).
- **Key invariant:** Reconstructing `z = sqrt(1 - r^2)` across each circular splat gives dense `.xyz` survey scans true 3D relief even without surface triangulation.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/point.wgsl"
```

### Step 10 · `crates/render/src/shaders/grid.wgsl`

- **What you're building:** Finite McNeel Rhino3D `CPlane` construction grid (`±30` minor `100 mm` cells, `1,000 mm` major lines + outer rectangular border, Red `X`-axis, Green `Y`-axis, and Blue `+Z` normal tick).
- **Key invariant:** Zero radial fog fade—every grid line renders as an exact `1 px` screen-space anti-aliased physical quad right out to the crisp finite `CPlane` perimeter!

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/grid.wgsl"
```

### Step 11 · `crates/render/src/shaders/ssao.wgsl`

- **What you're building:** `SsaoUniform` (`144 B`), `fs_ao` (half-res IGN-jittered Jimenez GTAO + footprint-culled `12 × 4` 3D `CPlane` floor contact shadow), `fs_blur_x`, and `fs_composite_y` (depth-aware bilateral upsample + anti-aliased exterior-only `silhouette` against `z <= 0` background so smooth NURBS/vault interiors never receive false depth-jump scratches).
- **Key invariant:** Checking actual 3D height `h = dot(delta, n_up)` and planar reach `d_xy <= r_gnd` prevents foreground objects near the camera from casting false screen-space halos onto distant floors, while bilateral depth weights preserve razor-sharp full-res object silhouettes!

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ssao.wgsl"
```

### Step 12 · `crates/render/src/shaders/gizmo.wgsl`

- **What you're building:** Shaded 3D Gumball mesh shader (`vs_mesh`/`fs_mesh` with hemisphere view-key lighting and warm gold hover highlight `vec3(0.96, 0.68, 0.08)`) plus premultiplied tile compositor (`vs_comp`/`fs_comp`).
- **Key invariant:** Sub-viewport projection into a depth-cleared (`LoadOp::Clear(0.0)`) `4x MSAA` tile lets the 3D Gumball self-occlude cleanly while always drawing on top of scene solids!

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/gizmo.wgsl"
```

### Step 13 · `crates/render/src/ssao.rs`

- **What you're building:** `SsaoUniform::from_camera` and `SsaoPass` managing half/DPR-scaled (`(1.0 / ppp).clamp(0.25, 0.5)`) `R8Unorm` ping-pong textures (`ping_tex`, `pong_tex`) and the 3-stage `ao_pipe` -> `blur_x_pipe` -> `composite_pipe` pass encoder.
- **Key invariant:** `Depth32Float` is never bound as both a `depth_stencil_attachment` and a `TEXTURE_BINDING` in the same `wgpu::RenderPass`, satisfying strict WebGPU resource barrier rules.

```rust
--8<-- "laika_viewer/crates/render/src/ssao.rs"
```

### Step 14 · `crates/render/src/scene_gpu.rs`

- **What you're building:** `SceneGpu` managing split `(geom_revision, revision)` GPU uploads, `AnchorRebase`, `translucent_pipe` (`opacity < 1.0`), `draw_base_pass`, `draw_overlay_pass`, and `draw_gizmo_pass`.
- **Key invariant:** When `packet.geom_revision` is unchanged (e.g. moving `453` timber solids at `80 fps`), `SceneGpu::upload` updates `instance_buf` and `translation_buf` **in-place** via `queue.write_buffer` with zero `wgpu::Buffer` allocations and zero vertex/index re-uploads!

```rust
--8<-- "laika_viewer/crates/render/src/scene_gpu.rs"
```

### Step 15 · `crates/render/src/gizmo_gpu.rs`

- **What you're building:** `GizmoOverlayGpu` managing the dedicated `4x MSAA` cropped Gumball color/resolve/depth tile and `GizmoUniform` (`128 B`) sub-viewport projection.
- **Key invariant:** Clearing the tile's `Depth32Float` attachment to `0.0` lets the 3D shafts, cones, scale spheres, and rotation torus arcs self-occlude cleanly while always compositing on top of scene solids.

```rust
--8<-- "laika_viewer/crates/render/src/gizmo_gpu.rs"
```

### Step 16 · `crates/render/src/clip.rs`

- **What you're building:** `SectionPass` encoding up to `6` arbitrary `Clipping Plane`s with additive `R16Float` front/back winding accumulation (`winding > 0.5`) for solid cross-section caps plus Eye-Dome Lighting (`EDL`) for dense `PointCloud` scans.
- **Key invariant:** Only `FLAG_CLOSED_SOLID` objects contribute to the signed winding count, so open shells and curves clip cleanly without false section fills.

```rust
--8<-- "laika_viewer/crates/render/src/clip.rs"
```

### Step 17 · `crates/render/src/shaders/clip.wgsl`

- **What you're building:** `clip.wgsl` multi-plane solid section-cap winding & resolve shaders (`vs_winding`, `fs_winding`, `fs_cap_resolve`) plus `fs_edl` `Depth32Float` Eye-Dome Lighting shader.
- **Key invariant:** Intersecting the eye ray with each active clip plane in camera-anchored millimetre space reconstructs exact Reverse-Z cap depth so subsequent edge and Gumball passes depth-test accurately against section caps!

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/clip.wgsl"
```

## Run and observe

Validate all six studio WGSL shaders (`mesh`, `ribbon`, `point`, `grid`, `gizmo`, `ssao`) under `naga` and check both native and `wasm32` targets right now:

```sh
cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-render
cargo check -p laika-viewer-render --target wasm32-unknown-unknown
```

## Predict and try

Predict what happens in `ssao.wgsl` if `grid_pipe` in `scene_gpu.rs` had `depth_write = true` instead of `depth_write = false`:

- Every `1 px` Rhino3D grid line on `Z = 0` would write `z > 0.0` into `Depth32Float`, causing `fs_ao` to treat grid pixels as solid geometry rather than `z == 0.0` floor pixels and interrupting smooth ground contact shadows along grid lines!
- Keeping `depth_write = false` on `grid_pipe` lets `Depth32Float` occlude grid lines behind solids while keeping `z == 0.0` across the entire `CPlane` floor so `SsaoPass` casts continuous soft shadows right over the grid.

## Question and answer

**Why does `mesh.wgsl` transform normals with the `3×3` cofactor matrix `adj(M)` instead of `(inst.model * vec4(n, 0.0)).xyz`?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Take a `45°` bevel face with normal `n = (1, 0, 1) / sqrt(2)` and scale `X` by `10` (`M = diag(10, 1, 1)`). The stretched surface becomes nearly horizontal (`slope 1/10`, true normal `(1, 0, 10) / sqrt(101)`), whereas `M * n` points nearly horizontal `(10, 0, 1)`!

    **The answer:** Surface normals are covectors that transform by `(M^-1)^T`. Because `adj(M) = det(M) * (M^-1)^T` is a pure polynomial of three cross products (`cross(c1, c2)`, `cross(c2, c0)`, `cross(c0, c1)`), normalizing `adj(M) * n` gives the exact perpendicular normal under arbitrary non-uniform scaling without ever dividing by a near-zero determinant.

## Validation

Verified via `cargo clippy -p laika-viewer-render -- -D warnings` (`0` warnings), `naga` WGSL validation of all `6` studio shaders, `cargo check -p laika-viewer-render --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 04`).

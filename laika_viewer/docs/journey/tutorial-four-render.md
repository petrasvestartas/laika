# Tutorial 4 · WGPU 29 Reverse-Z passes, Rhino3D CPlane grid and GTAO Arctic shadows

## Goal

Build the core rendering pipelines of `L1` `laika-viewer-render` (`device`, `packet`, `pipelines`, `shaders`, `ssao`, `scene_gpu`, and six WGSL passes: `mesh`, `ribbon`, `point`, `grid`, `ssao`, and `gizmo`) with `naga` shader validation, a **finite McNeel Rhino3D `CPlane` construction grid** (`grid.wgsl`, zero radial fade!), **`Depth32Float`-driven Jimenez GTAO + 3D ground-contact `Arctic` shadows** (`ssao.wgsl` + `SsaoPass`), cofactor normal lighting, translucent faces with visible hidden edges, X-Ray, and backface-culled screen-space strokes.

![Arctic chalk shading with the black silhouette outline and soft GTAO contact shading over a bicubic NURBS wave canopy, revolved NURBS vessel, cylindrical BRep columns, and finite CPlane grid](../screenshots/tutorials/t04.png)

> **Preview note:** The render above previews the finite Rhino3D `CPlane` grid and `SsaoPass` Arctic contact shadows you write in this tutorial; in the very next lesson ([Tutorial 5](tutorial-five-picking.md)) you wire offscreen PNG readback (`target/tutorial-05-pick.png`), and in [Tutorial 8](tutorial-eight-commands.md)–[Tutorial 9](tutorial-nine-ui.md) typing **`arctic`** in the Command Dock (or pressing `G`) toggles these shadows live at `60 fps`!

## How it works

`RenderDevice` wraps `(wgpu::Device, wgpu::Queue)` capped to portable `256 MiB` WebGPU buffer limits so the exact same `SceneGpu` and `SsaoPass` run headlessly in the CLI and interactively inside `eframe` on desktop and WebAssembly:

- **McNeel Rhino3D Finite `CPlane` Grid (`grid.wgsl`):** Instead of a fullscreen fog-faded quad that blurs and disappears at grazing angles, `grid.wgsl` extrudes `123` instanced screen-space anti-aliased physical hairlines (`±30` minor `100 mm` cells = `6 m × 6 m`, major `1,000 mm` lines including the crisp rectangular outer perimeter, full Rhino Red `X` and Green `Y` axes, and a Blue `+Z` `CPlane` normal tick) with exact homogeneous near-plane clipping (`c.w - c.z >= 0`) and **zero radial distance fade**.
- **Jimenez GTAO + 3D Ground Contact Shadows (`ssao.wgsl`, `ssao.rs`):** After `draw_base_pass` writes `Depth32Float`, `SsaoPass::encode` runs three fullscreen passes using two cached `1 byte/px` `R8Unorm` ping-pong targets: `fs_ao` unprojects `Depth32Float` in camera-anchored millimetre space to integrate `6`-slice Jimenez GTAO horizon occlusion on solids (`z > 0`) AND `16`-direction 3D `CPlane` floor contact & skylight shadows beneath objects (`z == 0`), then `fs_blur_x` and `fs_composite_y` apply a separable `9`-tap cross-bilateral filter (`(zq > 0) == (zc > 0)` silhouette guard) before `draw_overlay_pass` composites crisp CAD creases and Gumball handles on top!

![176-byte FrameUniform, Rhino3D CPlane grid + GTAO Arctic floor shadows, and hidden-line ribbon extrusion](../screenshots/tutorials/explain-04-render.png)

## Prerequisites and owned files

Requires [Tutorial 2](tutorial-two-geometry.md) and [Tutorial 3](tutorial-three-mesh.md). Owns **13 files** in `crates/render/` (every file `<= 280` lines):

1. `crates/render/Cargo.toml`
2. `crates/render/src/device.rs`
3. `crates/render/src/packet.rs`
4. `crates/render/src/pipelines.rs`
5. `crates/render/src/shaders.rs`
6. `crates/render/src/shaders/mesh.wgsl`
7. `crates/render/src/shaders/ribbon.wgsl`
8. `crates/render/src/shaders/point.wgsl`
9. `crates/render/src/shaders/grid.wgsl`
10. `crates/render/src/shaders/ssao.wgsl`
11. `crates/render/src/shaders/gizmo.wgsl`
12. `crates/render/src/ssao.rs`
13. `crates/render/src/scene_gpu.rs`

### Append-only checkpoint slice (`Stage 04`)

Append `wgpu`, `png`, `ab_glyph`, `pollster`, and `laika-viewer-render` to root `Cargo.toml`, write the 6-module `Stage 04` `crates/render/src/lib.rs` stub below ([Tutorial 5](tutorial-five-picking.md) expands `crates/render/src/lib.rs` with `snapshot`, `pick`, `canvas`, `visuals`, and `diagram`), and append `pub use laika_viewer_render as render;` to `src/lib.rs`:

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
// Interim crates/render/src/lib.rs for Stage 04 (completed in Tutorial 5 Step 9):
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
pub mod device;
pub mod packet;
pub mod pipelines;
pub mod scene_gpu;
pub mod shaders;
pub mod ssao;
```

```rust
// Append to src/lib.rs:
pub use laika_viewer_render as render;
```

## Core code walkthrough

### 16-byte-aligned `176 B` `FrameUniform` with `CPlane` basis (`crates/render/src/device.rs:56:134`)

```rust
--8<-- "laika_viewer/crates/render/src/device.rs:56:134"
```

`FrameUniform` packs `cplane_x` (`[xx, xy, xz, GRID_HALF_CELLS]`) and `cplane_y` (`[yx, yy, yz, major_step_mm]`) alongside the anchored `cplane_origin` and `section_plane`, allowing `grid.wgsl` to orient the finite Rhino3D drafting grid onto `WorldXY`, `WorldXZ`, `WorldYZ`, or any 3-point custom `CPlane`.

### Finite McNeel Rhino3D `CPlane` grid with homogeneous near-plane clip (`crates/render/src/shaders/grid.wgsl:24:95`)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/grid.wgsl:24:95"
```

Instances `0..120` draw all non-axis minor (`100 mm`) and major (`1,000 mm` + outer border `±3,000 mm`) lines first, followed by instance `120` (Red `X`-axis), `121` (Green `Y`-axis), and `122` (Blue `+Z` normal tick) so colored axes sit cleanly above grey intersections. Clipping `c0` and `c1` against `d = c.w - c.z >= 0` prevents long `6 m` grid lines from flipping when one endpoint passes behind the eye!

### `Depth32Float` GTAO & 3D `CPlane` ground contact shadows (`crates/render/src/shaders/ssao.wgsl:90:194`)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ssao.wgsl:90:194"
```

Because `grid_pipe` disables `depth_write`, bare floor and grid-line pixels both carry `z == 0.0` in `Depth32Float`: `fs_ao` intersects the eye ray with the active `CPlane` and marches `16` jittered directions against surrounding `z > 0` solid occluders (`h = dot(delta, n_up) > 0.8 mm`), casting seamless soft contact shadows across both the studio floor and the Rhino3D grid lines! On solid pixels (`z > 0`), `fs_ao` integrates Jimenez GTAO cosine-weighted horizon slices (`gtao_arc`) to darken concave pockets, through-holes, and beam-column soffits.

### Multiplicative Reverse-Z bias & `oct16×2` back-edge culling (`crates/render/src/shaders/ribbon.wgsl:79:120`)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl:79:120"
```

In opaque solid modes (`ShadedEdges`, `Arctic`) with fully opaque faces and no active section cut, `vs_main` decodes both adjacent face normals `(n0, n1)` from `s.facing_oct` and culls back-facing edges in the vertex stage, while `bias_reverse_z` nudges visible creases toward the eye by `0.04%`. With translucent faces (`frame.light_dir.w < 1`) every edge survives, so hidden edges can show through.

## Build

### Step 1 · `crates/render/Cargo.toml`

- **What you're building:** `L1` render manifest linking `wgpu 29`, `png`, `ab_glyph`, native-only `pollster`, and test-only `naga`.
- **Key invariant:** Zero `egui`, `eframe`, `winit`, or `rfd` dependencies—`crates/render` compiles identically for headless servers and browser WASM.
- **Watch out for:** Gate `pollster` behind `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]` because WebAssembly cannot block the browser main thread.

```toml
--8<-- "laika_viewer/crates/render/Cargo.toml"
```

### Step 2 · `crates/render/src/device.rs`

- **What you're building:** `DisplayStyle` (`ShadedEdges`, `Shaded`, `Wireframe`, `Arctic`, `XRay`), `GRID_INSTANCE_COUNT` (`123`), `176 B` `FrameUniform`, and `RenderDevice`.
- **Key invariant:** `DisplayStyle::Arctic.draws_edges()` returns `true` so standalone curves, load arrows, and delicate crease outlines remain visible in Arctic shadow mode.
- **Watch out for:** Every field in `FrameUniform` is `16`-byte aligned (`11 × 16 = 176 B`), verified at compile time by `size_of::<FrameUniform>() == 176`.

```rust
--8<-- "laika_viewer/crates/render/src/device.rs"
```

### Step 3 · `crates/render/src/packet.rs`

- **What you're building:** `ScenePacket`, `GizmoDrawState`, GPU VBO/IBO/SSBO upload helpers (`upload_buffers`, `upload_rebased_translations`), and `build_gizmo_segments`.
- **Key invariant:** Empty scenes upload a minimal non-zero dummy `InstanceRow` / VBO buffer so `wgpu` bind groups and vertex slots remain valid even on blank documents.
- **Watch out for:** Subtract `anchor_mm` from `gizmo.origin_mm` in `f64` before building the 3 RGB Gumball axis strokes.

```rust
--8<-- "laika_viewer/crates/render/src/packet.rs"
```

### Step 4 · `crates/render/src/pipelines.rs`

- **What you're building:** `DEPTH_FORMAT` (`Depth32Float`), VBO attribute layouts, `build_pipeline`, `build_gizmo_pipeline`, and `begin_cad_pass`.
- **Key invariant:** `begin_cad_pass` clears `Depth32Float` to `0.0` on the base pass (`Some(clear)`) and reloads both color and depth (`None`) on the post-SSAO overlay pass!
- **Watch out for:** `stroke_vbo_layout` and `marker_vbo_layout` set `VertexStepMode::Instance`, avoiding WGSL `vec3<f32>` storage-buffer `16`-byte alignment traps.

```rust
--8<-- "laika_viewer/crates/render/src/pipelines.rs"
```

### Step 5 · `crates/render/src/shaders.rs`

- **What you're building:** Compile-time `include_str!` WGSL constants for all `6` core studio passes (`mesh`, `ribbon`, `point`, `grid`, `gizmo`, `ssao`) plus a `naga` front-end parser test.
- **Key invariant:** `all_six_studio_wgsl_shaders_parse_cleanly_under_naga` catches WGSL syntax or type errors on every `cargo xtest` run even on headless runners without a GPU.
- **Watch out for:** `pick.wgsl` is embedded in `pick.rs` in [Tutorial 5](tutorial-five-picking.md), so `Stage 04` has zero forward file references.

```rust
--8<-- "laika_viewer/crates/render/src/shaders.rs"
```

### Step 6 · `crates/render/src/shaders/mesh.wgsl`

- **What you're building:** Solid surface shader with `oct32_decode`, `cofactor_normal`, section-plane discard + backface cut tint, Studio lighting, the light-grey `Arctic` chalk (`0.916`, or the object's own colour when its node carries one), and selection/hover highlights.
- **Key invariant:** `Arctic` lights only with a soft sky dome (`0.72` below to `1.0` above, gamma-encoded), so tops read `233`, walls `218` and the outline, creases and GTAO carry the shape, as in Wood's documentation drawings.
- **Watch out for:** `FLAG_HIDDEN` (`bit 2 = 4u`) collapses hidden vertices outside the clip volume (`vec4(2.0, 2.0, 2.0, 1.0)`) without rebuilding the scene VBO!

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/mesh.wgsl"
```

### Step 7 · `crates/render/src/shaders/ribbon.wgsl`

- **What you're building:** Screen-space anti-aliased quad extrusion (`corners 0..6`) + `12 px` directional arrowhead triangles (`corners 6..9`) with `oct16×2` hidden-line culling.
- **Key invariant:** Creases keep full ink in every style; in `Arctic` the bold silhouette comes from `OutlinePass` ([Tutorial 5](tutorial-five-picking.md)), so creases stay at the thin pen width.
- **Watch out for:** Disable `facing_oct` back-edge culling automatically in `Wireframe` (`2.0`), `XRay` (`4.0`), with translucent faces, or when a section plane slices open interiors.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl"
```

### Step 8 · `crates/render/src/shaders/point.wgsl`

- **What you're building:** Dual-mode billboard shader drawing crisp `1 px`-ringed CAD reference points (`0x80008000u`) and lit spherical `PointCloud` splats (`oct32` normal).
- **Key invariant:** Reconstructing `z = sqrt(1 - r^2)` across each circular splat gives dense `.xyz` survey scans true 3D relief even without surface triangulation.
- **Watch out for:** Discard fragments with `r > 1.0` so square billboards clip cleanly to circles in the depth buffer.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/point.wgsl"
```

### Step 9 · `crates/render/src/shaders/grid.wgsl`

- **What you're building:** Finite McNeel Rhino3D `CPlane` construction grid (`±30` minor `100 mm` cells, `1,000 mm` major lines + outer rectangular border, Red `X`-axis, Green `Y`-axis, and Blue `+Z` normal tick).
- **Key invariant:** Zero radial fog fade—every grid line renders as an exact `1 px` screen-space anti-aliased physical quad right out to the crisp finite `CPlane` perimeter!
- **Watch out for:** Keep `depth_write = false` on `grid_pipe` so solids occlude grid lines behind them while `ssao.wgsl` still sees `z == 0.0` floor pixels underneath objects.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/grid.wgsl"
```

### Step 10 · `crates/render/src/shaders/ssao.wgsl`

- **What you're building:** `SsaoUniform` (`128 B`), `fs_ao` (Jimenez GTAO + `16`-ray 3D `CPlane` floor contact shadow), `fs_blur_x`, and `fs_composite_y` (`9`-tap separable cross-bilateral filter).
- **Key invariant:** Checking actual 3D height `h = dot(delta, n_up)` and planar reach `d_xy <= r_gnd` prevents foreground objects near the camera from casting false screen-space halos onto distant floors, and the floor term stays soft (at most `30%` darkening).
- **Watch out for:** Reject blur taps where `(zq > 0.0) != (zc > 0.0)` so solid crease shadows never bleed across object silhouettes onto the floor.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ssao.wgsl"
```

### Step 11 · `crates/render/src/shaders/gizmo.wgsl`

- **What you're building:** Always-on-top RGB Gumball axis & arrowhead shader highlighting hovered/dragged handles (`active_flag != 0`) in warm gold.
- **Key invariant:** `Gizmo` handle coordinates are already subtracted against `anchor_mm` on the CPU, so `gizmo.wgsl` projects `g.p0` and `g.p1` directly through `frame.view_proj`.
- **Watch out for:** Guard zero-length axis projections (`length(d) <= 1e-3`) when looking straight down an active axis.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/gizmo.wgsl"
```

### Step 12 · `crates/render/src/ssao.rs`

- **What you're building:** `SsaoUniform::from_camera` and `SsaoPass` managing cached `R8Unorm` ping-pong textures (`ping_tex`, `pong_tex`), the `ground_shadow` switch, and the 3-stage `ao_pipe` -> `blur_x_pipe` -> `composite_pipe` pass encoder.
- **Radii relative to the view:** occlusion reaches `1.5%` and the floor shadow `5%` of the camera distance, so a fitted scene gets subtle crease shading and a tight contact shadow at any scale—never a dark halo around the silhouette.
- **Key invariant:** `Depth32Float` is never bound as both a `depth_stencil_attachment` and a `TEXTURE_BINDING` in the same `wgpu::RenderPass`, satisfying strict WebGPU resource barrier rules.
- **Watch out for:** Lazily resize `ping_tex` and `pong_tex` only when `[pw, ph]` changes so `60 fps` orbit in `Arctic` mode allocates zero GPU textures per frame!

```rust
--8<-- "laika_viewer/crates/render/src/ssao.rs"
```

### Step 13 · `crates/render/src/scene_gpu.rs`

- **What you're building:** `SceneGpu` managing revision-tracked GPU buffer uploads, `AnchorRebase`, `translucent_pipe` (`opacity < 1.0`), `draw_base_pass`, and `draw_overlay_pass`.
- **See-through faces:** below full opacity (outside X-Ray) `draw_base_pass` draws the edges first and the translucent faces over them, so each face layer veils the hidden edges by its opacity while `draw_overlay_pass` redraws the visible ones crisp.
- **Key invariant:** Splitting `draw_base_pass` (`grid` + `solids`) from `draw_overlay_pass` (`ribbons` + `points` + `gizmo`) lets `SsaoPass` darken solids and floor grids without darkening foreground ink lines or the 3D Gumball!
- **Watch out for:** Switch automatically to `translucent_pipe` (`depth_write = true, alpha_blend = true`) whenever `opacity < 0.999`.

```rust
--8<-- "laika_viewer/crates/render/src/scene_gpu.rs"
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

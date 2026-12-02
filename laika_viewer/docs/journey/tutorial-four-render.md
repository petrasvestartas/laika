# Tutorial 4 · WGPU 29 Reverse-Z passes, flat CAD shading, Potree EDL splats, CPlane grid and GTAO Arctic shadows

## Goal

Build the core rendering pipelines of `L1` `laika-viewer-render` (`clip`, `device`, `gizmo_gpu`, `packet`, `pipelines`, `scene_gpu`, `shaders`, `ssao`, `widget_mesh`, and all **7 WGSL studio shaders**: `mesh`, `ribbon`, `point`, `grid`, `ssao`, `gizmo`, and `clip`) with `naga` shader validation, **flat unlit CAD colors by default**, **`session_viewer` Potree world-spaced `PointCloud` splats + Reverse-Z Eye-Dome Lighting (`fs_edl`)**, a **finite McNeel Rhino3D `CPlane` construction grid** (`grid.wgsl`, zero radial fade!), **half-res `R8Unorm` Jimenez GTAO + 3D `CPlane` floor contact `Arctic` shadows + exterior-only silhouettes** (`ssao.wgsl` + `SsaoPass`), multi-plane solid section caps (`SectionPass`), and `12 px` (`0.60`-aspect) SDF vector arrowheads.

![McNeel Rhino3D-style Arctic GTAO crease & floor contact shadows over a bicubic NURBS wave canopy, revolved NURBS vessel, cylindrical BRep columns, and finite CPlane grid](../screenshots/tutorials/t04.png)

> **Preview note:** The render above previews the finite Rhino3D `CPlane` grid and `SsaoPass` Arctic contact shadows you write in this tutorial; in the very next lesson ([Tutorial 5](tutorial-five-picking.md)) you wire offscreen PNG readback (`target/tutorial-05-pick.png`), and in [Tutorial 8](tutorial-eight-commands.md)–[Tutorial 9](tutorial-nine-ui.md) typing **`arctic`** in the Command Dock (or pressing **`A`**) toggles these shadows live at `60 fps`!

## How it works

`RenderDevice` wraps `(wgpu::Device, wgpu::Queue)` capped to portable `256 MiB` WebGPU buffer limits so the exact same `SceneGpu`, `SectionPass`, and `SsaoPass` run headlessly in the CLI and interactively inside `eframe` on desktop and WebAssembly:

- **Three Shading Regimes (`mesh.wgsl`, `device.rs`) — Flat Color by Default:** `RenderOptions::default()` sets `lighting: false` (`frame.view_flags.x < 0.5`) and `uses_post_pass() == false`, rendering **pure flat unlit CAD colors (`lit = base`) + crisp black edges** with zero AO post-passes for instant viewport clarity. Toggling `View Lighting On` (`view_flags.x > 0.5`) activates `cofactor_normal` + Studio key/fill/hemisphere shading, while `Arctic` (`style == 3`, toggled via `arctic` or **`A`**) renders `0.865` architectural chalk on default solids while preserving `FLAG_NODE_COLOR | FLAG_FACE_OVERRIDE` timber/connector tints beneath half-res GTAO + floor shadows.
- **`session_viewer` Potree World-Spaced Splats + Reverse-Z Eye-Dome Lighting (`point.wgsl`, `clip.wgsl`):** Dense `PointCloud` scans store negated mean point spacing `d.radius_px = -spacing_mm`, project world disc radius `world_r` identically in perspective and orthographic via `proj_y`, snap each quad `[px_i - ir, px_i + ir + 1]` to integer pixels with exact unbiased `ndc.z` (preserving hardware Early-Z without `frag_depth`), and pass through `SectionPass::encode_points_edl` (`fs_edl`), where scale-invariant `me = -log2(d)` darkens depth discontinuities (`rgb *= max(exp(-sum * 75.0 * edl), 0.25)`) while skipping empty sky (`nd <= 0.0`) and `alpha == 0.5` CAD `Point` markers.
- **McNeel Rhino3D Finite `CPlane` Grid (`grid.wgsl`):** Instead of a fullscreen fog-faded quad that blurs and disappears at grazing angles, `grid.wgsl` extrudes `123` instanced screen-space anti-aliased physical hairlines (`±30` minor `100 mm` cells = `6 m × 6 m`, major `1,000 mm` lines including the crisp rectangular outer perimeter, full Rhino Red `X` and Green `Y` axes, and a Blue `+Z` `CPlane` normal tick) with exact homogeneous near-plane clipping (`c.w - c.z >= 0`) and **zero radial distance fade**.
- **Half-Res `R8Unorm` Jimenez GTAO, 3D Floor Shadows & Exterior Silhouettes (`ssao.wgsl`, `ssao.rs`):** When `opts.uses_post_pass()` is active, `SsaoPass::encode` evaluates AO at `scale = (1.0 / ppp.max(1.0)).clamp(0.25, 0.5)` inside two `1 byte/px` `R8Unorm` ping-pong targets (`~4 ms/frame` on the `654`-object connected Wood floor!): `fs_ao` culls floor rays outside the cached scene XY `footprint`, integrates `12`-dir × `4`-step 3D `CPlane` floor contact shadows (`z <= 0.0`, `reach = r_gnd * 6.0`, `elev = max(delta.z / length(delta) - 0.04, 0.0)`) and IGN-jittered `3`-slice Jimenez GTAO on solids (`z > 0.0`), `fs_blur_x` runs a `7`-tap depth-aware horizontal blur, and `fs_composite_y` performs a `2×5` depth-aware bilateral upsample while compositing full-resolution exterior-only background silhouettes (`zc <= 0.0` bordering `zq > 0.0`) before `encode_overlay_pass` draws crisp screen-affine board-to-board CAD edges, `12 px` (`0.60`-aspect) SDF vector arrowheads, and `4x MSAA` 3D Gumball handles on top!
- **Crisp Board-to-Board Seams, Pixel-Square `band_area` AA & Screen-Affine Plane Visibility (`ribbon.wgsl`, `gizmo_gpu.rs`):** Naive hardware depth-tested edge quads Z-fight where two boards touch side-by-side (their lateral `±1.5 px` wings land up-slope on the tilted neighbor face, clipping `50%` of coplanar seams and `100%` of `90°` concave valleys while leaving sky silhouettes `2×` thicker), whereas hardware `DepthBiasState.slope_scale` pushes `2°`-grazing ceiling planks behind hidden ribs underneath. Instead, `mesh_pipe` runs with **zero polygon bias**, and `SceneGpu::encode_overlay_pass` opens a color-only pass binding `Depth32Float` as `scene_depth`: `ribbon.wgsl` reconstructs exact screen-affine Reverse-Z board planes on both sides of the mathematical seam (`plane_z` + asymmetric minmod `axis_grad`), convolves the `1.5 × dpr` pen band against an exact unit pixel square (`box_cdf` + `band_area`, `0.00%` subpixel ripple at any angle), and orients `oct16×2` normals by `sign(det(model))` so mirrored `Xform` instances never cull front edges—working identically on `1×` Desktop and `2×` Retina WebGPU!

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

Append `wgpu`, `png`, `ab_glyph`, `pollster`, and `laika-viewer-render` to root `Cargo.toml`, write the **9-module** `Stage 04` `crates/render/src/lib.rs` stub below ([Tutorial 5](tutorial-five-picking.md) expands `crates/render/src/lib.rs` to all `15` modules with `snapshot`, `pick`, `pick_async`, `canvas`, `visuals`, and `diagram`), and append `pub use laika_viewer_render as render;` to `src/lib.rs`:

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
// Interim 9-module crates/render/src/lib.rs for Stage 04 (completed to 15 modules in Tutorial 5 Step 7):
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

### 16-byte-aligned `304 B` `FrameUniform` with `CPlane` basis, signed `±dpr` & `6` clip planes (`crates/render/src/device.rs:115:216`)

```rust
--8<-- "laika_viewer/crates/render/src/device.rs:115:216"
```

`FrameUniform` (`19 × 16 B = 304 B`) packs `cplane_x` (`[xx, xy, xz, GRID_HALF_CELLS]`), `cplane_y` (`[yx, yy, yz, major_step_mm]`), `view_flags` (`[lighting, backfaces, ±dpr_show_edges, point_size]` where `from_options_ppp` encodes `+dpr` when `show_edges` is on and `-dpr` when off, scaling physical edge/pick widths on Retina/HiDPI displays without adding a single byte to the `304 B` UBO!), `clip_opts` (`[clip_fill, edl_strength, orthographic, outlines]`), and up to `MAX_CLIP_PLANES = 6` camera-anchored `clip_planes`.

### Three shading regimes in `mesh.wgsl` — flat CAD color by default (`crates/render/src/device.rs:57:110`, `crates/render/src/shaders/mesh.wgsl:142:176`)

```rust
--8<-- "laika_viewer/crates/render/src/device.rs:57:110"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/mesh.wgsl:142:176"
```

`mesh.wgsl` separates surface appearance into three clean, orthogonal regimes controlled by `RenderOptions`:

1. **Default — Flat Unlit CAD Color (`RenderOptions::default().lighting == false`, `frame.view_flags.x < 0.5`):** Assigns `lit = base` directly with `show_edges: true` and `uses_post_pass() == false`—delivering exact authored layer/face RGB, crisp black topological/crease strokes, zero AO post-passes, and instant frame times!
2. **`View Lighting On` (`view.lighting`, `frame.view_flags.x > 0.5`):** Evaluates `cofactor_normal(inst.model, oct32_decode(v.normal_oct))` and shades with Studio hemisphere (`0.30..0.50`), key (`0.52 * ndl`), opposite fill (`0.22`), and subtle Blinn-Phong (`pow(..., 28.0) * 0.09`) lobes.
3. **`Arctic` (`DisplayStyle::Arctic`, `style == 3`, toggled with `arctic` or `A`):** Paints default solids in `0.865` architectural chalk (`vec3(0.865, 0.865, 0.858) * mix(0.72, 1.0, 0.5 + 0.5 * n.z)`) while preserving authored `FLAG_NODE_COLOR | FLAG_FACE_OVERRIDE` (`(in.flags & 2304u) != 0u`) timber beams and `#AD8D68` connector tints, which `SsaoPass` then sculpts with half-res `R8Unorm` GTAO, 3D floor contact shadows, and exterior silhouettes.

### `session_viewer` Potree world-spaced splats & scale-invariant Reverse-Z Eye-Dome Lighting (`crates/render/src/shaders/point.wgsl:120:192`, `crates/render/src/shaders/clip.wgsl:197:230`)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/point.wgsl:120:192"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/clip.wgsl:197:230"
```

Rendering millions of LiDAR/Potree survey points without subpixel shimmer, dropout, or muddy shading rests on three tightly coupled invariants across `point.wgsl` and `clip.wgsl`:

- **Unified Perspective & Orthographic World-Spaced Radius:** `laika-viewer-mesh` stores negated mean point spacing `d.radius_px = -spacing_mm` on `PointCloud` dots (`< 0.0`) vs positive pixel radii on standalone CAD `Point` markers (`>= 0.0`). In `vs_main`, `world_r = (-d.radius_px) * mscale * (eff_px / 6.0)` projects to screen pixels via `proj_y = length(vec3(frame.view_proj[0].y, frame.view_proj[1].y, frame.view_proj[2].y))` (`1 / tan(fov_y / 2)` in perspective where `c.w = -z_cam`, and `1 / ortho_half_height_mm` in orthographic where `c.w = 1.0`), so `rad = clamp(world_r * proj_y * (0.5 * vp.y) / max(c.w, 1.0e-5), r_min, 8.0)` works identically in **both** camera projections!
- **Pixel-Snapped Integer Discs & Hardware Early-Z:** Subpixel floating-point splat quads flicker between pixel centers, while writing fake spherical `@builtin(frag_depth)` disables GPU Early-Z and turns flat laser scans into blurry shaded beads. Snapping `[px_i - ir, px_i + ir + 1]` to exact integer pixel bounds (`ir = i32(ceil(rad - 0.5))`, trimming extreme corners via `corner_rr = 2.0 * f32(ir * ir) - 0.001`), keeping exact unbiased `ndc.z`, and outputting **flat unlit RGB** (`alpha = 1.0`, or two-sided Lambert `0.25 + 0.75 * abs(dot(nw, L))` when `view.lighting` and valid `oct32` normals are active, plus `#ffff00` yellow selection post-lighting) produces razor-sharp Potree discs at full Early-Z throughput.
- **Scale-Invariant Reverse-Z Eye-Dome Lighting (`fs_edl`):** `SectionPass::encode_points_edl` draws `point_pipe` into dedicated `cloud_color_tex` + `cloud_depth_tex` targets and resolves `fs_edl` back into the main framebuffer. Because perspective Reverse-Z depth is $d = z_{\text{near}} / z_{\text{eye}}$, taking `me = log_d(d) = -log2(d)` cancels $z_{\text{near}}$ completely between adjacent pixels:

$$\text{me} - \operatorname{log\_d}(\text{nd}) = -\log_2\!\left(\frac{z_{\text{near}}}{z_{\text{eye}}}\right) + \log_2\!\left(\frac{z_{\text{near}}}{z'_{\text{eye}}}\right) = \log_2\!\left(\frac{z_{\text{eye}}}{z'_{\text{eye}}}\right)$$

  Scaling a scan by `1,000×` or shifting `z_near` leaves every positive step-back `max(0.0, me - log_d(nd))` invariant! Crucially, neighbor taps with empty sky (`nd <= 0.0`) or standalone CAD `Point` markers (`alpha == 0.5 <= 0.75`) **must `continue;`**—preventing dark sky silhouettes around cloud borders, keeping `1`-pixel sparse clouds from self-darkening against background `0.0` depth, and ensuring CAD reference points never cast or receive EDL rings before applying Boucheny's Beer-Lambert attenuation `rgb *= max(exp(-sum * 75.0 * edl), 0.25)`.

### Finite McNeel Rhino3D `CPlane` grid with homogeneous near-plane clip (`crates/render/src/shaders/grid.wgsl:27:124`)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/grid.wgsl:27:124"
```

Instances `0..120` draw all non-axis minor (`100 mm`) and major (`1,000 mm` + outer border `±3,000 mm`) lines first, followed by instance `120` (Red `X`-axis), `121` (Green `Y`-axis), and `122` (Blue `+Z` normal tick) so colored axes sit cleanly above grey intersections. Clipping `c0` and `c1` against `d = c.w - c.z >= 0` prevents long `6 m` grid lines from flipping when one endpoint passes behind the eye!

### Half-res `Depth32Float` GTAO, 3D floor shadows & exterior-only silhouettes (`crates/render/src/shaders/ssao.wgsl:101:192`, `crates/render/src/shaders/ssao.wgsl:194:270`)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ssao.wgsl:101:192"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ssao.wgsl:194:270"
```

Because `grid_pipe` disables `depth_write`, bare floor and grid-line pixels both carry `z == 0.0` in `Depth32Float`:

1. **`fs_ao` (`R8Unorm` half-res):** On `z <= 0.0` pixels, `fs_ao` intersects the eye ray with `z = ground_height_rel_mm`, exits immediately (`0.0`) outside the cached XY `footprint` (`ubo.light_dir.xyz`), and marches `12` directions × `4` quadratic steps (`reach = r_gnd * 6.0`) accumulating `elev = max(delta.z / length(delta) - 0.04, 0.0)` weighted by `radial * vert^2`. On `z > 0.0` solid pixels, it integrates `3` IGN-rotated Jimenez GTAO slices (`gtao_arc`), clamping both terms to `0.65`.
2. **`fs_blur_x` (`7`-tap) -> `fs_composite_y` (`2×5` bilateral upsample + exterior silhouette):** `fs_blur_x` filters horizontally (`offsets = [-4, -3, -1, 0, 1, 3, 4]` on floor, `[-3..=3]` on solids) and `fs_composite_y` upsamples across a `2×5` (`ox in 0..2`, `wy_off = [-2..=2]`) neighborhood, rejecting solid/floor crossings (`(zq > 0.0) != is_solid`) and weighting solid taps by relative view-depth difference `diff = abs(ac - along_from_z(zq)) / max(ac * 0.024, 2.0)`. Finally, `silhouette(cf, zc)` runs **exclusively on background pixels (`zc <= 0.0`)** bordering solid neighbors (`load_z(c + offset) > 0.0`), framing outer CAD profiles crisply without ever scratching smooth curved NURBS canopies or vault folds on the interior!

### Crisp board-to-board CAD seams, pixel-square `band_area` AA, screen-affine `plane_z` visibility & `12 px` SDF arrowheads (`crates/render/src/shaders/ribbon.wgsl:82:95`, `crates/render/src/shaders/ribbon.wgsl:197:277`)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl:82:95"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl:197:277"
```

Keeping every edge razor-sharp and uniform across touching timber boards (`view_floor.yaml`), `90°` concave `V`-corners, curved BRep/NURBS boundaries, and outer silhouettes on both `1×` Desktop and `2×` Retina WebGPU relies on four invariants in `ribbon.wgsl`:

- **Why Hardware Depth Testing Fails on Touching Boards:** When two boards touch side-by-side on a tilted plane (or meet in a `90°` concave `V`-valley), expanding a `1.5 px` ribbon quad laterally places half or all of its pixels `1–2 px` up-slope where the solid face's Reverse-Z depth exceeds the edge's centreline depth `z_ax`—wiping out inner seams while leaving sky silhouettes (`z == 0`) twice as thick. Meanwhile, adding negative `DepthBiasState.slope_scale` on `mesh_pipe` pushes `2°`-grazing deck planks `40–150 mm` backward so hidden ribs underneath bleed through!
- **Screen-Affine Reverse-Z Plane Extrapolation (`plane_z` + `axis_grad`):** Because Reverse-Z $z_{\text{ndc}}(x, y)$ is **exact affine** across every planar triangle in both perspective and orthographic projection, `fs_main` samples `scene_depth` on both sides of the mathematical seam (`centre ± nrm * reach`, `reach = 0.52(|n_x| + |n_y|) + 0.16` so pixel centers strictly straddle the seam at every angle), measures outward finite-difference slopes `(gx, gy)` guarded by asymmetric minmod (`axis_grad`), and evaluates both adjacent board planes **right at `centre`** (`z0 + gx * d.x + gy * d.y`). Coplanar plank seams and `90°` concave corners reconstruct `z_seam == z_ax` to `f32` precision with zero staircasing, hidden ribs `15 mm` under grazing planks stay `100%` occluded (`slope_scale == 0.0`!), and `z_wing` trims wide ribbon wings cleanly at foreground occluder silhouettes.
- **Exact Pixel-Square Convolution (`box_cdf` + `band_area`, `0.00%` Ripple) & HiDPI `dpr` Scaling:** Replacing `smoothstep` (`22.2%` subpixel brightness beating across diagonal lines) with `session_viewer`'s exact unit-pixel-square projection CDF (`band_area`) plus round capsule endcaps (`FILTER_REACH = 0.70711`), `det`-signed `face_normal` on mirrored `Xform` instances, `dpr = clamp(abs(frame.view_flags.z), 1.0, 4.0)` Retina scaling, and tucked `12 px` (`0.60`-aspect) `tri_dist_px` SDF vector arrowheads keeps every line crisp and consistent everywhere.

## Build

### Step 1 · `crates/render/Cargo.toml`

- **What you're building:** `L1` render manifest linking `wgpu 29`, `png`, `ab_glyph`, native-only `pollster`, and test-only `naga`.
- **Key invariant:** Zero `egui`, `eframe`, `winit`, or `rfd` dependencies—`crates/render` compiles identically for headless servers and browser WASM.
- **Watch out for:** Gate `pollster` behind `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]` because WebAssembly cannot block the browser main thread.

```toml
--8<-- "laika_viewer/crates/render/Cargo.toml"
```

### Step 2 · `crates/render/src/device.rs`

- **What you're building:** `DisplayStyle` (`ShadedEdges`, `Shaded`, `Wireframe`, `Arctic`, `XRay`), `RenderOptions` (`lighting: false` flat unlit default, `edl_strength: 0.25`, `uses_ao`, `uses_post_pass`), `GRID_INSTANCE_COUNT` (`123`), `304 B` `FrameUniform` (`19 × 16 B`), and `RenderDevice`.
- **Key invariant:** `DisplayStyle::Arctic.draws_edges()` returns `true` while `RenderOptions::default()` skips post-passes (`uses_post_pass() == false`) so default `ShadedEdges` renders flat unlit CAD solids and crisp edges with zero overhead.
- **Watch out for:** Every field in `FrameUniform` is `16`-byte aligned (`19 × 16 = 304 B`), verified at compile time by `size_of::<FrameUniform>() == 304`.

```rust
--8<-- "laika_viewer/crates/render/src/device.rs"
```

### Step 3 · `crates/render/src/widget_mesh.rs`

- **What you're building:** Procedural 3D lathed Gumball mesh (`GizmoVertex`, `112 B` `GizmoUniform` = `7 × 16 B`, 24-sided `2.2 px` shafts, `5.5 px` cones, `5 px` scale spheres, `1.8 px` quarter-torus rotation arcs, `[22..38]^2 px` planar slabs, and `7 px` grey centre hub) across all `13` handles (`0..=12`).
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

- **What you're building:** `DEPTH_FORMAT` (`Depth32Float`), VBO attribute layouts, `build_pipeline` (color-only `depth = None` on `"ribbon"` so `encode_overlay_pass` can sample `Depth32Float` directly in WGSL, zero `DepthBiasState` on `"mesh"`), `build_gizmo_pipelines` (`4x MSAA` 3D mesh + premultiplied tile composite), and `begin_cad_pass`.
- **Key invariant:** Keeping `DepthBiasState::default()` (`0, 0`) on `mesh_pipe` preserves exact unshifted `Depth32Float` values so `2°`-grazing timber decks never sink behind ribs `15 mm` underneath!

```rust
--8<-- "laika_viewer/crates/render/src/pipelines.rs"
```

### Step 6 · `crates/render/src/shaders.rs`

- **What you're building:** Compile-time `include_str!` WGSL constants for all **`7` studio shaders** (`mesh`, `ribbon`, `point`, `grid`, `gizmo`, `ssao`, and `clip`) plus a `naga` front-end parser and validator test.
- **Key invariant:** `all_seven_studio_wgsl_shaders_parse_cleanly_under_naga` (`crates/render/src/shaders.rs:17`) catches WGSL syntax or type errors across all `7` shaders on every `cargo xtest` run even on headless runners without a GPU.

```rust
--8<-- "laika_viewer/crates/render/src/shaders.rs"
```

### Step 7 · `crates/render/src/shaders/mesh.wgsl`

- **What you're building:** Solid surface shader implementing the three shading regimes (flat unlit `lit = base` default when `view_flags.x < 0.5`, `cofactor_normal` Studio key/fill/hemisphere shading when `view_flags.x > 0.5`, and `0.865` `Arctic` chalk preserving `FLAG_NODE_COLOR | FLAG_FACE_OVERRIDE` timber/connector tints), multi-plane section discard, and bright Session Viewer yellow selection (`mix(lit, vec3(1.0, 0.95, 0.08), 0.70)`).
- **Key invariant:** Keeping unoccluded `Arctic` surfaces crisp lets `SsaoPass`'s alpha-blended GTAO and ground contact shadows sculpt concave creases and floor junctions with clean architectural contrast.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/mesh.wgsl"
```

### Step 8 · `crates/render/src/shaders/ribbon.wgsl`

- **What you're building:** Screen-space anti-aliased capsule extrusion (`corners 0..6`, `box_cdf` + `band_area` pixel-square convolution, `dpr` Retina scaling, `det`-signed `oct16×2` `face_normal`, and 2-tap screen-affine `plane_z` depth straddle) + Session Viewer `12 px` (`0.60`-aspect) SDF vector arrowheads (`corners 6..9`, `tri_dist_px`).
- **Key invariant:** Sampling `scene_depth` via `plane_z` across `centre ± nrm * reach` keeps coplanar touching board seams and `90°` concave corners `100%` visible and uniform without grazing rib bleed-through.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl"
```

### Step 9 · `crates/render/src/shaders/point.wgsl`

- **What you're building:** Dual-mode `session_viewer` Potree world-spaced `PointCloud` splat shader (`d.radius_px < 0.0`: integer-pixel-snapped discs `[px_i - ir, px_i + ir + 1]`, `corner_rr = 2 * ir^2 - 0.001`, flat unlit RGB or optional two-sided Lambert `0.25 + 0.75 * abs(dot(nw, L))`, `alpha = 1.0`) and standalone ringed CAD `Point` billboard shader (`d.radius_px >= 0.0`, `alpha = 0.5` EDL bypass).
- **Key invariant:** Emitting exact unbiased `ndc.z` without `@builtin(frag_depth)` preserves full hardware Early-Z while feeding clean step-back depths into `fs_edl` Eye-Dome Lighting.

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

- **What you're building:** `SsaoUniform` (`144 B`), `fs_ao` (half-res IGN-jittered `3`-slice Jimenez GTAO + footprint-culled `12`-dir × `4`-step 3D `CPlane` floor contact shadow with `reach = r_gnd * 6.0` and `elev = max(delta.z / length(delta) - 0.04, 0.0)`), `fs_blur_x` (`7`-tap horizontal bilateral blur), and `fs_composite_y` (`2×5` depth-aware bilateral upsample + exterior-only `silhouette` on `zc <= 0.0` background pixels bordering `zq > 0.0` solids).
- **Key invariant:** Bounding 3D floor shadow elevation (`0 < delta.z < reach`) prevents foreground objects near the camera from casting false screen-space halos onto distant floors, while restricting `silhouette` to `zc <= 0.0` guarantees smooth curved NURBS/vault interiors never receive false depth-jump scratches!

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

- **What you're building:** `SsaoUniform::from_camera` and `SsaoPass` managing half/DPR-scaled (`(1.0 / ppp.max(1.0)).clamp(0.25, 0.5)`) `R8Unorm` ping-pong textures (`ping_tex`, `pong_tex`) and the 3-stage `ao_pipe` -> `blur_x_pipe` -> `composite_pipe` pass encoder.
- **Key invariant:** `Depth32Float` is never bound as both a `depth_stencil_attachment` and a `TEXTURE_BINDING` in the same `wgpu::RenderPass`, satisfying strict WebGPU resource barrier rules.

```rust
--8<-- "laika_viewer/crates/render/src/ssao.rs"
```

### Step 14 · `crates/render/src/scene_gpu.rs`

- **What you're building:** `SceneGpu` managing split `(geom_revision, revision)` GPU uploads, `AnchorRebase`, `depth_bgl` (`TextureSampleType::Depth` for `ribbon_pipe`), `from_options_ppp` HiDPI scaling, `translucent_pipe` (`opacity < 1.0`), and `draw_base_pass`.
- **Key invariant:** When `packet.geom_revision` is unchanged (e.g. moving `453` timber solids at `80 fps`), `SceneGpu::upload` updates `instance_buf` and `translation_buf` **in-place** via `queue.write_buffer` with zero `wgpu::Buffer` allocations and zero vertex/index re-uploads!

```rust
--8<-- "laika_viewer/crates/render/src/scene_gpu.rs"
```

### Step 15 · `crates/render/src/gizmo_gpu.rs`

- **What you're building:** `GizmoOverlayGpu` managing the dedicated `4x MSAA` cropped Gumball color/resolve/depth tile plus `SceneGpu::encode_overlay_pass` (binding `depth_view` at `@group(1) @binding(0)` inside a color-only `ribbon-overlay` pass) and `draw_gizmo_pass`.
- **Key invariant:** Opening `ribbon-overlay` without a `depth_stencil_attachment` lets `ribbon.wgsl` read `Depth32Float` via `textureLoad` without violating WebGPU read/write hazard barriers, while clearing the Gumball tile's depth to `0.0` lets 3D handles self-occlude cleanly on top.

```rust
--8<-- "laika_viewer/crates/render/src/gizmo_gpu.rs"
```

### Step 16 · `crates/render/src/clip.rs`

- **What you're building:** `SectionPass` (`80 B` `CapUniform`) encoding up to `6` arbitrary `Clipping Plane`s with additive `R16Float` front/back crossing-count accumulation (`count_val > 0.5`, `vs_count`/`fs_count` + `vs_fs`/`fs_cap`) for solid cross-section caps plus `encode_points_edl` (`vs_fs`/`fs_edl`) over dedicated `cloud_color_tex` + `cloud_depth_tex` attachments for `PointCloud` Eye-Dome Lighting.
- **Key invariant:** Only opaque `FLAG_CLOSED_SOLID` objects contribute to the signed crossing count, so open shells and curves clip cleanly without false section fills.

```rust
--8<-- "laika_viewer/crates/render/src/clip.rs"
```

### Step 17 · `crates/render/src/shaders/clip.wgsl`

- **What you're building:** `clip.wgsl` multi-plane solid section-cap crossing-count & resolve entry points (`vs_count`, `fs_count`, `vs_fs`, and `fs_cap`) plus the scale-invariant Reverse-Z `fs_edl` `Depth32Float` Eye-Dome Lighting fragment shader.
- **Key invariant:** Intersecting the eye ray with each active clip plane in camera-anchored millimetre space reconstructs exact Reverse-Z cap depth (`@builtin(frag_depth)`) so subsequent edge and Gumball passes depth-test accurately against section caps!

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/clip.wgsl"
```

## Run and observe

Validate all seven studio WGSL shaders (`mesh`, `ribbon`, `point`, `grid`, `gizmo`, `ssao`, `clip`) under `naga` (`all_seven_studio_wgsl_shaders_parse_cleanly_under_naga`) and check both native and `wasm32` targets right now:

```sh
cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-render
cargo check -p laika-viewer-render --target wasm32-unknown-unknown
```

## Predict and try

Predict what happens in `ssao.wgsl` if `grid_pipe` in `scene_gpu.rs` had `depth_write = true` instead of `depth_write = false`:

- Every `1 px` Rhino3D grid line on `Z = 0` would write `z > 0.0` into `Depth32Float`, causing `fs_ao` to treat grid pixels as solid geometry rather than `z <= 0.0` floor pixels and interrupting smooth ground contact shadows along grid lines!
- Keeping `depth_write = false` on `grid_pipe` lets `Depth32Float` occlude grid lines behind solids while keeping `z == 0.0` across the entire `CPlane` floor so `SsaoPass` casts continuous soft shadows right over the grid.

## Question and answer

**Why does `mesh.wgsl` transform normals with the `3×3` cofactor matrix `adj(M)` instead of `(inst.model * vec4(n, 0.0)).xyz`?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Take a `45°` bevel face with normal `n = (1, 0, 1) / sqrt(2)` and scale `X` by `10` (`M = diag(10, 1, 1)`). The stretched surface becomes nearly horizontal (`slope 1/10`, true normal `(1, 0, 10) / sqrt(101)`), whereas `M * n` points nearly horizontal `(10, 0, 1)`!

    **The answer:** Surface normals are covectors that transform by `(M^-1)^T`. Because `adj(M) = det(M) * (M^-1)^T` is a pure polynomial of three cross products (`cross(c1, c2)`, `cross(c2, c0)`, `cross(c0, c1)`), normalizing `adj(M) * n` gives the exact perpendicular normal under arbitrary non-uniform scaling without ever dividing by a near-zero determinant.

## Validation

Verified via `cargo clippy -p laika-viewer-render -- -D warnings` (`0` warnings), `naga` WGSL validation of all `7` studio shaders (`all_seven_studio_wgsl_shaders_parse_cleanly_under_naga`), `cargo check -p laika-viewer-render --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 04`).

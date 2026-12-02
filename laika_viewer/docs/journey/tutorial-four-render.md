# Tutorial 4 · WebGPU Reverse-Z studio passes, analytical edge anti-aliasing, Potree EDL splats, CPlane grid and Arctic GTAO

## Goal

Build the core rendering architecture of `L1` `laika-viewer-render` (`device`, `shaders`, `pipelines`, `widget_mesh`, `packet`, `gizmo_gpu`, `scene_gpu`, `clip`, `ssao`, and all seven studio WGSL shaders: `mesh`, `ribbon`, `point`, `grid`, `clip`, `ssao`, and `gizmo`), uniting a `304`-byte camera-rebased `FrameUniform`, flat unlit CAD colors alongside studio and `Arctic` shading, analytical pixel-square edge anti-aliasing with screen-affine Reverse-Z plane visibility, integer-snapped Potree world-spaced splats with scale-invariant Eye-Dome Lighting, multi-plane `R16Float` ray-crossing section caps, a `123`-instance finite `CPlane` construction grid, half-resolution Jimenez GTAO with 3D floor contact shadows, and a supersampled `4× MSAA` 3D Gumball overlay.

![McNeel Rhino3D-style Arctic GTAO crease and floor contact shadows over a bicubic NURBS wave canopy, revolved NURBS vessel, cylindrical BRep columns, and finite CPlane grid](../screenshots/tutorials/t04.png)

> **Preview note:** The viewport above shows the finite `CPlane` grid, analytical BRep/NURBS creases, and `SsaoPass` `Arctic` crease and floor contact shadows built in this chapter. In [Tutorial 5](tutorial-five-picking.md) you connect offscreen `RGBA8` PNG readback (`target/tutorial-05-pick.png`) and `19×19` `Rg32Uint` GPU picking, and in [Tutorial 8](tutorial-eight-commands.md)–[Tutorial 9](tutorial-nine-ui.md) you drive every display mode interactively at `60 fps`.

## How it works

A CAD renderer faces simultaneous geometric demands that break standard game-engine pipelines: millimetre joinery details must coexist with kilometre site coordinates without depth fighting; adjacent planar timber boards and `90°` concave corners must display uniform `1.5 px` seams without grazing-angle polygon bias leaking hidden framing underneath; dense LiDAR point clouds must convey 3D relief without surface normals; sliced solids must cap cleanly across up to six arbitrary clipping planes; and ambient contact shadows must sculpt architectural forms without scratching smooth curved NURBS vaults or allocating heavy multi-channel G-buffers.

`laika-viewer-render` solves these problems through a portable `(wgpu::Device, wgpu::Queue)` wrapper (`RenderDevice`, clamping buffer requests to `256 MiB` so identical code runs natively on Vulkan/Metal/DX12 and inside browser WebGPU) and a **6-stage Reverse-Z frame render graph** over a shared `Rgba8Unorm` (or swapchain) color target and a single `Depth32Float` attachment cleared to `0.0` (`CompareFunction::GreaterEqual`, where `z_ndc = 1.0` is the near plane and `0.0` is infinity):

| Stage | Pass / Method | Color Target | Depth Attachment | Purpose & WebGPU Barrier Role |
| :--- | :--- | :--- | :--- | :--- |
| **1** | `SceneGpu::draw_base_pass` | `Clear(bg)` → `Store` | `Clear(0.0)` → `Store` | Draws the `123`-instance `CPlane` grid (`depth_write = false` so the floor stays at `z == 0.0`), then opaque solids (`mesh_pipe`, zero polygon depth bias), then translucent or `XRay` surfaces (`depth_write = false`, alpha-blended). |
| **2** | `SectionPass::encode_caps` | Offscreen `R16Float` (`Add`), then main `Load` | `None` on count pass; main `Load` (`Write`) on resolve | For each active clip plane (`0..6`), accumulates `-1/+1` closed-solid ray crossings into `counts_tex`, then intersects rays with the plane and writes hatched caps + exact `@builtin(frag_depth) = z_ndc` into `Depth32Float`. |
| **3** | `SsaoPass::encode` | Half-res `R8Unorm` `ping` → `pong`, then main `Load` (`AlphaBlend`) | `None` (`depth_v` bound read-only at `@group(0) @binding(0)`) | Reconstructs positions and 4-tap normals directly from smooth solid + cap `Depth32Float` (`z > 0` GTAO, `z <= 0` 3D floor contact rays), filters separably (`7`-tap X, `2×5` bilateral Y upsample), and composites exterior-only (`zc <= 0`) silhouettes. |
| **4** | `SectionPass::encode_points_edl` | Offscreen `cloud_color_tex`, then main `Load` | Offscreen `cloud_depth_tex`, then main `Load` (`Write`) | Rasterizes pixel-snapped Potree splats (`alpha = 1.0`) and ringed CAD points (`alpha = 0.5`) into isolated attachments, then resolves scale-invariant Reverse-Z Eye-Dome Lighting (`fs_edl`) into main color and `Depth32Float`. |
| **5** | `SceneGpu::encode_overlay_pass` | Main `Load` (`AlphaBlend`) | `None` (`depth_v` bound read-only as `scene_depth`) | Opens a color-only pass to satisfy WebGPU's read/write hazard rule, testing `9`-vertex `ribbon.wgsl` curves, creases, and `12 px` SDF arrowheads against `scene_depth` via 2-tap screen-affine plane extrapolation (`plane_z`). |
| **6** | `SceneGpu::draw_gizmo_pass` | Cropped `4× MSAA` tile → `1×` resolve, then main `Load` (`PremulBlend`) | Private `4× MSAA` `Depth32Float` (`Clear(0.0)`), then `None` | Renders the 13-handle 3D Gumball into a `64 px`-aligned, `2×`-supersampled sub-tile so handles self-occlude cleanly in 3D, then un-premultiplies and composites the resolved tile over the scene. |

Notice how the ordering of Stages 2 through 5 enforces clean physical and API invariants. `SectionPass::encode_caps` runs before `SsaoPass::encode` so newly exposed cross-section caps write their exact `z_ndc` into `Depth32Float` and therefore cast ground shadows, receive crease occlusion, and participate in outer silhouettes. `SsaoPass::encode` runs before `SectionPass::encode_points_edl` so finite-difference surface normals (`solid_normal`) differentiate continuous solid and cap geometry without discrete point-splat depth spikes, while point clouds receive dedicated Eye-Dome Lighting without double-darkening. Finally, WebGPU forbids binding any `Depth32Float` view simultaneously as a writable `depth_stencil_attachment` and a shader `TEXTURE_BINDING` inside the same `wgpu::RenderPass`. Detaching the hardware depth attachment in Stages 3 and 5 (`depth_stencil_attachment: None`) lets `ssao.wgsl` and `ribbon.wgsl` sample `Depth32Float` freely via `textureLoad` with zero texture copies.

![6-stage WebGPU frame attachment and Reverse-Z Depth32Float evolution](../screenshots/tutorials/explain-04-render.png)

## Prerequisites and owned files

Requires [Tutorial 2](tutorial-two-geometry.md) (`OrbitCamera`, `CPlane`, `Gizmo`) and [Tutorial 3](tutorial-three-mesh.md) (`GpuVertex`, `InstanceRow`, `StrokeSegment`, `MarkerDot`, `AnchorRebase`, octahedral codecs). This chapter owns **17 files** in `crates/render/` arranged in bottom-up dependency order:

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
12. `crates/render/src/widget_mesh.rs`
13. `crates/render/src/packet.rs`
14. `crates/render/src/gizmo_gpu.rs`
15. `crates/render/src/scene_gpu.rs`
16. `crates/render/src/clip.rs`
17. `crates/render/src/ssao.rs`

### Append-only checkpoint slice (`Stage 04`)

Add `crates/render` and its GPU/image/font workspace crates (`wgpu`, `pollster`, `png`, `ab_glyph`, `laika-viewer-render`) to the root `Cargo.toml`, write the initial 9-module `crates/render/src/lib.rs` entry file below ([Tutorial 5](tutorial-five-picking.md) adds the remaining 6 picking, snapshot, and diagram modules), and re-export `laika_viewer_render` from `src/lib.rs`:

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
// Initial crates/render/src/lib.rs for Stage 04 (expanded to all 15 modules in Tutorial 5 Step 8):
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

### `304 B` `FrameUniform` layout, rebased clip planes & Arvo `O(1)` scene bounds (`crates/render/src/device.rs:113:216`, `crates/render/src/packet.rs:29:117`)

Every studio shader binds `@group(0) @binding(0) var<uniform> frame: FrameUniform`. WGSL uniform address-space layout rules require `vec4<f32>` and `mat4x4<f32>` members to sit on `16`-byte boundaries, so `FrameUniform` packs all camera, lighting, construction-plane, display-mode, HiDPI, and multi-plane clipping parameters into `19 × 16 B = 304 B`, verified at compile time by `size_of::<FrameUniform>() == 304`:

```rust
--8<-- "laika_viewer/crates/render/src/device.rs:113:216"
```

Rather than padding `vec3<f32>` vectors with wasted zeros, each `16`-byte slot carries a geometric 3-vector in `.xyz` and a scalar control parameter in `.w`:

- **`view_proj` (`0..64 B`):** Column-major `4×4` anchored Infinite Reverse-Z perspective or scale-matched orthographic matrix from `cam.view_proj_anchored(vw / vh, anc)`.
- **`eye_rel` (`64..80 B`):** Camera eye relative to the rebase anchor `(eye_mm - anc)` in `.xyz`, with `DisplayStyle::code()` (`0.0 = ShadedEdges`, `1.0 = Shaded`, `2.0 = Wireframe`, `3.0 = Arctic`, `4.0 = XRay`) in `.w`.
- **`light_dir` (`80..96 B`):** Unit studio key-light vector `[0.4851, -0.3790, 0.7880]` in `.xyz` and global surface `opacity` (`0.05..=1.0`) in `.w`.
- **`viewport_px` (`96..112 B`):** Physical framebuffer `[width_px, height_px]` in `.xy`, minor `CPlane` grid spacing `step` (`mm`) in `.z`, and major-line interval count `maj` in `.w`.
- **`section_plane` (`112..128 B`) & `clip_planes` (`176..272 B`):** Up to `MAX_CLIP_PLANES = 6` normalized half-space planes (`section_plane` mirrors `clip_planes[0]`). In world `f64` millimetres, a plane keeps points `p_world` satisfying `u · p_world + d ≥ 0` where `u = n / |n|` and `d = dw / |n|`. Because GPU shaders evaluate camera-rebased coordinates `p_rel = p_world - anc` (`p_world = p_rel + anc`), `from_options_ppp` substitutes `p_world` in `f64` *before* casting to `f32`:
  `u · (p_rel + anc) + d = u · p_rel + (d + u · anc) = u · p_rel + dr ≥ 0`.
  Computing `dr = d + ux * anc[0] + uy * anc[1] + uz * anc[2]` in double precision cancels large site offsets against `d` prior to `f32` conversion, keeping section cuts accurate to fractions of a millimetre even kilometres from the world origin.
- **`cplane_origin`, `cplane_x`, `cplane_y` (`128..176 B`):** Rebased `CPlane` origin `(cp.origin_mm - anc)` with active `clip_count` in `cplane_origin.w`; unit axis `cp.x_axis` with `GRID_HALF_CELLS = 30.0` in `cplane_x.w`; and unit axis `cp.y_axis` with major grid span `step * maj` (`mm`) in `cplane_y.w`.
- **`view_flags` (`272..288 B`) & `clip_opts` (`288..304 B`):** `view_flags` stores `[lighting, backfaces, ±dpr, point_size]`, where `dpr = ppp.clamp(1.0, 4.0)` carries a `+` sign when `show_edges` is active and `-` when hidden—allowing WGSL to recover physical Retina scale via `clamp(abs(frame.view_flags.z), 1.0, 4.0)` and edge visibility via `frame.view_flags.z < 0.5` (`-dpr ≤ -1.0 < 0.5 < 1.0 ≤ +dpr`). `clip_opts` packs `[clip_fill, edl_strength, orthographic, outlines]`.

On the CPU side, `ScenePacket` pairs GPU geometry buffers with `O(1)` per-instance bounding-box algebra so interactive Gumball drags never re-scan `200,000+` mesh vertices to update `SsaoPass` radii:

```rust
--8<-- "laika_viewer/crates/render/src/packet.rs:29:117"
```

Transforming all `8` corners of a local axis-aligned box `[x0..x1] × [y0..y1] × [z0..z1]` by an affine matrix would take `8 × 9 = 72` multiplications per object. Instead, `row_world_bounds` implements James Arvo's interval method: along each world coordinate `k ∈ {0, 1, 2}`, the linear form `w_k(x, y, z) = M[k]*x + M[4 + k]*y + M[8 + k]*z + t[k]` attains its minimum and maximum independently on each variable's endpoints:

- `lo[k] = min(M[k]*x0, M[k]*x1) + min(M[4+k]*y0, M[4+k]*y1) + min(M[8+k]*z0, M[8+k]*z1) + t[k]`
- `hi[k] = max(M[k]*x0, M[k]*x1) + max(M[4+k]*y0, M[4+k]*y1) + max(M[8+k]*z0, M[8+k]*z1) + t[k]`

Those `9` column-endpoint pairs (`18` scalar multiplications total) give the exact transformed world AABB in `O(1)` time. From the visible solid boxes (excluding `FLAG_HIDDEN` and `FLAG_CLIPPING_PLANE` rows), `ambient()` sets each object's contact radius to `r_i = max(0.025 * diag_i, 0.01)` and returns `[r_ao, r_gnd, floor]`: `r_ao` is the **area-weighted median** (`Σ r_i² ≥ 0.5 * Σ_all r_j²`, preventing small hardware fasteners from shrinking crease AO to nothing while preventing one large ground slab from washing out room corners), `r_gnd` is the maximum object radius (`max_i r_i`), and `floor` is `min_i lo_i[2]`. `floor_footprint(r_gnd)` then bounds all visible solids inside an XY circle of radius `half_diag + 6.5 * r_gnd` so `ssao.wgsl` skips empty distant floor pixels in one branch.

### `3×3` cofactor normals, mirrored winding parity, half-space clipping & shading regimes (`crates/render/src/device.rs:15:110`, `crates/render/src/shaders/mesh.wgsl:75:176`)

![3×3 cofactor normal transform under non-uniform scale and camera-rebased half-space clipping](../screenshots/tutorials/explain-04-cofactor-clip.png)

`RenderOptions` in `device.rs` decouples surface geometry (`DisplayStyle`) from lighting and post-processing toggles so standard CAD drafting remains crisp and fast (`RenderOptions::default()` sets `style: ShadedEdges`, `lighting: false`, and `uses_post_pass() == false`), while `mesh.wgsl` handles arbitrary non-uniform instance transforms, reflections, multi-plane clipping, and five display styles in a single shader:

```rust
--8<-- "laika_viewer/crates/render/src/device.rs:15:110"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/mesh.wgsl:75:176"
```

Every stage of `mesh.wgsl` enforces a specific geometric invariant:

- **Covector normal transformation via the `3×3` cofactor matrix (`cofactor_normal`):** Surface tangents `t = p1 - p0` transform by the upper-left `3×3` linear block `M` of `inst.model` (`t' = M * t`). Multiplying a unit normal `n` directly by `M` shears it away from perpendicularity whenever `M` scales axes non-uniformly. Preserving `n' · (M * t) = 0` for every tangent `t` requires `(n')^T M = 0`, so `n'` must transform by `(M^-1)^T`. By Cramer's rule, `(M^-1)^T = cof(M) / det(M)`, where the columns of the **cofactor matrix** `cof(M)` are the three cross products of `M`'s columns `(c0, c1, c2)`:
  `world = (c1 × c2) * n.x + (c2 × c0) * n.y + (c0 × c1) * n.z`.
  Normalizing `world` divides out `|det(M)|` automatically without ever evaluating or inverting `det(M)`, avoiding division blow-up on thin or heavily scaled parts (`len > 1.0e-8`).
- **Mirrored winding parity (`det < 0` and `eff_front`):** When an instance transform contains an odd number of reflections (`det = c0 · (c1 × c2) < 0`, such as a mirrored structural half-arch), triangle screen-space winding reverses, causing the GPU rasterizer to report `@builtin(front_facing) front == false` on outward-facing surfaces—and simultaneously `cof(M) = det(M) * (M^-1)^T` negates `world_nrm`! `vs_main` records `out.mirrored = select(0u, 1u, det < 0.0)`, and `fs_main` recovers true geometric front-facing parity via XOR: `eff_front = front != (in.mirrored != 0u)`. When `det < 0` on an outward face (`front == false`, `mirrored == 1`), `eff_front` evaluates to `true`, keeping `n` negated once by `cof(M)` (which equals `+(M^-1)^T n`, the true outward normal!) while correctly flipping `!eff_front` backfaces.
- **Coordinate-scaled half-space clip (`CLIP_SLACK = 2^-17`) & terracotta interior tint:** Testing `dot(pl.xyz, in.world_rel) + pl.w < 0.0` with zero tolerance causes triangles lying *on* a section plane to suffer random half-pixel `f32` rounding discard. Scaling `slack = 7.62939453125e-6 * (|x| + |y| + |z| + |pl.w|)` (`2^-17 ≈ 64` `f32` ULPs) retains coplanar faces cleanly. When `backfaces` diagnostics (`view_flags.y > 0.5`) are enabled, `!eff_front` paints solid red `BACKFACE_COLOR = vec3(0.80, 0.05, 0.05)`; otherwise, when an active clipping plane slices open an unclosed surface shell (`clip_cnt > 0u && clip_opts.x > 0.5`), exposed interior backfaces blend `55%` toward warm terracotta `vec3(0.76, 0.34, 0.28)`.
- **Orthogonal surface shading regimes & `XRay` quadratic Fresnel:**
  1. **`Arctic` (`|style - 3.0| < 0.25`):** Paints default solids in `0.865` warm architectural chalk `vec3(0.865, 0.865, 0.858)` while preserving authored `FLAG_FACE_OVERRIDE | FLAG_NODE_COLOR` (`256 | 2048 = 2304u`) material colors, gently modulated by vertical sky hemisphere `mix(0.72, 1.0, 0.5 + 0.5 * n.z)` before `SsaoPass` overlays GTAO and floor shadows.
  2. **Flat unlit CAD default (`frame.view_flags.x < 0.5`):** Outputs `lit = base` verbatim, presenting exact layer and face swatches without directional darkening.
  3. **Studio headlight & hemisphere (`frame.view_flags.x ≥ 0.5`):** Combines Z-up sky hemisphere (`0.30..0.50`), key Lambert (`0.52 * max(n · key_dir, 0)`), opposite fill (`0.22 * max(n · fill_dir, 0)` with `fill_dir = normalize(-key_dir.x, -key_dir.y, 0.45)`), and subtle Blinn-Phong (`0.09 * max(n · half_v, 0)^28`).
  4. **Selection, hover & `XRay` Fresnel (`|style - 4.0| < 0.25`):** `FLAG_SELECTED` (`1u`) blends `70%` toward `#FFF214` yellow `vec3(1.0, 0.95, 0.08)` and `FLAG_HOVERED` (`2u`) blends `28%` toward cyan `vec3(0.15, 0.62, 0.78)`. In `XRay` mode, opacity follows a quadratic rim-Fresnel curve `alpha = clamp(0.32 + 0.35 * (1 - clamp(n · view_dir, 0, 1))², 0.25, 0.78)`, keeping front-facing walls `32%` translucent so internal bores show through while grazing silhouettes brighten to `67%`.

### Analytical pixel-square `band_area` AA, screen-affine `plane_z` seams & 9-vertex SDF arrowheads (`crates/render/src/shaders/ribbon.wgsl:69:94`, `100:195`, `197:277`)

![Analytical pixel-square band_area coverage, 2-tap Reverse-Z plane_z board seams, and 9-vertex SDF arrowhead](../screenshots/tutorials/explain-04-ribbon-aa.png)

Rendering `1.5 px` CAD curves, BRep creases, touching board perimeters, and vector arrowheads with uniform subpixel crispness requires solving three classical rasterization failures in `ribbon.wgsl`: diagonal brightness ripple, homogeneous behind-eye line inversion, and tilted-plane seam Z-fighting.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl:69:94"
```

**1. Exact unit-pixel-square trapezoid CDF (`box_cdf` and `band_area`).** Approximating pixel coverage with a radial `smoothstep` treats every pixel as a circular disk rather than a `[-0.5, +0.5]²` unit square, causing diagonal lines to beat in apparent width and brightness as they cross pixel centers. Consider projecting a unit square `(u, v) ∈ [-0.5, +0.5]²` onto the stroke's unit normal `g = (gx, gy)` with `a = |gx|` and `b = |gy|`. The projected coordinate `t = gx * u + gy * v` is the sum of two independent uniform random variables on `[-a/2, +a/2]` and `[-b/2, +b/2]`. Their convolution is an exact symmetric **trapezoid probability density** supported on `[-hi, +hi]` where `hi = 0.5 * (a + b)`, with a flat central plateau on `[-lo, +lo]` where `lo = 0.5 * |a - b|` of height `1 / m` (`m = max(a, b)`), and linear corner ramps on `[lo, hi]` of slope `1 / (a * b)`. Integrating this density from `-hi` to `t` yields the exact closed-form cumulative distribution `box_cdf(t, hi, lo, m, q)` (`q = 2 * a * b`):

- Plateau (`|s| ≤ lo`, `s = clamp(t, -hi, hi)`): `0.5 + s / m`
- Lower triangle (`s < -lo`): `(hi - |s|)² / (2 * a * b)`
- Upper triangle (`s > +lo`): `1.0 - (hi - |s|)² / (2 * a * b)`

The exact fraction of the pixel square covered by a stroke of half-width `hw` centered at distance `d` is therefore `band_area(d, hw, g) = box_cdf(hw - d) + box_cdf(hw + d) - 1.0`—producing `0.00%` subpixel ripple across all orientations (`0°..90°`), bounded by `FILTER_REACH = √2 / 2 ≈ 0.70711` (half the unit square diagonal).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl:100:195"
```

**2. Homogeneous Reverse-Z near-plane clip (`c.z - c.w ≤ 0`) & 9-vertex tucked SDF arrowheads.** Before dividing by `c.w`, `vs_main` first tests back-facing solid edges via `face_normal`—which multiplies `cof(M)` by `sgn = select(1.0, -1.0, det < 0.0)` so mirrored instances keep outward `oct16×2` normals—and culls edges on opaque uncut solids when both adjacent faces point away from the eye (`dot(n0, to_eye) < -0.035 && dot(n1, to_eye) < -0.035`). Next, in WebGPU Reverse-Z, points in front of the near plane satisfy `0 < c.z ≤ c.w` (`z_ndc = c.z / c.w ≤ 1`), whereas points closer than `z_near` or behind the camera (`c.w ≤ 0 < c.z`) have `f = c.z - c.w > 0`. Evaluating `f0 = c0.z - c0.w` and `f1 = c1.z - c1.w` in 4D homogeneous space and interpolating `e0 = mix(c0, c1, t0)` at `t0 = f0 / (f0 - f1)` clips segments cleanly at `z_ndc = 1.0` before perspective division.

Each `StrokeSegment` emits `9` vertices (`0..9`):
- **Vertices `0..6` (capsule shaft):** Extrude a screen-aligned quad expanded by `hw + FILTER_REACH`. When `has_head` is true (`(s.head_kind & 1u) != 0u`, `f1 ≤ 0`, `seg_len > 2 * dpr`), the shaft stops at `along_end = clamp((seg_len - head_len + tuck) / seg_len, 0, 1)` where `tuck = min(0.25 * head_len, 1.25 * dpr)` extends the shaft `~1.25 px` inside the arrowhead base so no anti-aliasing seam ever appears at the neck.
- **Vertices `6..9` (`12 px`, `0.60`-aspect SDF arrowhead):** Set `hw_fade.x = -1.0` sentinel and emit a single screen-space bounding triangle around the tip `s1` of length `head_len = min(max(12.0 * pen, 3.5 * pen), 0.6 * seg_len)` and half-width `head_half = 0.30 * head_len` (`0.60` full width-to-length ratio), shaded in `fs_main` via exact 2D triangle signed distance `tri_dist_px` (`aa = clamp(0.5 - td, 0.0, 1.0)`).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl:197:277"
```

**3. Proof of screen-affine Reverse-Z `z_ndc(x_s, y_s)` & 2-tap `plane_z` visibility.** Why can `ribbon.wgsl` not simply rely on hardware depth testing or `DepthBiasState.slope_scale`? Where two tilted planar boards meet along a shared seam (or in a `90°` concave valley), expanding a `1.5 px` stroke laterally places half of its pixels `1–2 px` up-slope on the neighboring face whose `Depth32Float` exceeds the centerline depth `z_ax`, erasing half of coplanar seams and `100%` of concave valleys; conversely, applying negative `slope_scale` depth bias to `mesh_pipe` pushes shallow grazing surfaces (`1°–3°` to the view ray) tens of millimetres backward so hidden structural ribs underneath bleed through!

Instead, `mesh_pipe` runs with **zero** polygon bias, and `ribbon.wgsl` exploits an exact projective property of Infinite Reverse-Z: **`z_ndc(x_s, y_s)` is strictly affine (linear) in screen pixel coordinates `(x_s, y_s)` across every planar triangle in both perspective and orthographic projection.**
- *Proof (Perspective):* A plane in camera space satisfies `nx * x_c + ny * y_c + nz * z_c = k`. For `k ≠ 0` (a plane with `k = 0` passes through the eye and projects to a 1D line of zero screen area), substituting the pinhole ray `x_c = (-z_c) * sx * x_ndc`, `y_c = (-z_c) * sy * y_ndc` and dividing by `-z_c * k` yields `1 / (-z_c) = (nx * sx * x_ndc + ny * sy * y_ndc - nz) / k`. Multiplying by `z_near` gives `z_ndc = z_near / (-z_c)`, which is an exact affine function of `(x_ndc, y_ndc)` and hence of pixel coordinates `(x_s, y_s)`.
- *Proof (Orthographic):* `(x_c, y_c)` are affine in `(x_s, y_s)` and `z_ndc` is affine in `z_c`, so `z_ndc(x_s, y_s)` is again affine in `(x_s, y_s)`.

In `fs_main`, `plane_z` samples `scene_depth` on both sides of the mathematical seam at `centre ± nrm * reach` where `reach = 0.52 * (|nrm.x| + |nrm.y|) + 0.16` guarantees pixel centers strictly straddle the seam at every angle. `axis_grad` measures finite-difference slopes `(gx, gy)` using an asymmetric minmod guard—accepting outward up-slope `df = z_out - z0 ≥ 0`, rejecting silhouette depth cliffs `|df| ≥ max(0.20 * z0, 2e-3)` or background `z ≤ 0`, and taking `max(df, db)` when sloping away so foreground silhouettes never extrapolate forward—and evaluates both adjacent tangent planes **back at `centre`**: `z0 + gx * d.x + gy * d.y`. Taking `z_straddle = min(plane_left, plane_right)` reconstructs exact `z_ax` along coplanar board joints and `90°` concave corners while keeping hidden under-ribs `100%` occluded, and `z_wing` trims outer ribbon wings (`|s_off| > 0.45`) cleanly behind true foreground occluders (`z_wing > z_ax + fg_tol`).

### World-spaced Potree splats & scale-invariant Reverse-Z Eye-Dome Lighting (`crates/render/src/shaders/point.wgsl:91:192`, `crates/render/src/shaders/clip.wgsl:197:230`)

![Integer pixel-snapped Potree splat discs and scale-invariant Reverse-Z Eye-Dome Lighting](../screenshots/tutorials/explain-04-potree-edl.png)

`point.wgsl` and `clip.wgsl` (`fs_edl`) render dense LiDAR / Potree point clouds alongside standalone CAD reference `Point` entities from the same `MarkerDot` buffer by branching on the sign of `d.radius_px`:

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/point.wgsl:91:192"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/clip.wgsl:197:230"
```

Three invariants keep millions of scan points sharp, flicker-free, and dimensionally consistent across zoom scales:

- **Unified perspective & orthographic world-radius projection (`proj_y`):** `laika-viewer-mesh` stores negated mean point spacing `d.radius_px = -spacing_mm < 0.0` on `PointCloud` dots. Scaling by uniform model column norm `mscale = max(|inst.model[0].xyz|, 1e-5)` and effective user point size `eff_px` (`base_px = 3.0` at default `1.0`) gives world disc radius `world_r = (-d.radius_px) * mscale * (eff_px / 6.0)`. Row 1 of `frame.view_proj` (`vec3(view_proj[0].y, view_proj[1].y, view_proj[2].y)`) has Euclidean length `proj_y = cot(fov_y / 2)` in perspective (where `c.w = -z_cam`) and `proj_y = 1 / ortho_half_height_mm` in orthographic (where `c.w = 1.0`), so `rad = clamp(world_r * proj_y * (0.5 * vp.y) / max(c.w, 1e-5), r_min, 8.0)` converts `world_r` to screen pixels without projection-mode branching.
- **Integer pixel-bounds snapping & `alpha = 0.5` CAD point tag:** Subpixel floating-point billboards shimmer during orbit, while writing synthetic spherical `@builtin(frag_depth)` disables hardware Early-Z. Instead, `point.wgsl` snaps the projected center to integer pixel `px_i = vec2<i32>(i32(sx), i32(sy))`, expands an integer `[px_i - ir, px_i + ir + 1]` quad (`ir = i32(ceil(rad - 0.5))`), trims the four extreme diagonal corners via `corner_rr = 2.0 * f32(ir * ir) - 0.001` (`dd.x² + dd.y² ≤ rr` in `fs_main`), keeps exact unbiased `ndc.z`, and outputs `alpha = 1.0` (flat unlit RGB by default, or two-sided Lambert `0.25 + 0.75 * |nw · L|` when `view.lighting` and valid `oct32` normals are present). Standalone CAD `Point`s (`d.radius_px ≥ 0.0`) render smooth dark-ringed discs (`smoothstep(0.58, 0.74, r)`) with `alpha = 0.5` (`alpha_blend = false` on `point_pipe`), tagging their texels in `cloud_color_tex` so `fs_edl` leaves CAD markers untouched.
- **Scale-invariant Reverse-Z Eye-Dome Lighting (`fs_edl`):** In perspective Infinite Reverse-Z, `d = z_near / z_e`. Defining `log_d(d) = -log2(max(d, 1e-7))`, the difference between center `me = log_d(d)` and a 4-connected neighbor `log_d(nd)` cancels `z_near` identically:
  `me - log_d(nd) = -log2(z_near / z_e) + log2(z_near / z'_e) = log2(z_e / z'_e)`.
  Uniformly scaling a scene by `1,000×` or updating `z_near` leaves every positive depth step `max(0.0, me - log_d(nd))` unchanged. Neighbor taps hitting empty sky (`nd ≤ 0.0`) or CAD reference points (`src_tex.a ≤ 0.75`) execute `continue`, preventing dark sky halos around point-cloud borders and isolating CAD points from EDL shading before applying Beer-Lambert attenuation `rgb *= max(exp(-sum * 75.0 * edl), 0.25)` and writing `@builtin(frag_depth) = d`.

### `R16Float` ray-crossing section caps & `123`-instance finite `CPlane` grid (`crates/render/src/shaders/clip.wgsl:60:93`, `114:195`, `crates/render/src/shaders/grid.wgsl:27:130`)

![R16Float ray-crossing parity section caps and 123-instance AA CPlane grid](../screenshots/tutorials/explain-04-section-caps.png)

When one or more clipping planes (`≤ 6`) slice through closed BRep or mesh solids (`FLAG_CLOSED_SOLID = 64u`), `SectionPass::encode_caps` fills the exposed planar cross-sections without stencil-buffer bit-depth limits by accumulating signed Jordan ray-crossing parity in `R16Float`:

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/clip.wgsl:60:93"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/clip.wgsl:114:195"
```

Trace a viewing ray from the camera eye through pixel `pix` into the retained half-space `H_idx = { w : pl.xyz · w + pl.w ≥ 0 }`. `count_pipe` disables depth testing and blends additively (`One + One`) over all opaque `FLAG_CLOSED_SOLID` triangles inside `H_idx`. On each fragment not discarded by plane `idx`, `leaves = front == (in.mirrored != 0u)` is `false` where the ray enters the solid (`sgn = -1.0`) and `true` where the ray exits the solid (`sgn = +1.0`), weighted by `w = select(1.0, 64.0, in.selected != 0u)`. By the Jordan curve theorem on watertight 2-manifolds:

- Every uncut solid segment entered and exited inside `H_idx` contributes `-w + w = 0.0`.
- If plane `idx` slices right through the interior of `S` (so the ray's entry face lay in the discarded half-space `pl · w + pl.w < 0` while its exit back-face remains in `H_idx`), `counts_tex` accumulates `+1.0` per cut solid (or `≥ +64.0` if any sliced solid is selected)!

In `fs_cap`, pixels with `count_val > 0.5` intersect `(r_orig, r_dir)` with plane `idx` (`t_hit = -(pl.xyz · r_orig + pl.w) / (pl.xyz · r_dir)`), discard any cap point `w_pos` clipped by *other* active planes `j ≠ idx` (`d_other < 0.0`), compute anti-aliased **inter-plane intersection creases** where two active section planes meet (`d_other / (px_mm * |pl_idx × pl_j|)` across `0.8..1.8 px`) merged with an `8`-neighbor cap-outline filter (`count_inside`), shade a `45°` screen-space hatch (`abs(fract((pos.x + pos.y) / 9.0) - 0.5)`) with amber selection tint when `count_val > 63.5`, and write exact `z_ndc = clip.z / clip.w` to `@builtin(frag_depth)`.

Beneath the model, `grid.wgsl` draws the finite `CPlane` construction grid as `GRID_INSTANCE_COUNT = 123` instanced screen-space anti-aliased hairlines with zero radial fog fade:

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/grid.wgsl:27:130"
```

With `half_n = 30` (`non_zero_per_axis = 60`, `±3,000 mm = 6 m × 6 m` at `100 mm` spacing), instances `0..60` draw X-parallel lines and `60..120` draw Y-parallel lines at integer offsets `k ∈ [-30, -1] ∪ [1, 30]` (skipping `k = 0`), upgrading every `major_every` (`1,000 mm`) line and the outer border (`|k| == 30`) from `half_w = 0.85 px` to `1.02 px`. Instances `120`, `121`, and `122` draw the full-span drafting Red `X`-axis, Green `Y`-axis, and a one-major-unit Blue `+Z` normal indicator on top, clipping `(c0, c1)` in homogeneous clip space against `d = c.w - c.z ≥ 0` so lines passing behind the camera never invert across the horizon.

### Jimenez GTAO cosine horizon integration, 3D floor shadows & `4× MSAA` Gumball sub-tile (`crates/render/src/shaders/ssao.wgsl:76:270`, `crates/render/src/widget_mesh.rs:174:252`, `crates/render/src/shaders/gizmo.wgsl:44:94`)

![Jimenez GTAO cosine horizon integration, 3D floor contact shadow rays, and exterior silhouettes](../screenshots/tutorials/explain-04-arctic-gtao.png)

`SsaoPass` evaluates crease ambient occlusion and ground contact shadows at `scale = (1.0 / ppp.max(1.0)).clamp(0.25, 0.5)` inside two `1 B/px` `R8Unorm` ping-pong targets, reading `Depth32Float` directly without a normal G-buffer:

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ssao.wgsl:76:192"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ssao.wgsl:194:270"
```

Trace the four stages of `ssao.wgsl`:

1. **Discontinuity-aware 4-tap `solid_normal` (zero G-buffer):** At pixel `c`, `solid_normal` unprojects center `p` and its four axial neighbors `(c ± (1, 0), c ± (0, 1))` and chooses the **smaller** depth jump along X (`use_r = zr > 0 && (zl ≤ 0 || |zr - z| < |zl - z|)`) and along Y (`use_d = zd > 0 && (zu ≤ 0 || |zd - z| < |zu - z|)`). Selecting one-sided differences away from silhouettes and creases prevents finite differences from bridging across background cliffs, yielding clean facet normals `normalize(cross(dy, dx))` oriented toward `view_v`.
2. **Jimenez GTAO analytical cosine-sector integration (`gtao_arc`, `z > 0.0`):** On solid pixels, `fs_ao` rotates `3` azimuthal slices by Interleaved Gradient Noise (`ign`), projects `n` onto the slice plane `(side_v, view_v)` to obtain normal tilt angle `n_ang` and projection weight `|proj_n|`, and marches `4` quadratic steps on each side `sgn ∈ {-1, +1}` (`sn = sgn * n_ang`) tracking the maximum horizon cosine `hor = cos(h_occ)` above the tangent horizon `low = cos(sn + π/2)`. In Ground-Truth Ambient Occlusion, the cosine-weighted visibility integrand on a slice is `sin(h) * cos(h - sn)`. Applying the product-to-sum identity `sin(h) * cos(h - sn) = 0.5 * (sin(2h - sn) + sin(sn))` and integrating with respect to `h` gives the exact antiderivative:
   `gtao_arc(h, sn) = 0.25 * (cos(sn) + 2 * h * sin(sn) - cos(2 * h - sn))`
   (whose derivative with respect to `h` is `0.25 * (2 * sin(sn) + 2 * sin(2h - sn)) = sin(h) * cos(h - sn)`!). Evaluating `gtao_arc(sn + π/2, sn) - gtao_arc(acos(clamp(hor, -1, 1)), sn)` integrates the exact occluded cosine sector between `h_occ` and `sn + π/2`, clamped at `0.65`.
3. **Scene-bounded `12 × 4` 3D floor contact shadows (`z ≤ 0.0`):** Because `grid_pipe` disables `depth_write`, bare floor and grid pixels carry `z == 0.0`. `fs_ao` intersects the eye ray with the horizontal plane `z = ground_height_rel_mm` (`floor - anc.z`), exits (`0.0`) outside the XY `footprint` circle (`ubo.light_dir.xyz`), and marches `12` directions × `4` quadratic steps (`reach = 6.0 * r_gnd`). At each solid tap (`zq > 0`), it reconstructs true 3D offset `delta = solid_pos(q + 0.5, zq) - p_flr`, requires `0 < delta.z < reach` (preventing foreground objects near the lens from casting false screen-space halos onto distant floors), and accumulates horizon elevation `max(delta.z / |delta| - 0.04, 0.0) * radial * vert²`.
4. **Separable bilateral upsample (`fs_blur_x` → `fs_composite_y`) & exterior-only silhouettes:** `fs_blur_x` applies a `7`-tap horizontal filter (`[-4, -3, -1, 0, 1, 3, 4]` on floor, `[-3..=3]` on solids) and `fs_composite_y` performs a `2 × 5` bilinear-X / Gaussian-Y upsample, rejecting solid/floor boundary crossings (`(zq > 0.0) != is_solid`) and weighting solid taps by `exp(-diff²)` (`diff = |ac - along_from_z(zq)| / max(0.024 * ac, 2.0)`). Simultaneously, `silhouette(cf, zc)` returns `0.0` on all solid pixels (`zc > 0.0`) and darkens **only background pixels (`zc ≤ 0.0`)** bordering `load_z > 0.0` neighbors—framing outer CAD profiles cleanly without ever scratching curved interior NURBS or vault surfaces.

Finally, Stage 6 (`widget_mesh.rs` + `gizmo.wgsl` + `gizmo_gpu.rs`) renders the 13-handle 3D Gumball into a cropped, `2×`-supersampled `4× MSAA` offscreen sub-tile:

```rust
--8<-- "laika_viewer/crates/render/src/widget_mesh.rs:174:252"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/gizmo.wgsl:44:94"
```

`compute_gizmo_placement` projects all `8` corners of the Gumball's `(±(ARM + 8) * mm_per_px)³` cube into screen pixels, pads the bounding box `[rx, rx + rw] × [ry, ry + rh]` by `2 px`, supersamples by `2×`, and rounds up to `64 px` multiples (`div_ceil(64).clamp(1, 16) * 64`) so dragging never reallocates GPU tile textures. `tile_xform` maps the sub-rectangle `[rx, rx + rw] × [ry, ry + rh]` onto full sub-tile NDC `[-1, +1]²` in homogeneous clip space via `c.xy * tile_xform.xy + c.w * tile_xform.zw`, preserving exact perspective interpolation and Reverse-Z depth inside the sub-tile. In `gizmo.wgsl`, `vs_main` scales CSS-pixel handle geometry by `mm_per_px` and highlights the hovered/active handle (`f32(v.handle_id) == gizmo.axis_x.w`) in warm gold `vec3(0.96, 0.68, 0.08)`, while `fs_main` outputs crisp flat unlit `vec4(in.base_rgb, 1.0)` into the `4× MSAA` tile cleared to `TRANSPARENT` `(0, 0, 0, 0)`. When hardware `4× MSAA` resolves edge subsamples against `(0, 0, 0, 0)` and `tile_smp` filters bilinearly across the `2×` downsample, silhouette texels carry coverage-attenuated `(a * rgb, a)`; `vs_composite` and `fs_composite` place the resolved quad over `canvas_rect` and un-premultiply `pixel.rgb / max(pixel.a, 0.00001)` so partial-coverage borders retain full-saturation handle RGB instead of dark zero-alpha fringes when composited with `PREMULTIPLIED_ALPHA_BLENDING`.

## Build

### Step 1 · `crates/render/Cargo.toml`

`crates/render` sits at layer `L1` alongside `geometry` and `mesh`, depending only on `laika-viewer-model`, `laika-viewer-geometry`, `laika-viewer-mesh`, `bytemuck`, `serde`, `wgpu`, `png`, and `ab_glyph`. Windowing and UI crates (`egui`, `eframe`, `winit`, `rfd`) are excluded by architecture audit so the entire renderer compiles identically for headless CLI servers and WebAssembly browsers. Blocking executor `pollster` is gated behind `cfg(not(target_arch = "wasm32"))` because browser main threads forbid synchronous blocking on GPU futures, while `naga` (`=29.0.4`, `wgsl-in`) in `[dev-dependencies]` validates every WGSL shader module during unit tests even on headless CI machines without a physical GPU.

```toml
--8<-- "laika_viewer/crates/render/Cargo.toml"
```

### Step 2 · `crates/render/src/device.rs`

`device.rs` defines the viewport `DisplayStyle` enum (`ShadedEdges`, `Shaded`, `Wireframe`, `Arctic`, `XRay`), `RenderOptions` (defaulting to flat unlit `lighting: false`, `show_edges: true`, `edl_strength: 0.25`, and `uses_post_pass() == false` so standard CAD drafting skips AO passes altogether), the `19 × 16 B = 304 B` `FrameUniform` (`from_camera`, `from_options`, and HiDPI-aware `from_options_ppp`), and `RenderDevice`. When opening a headless adapter in `RenderDevice::open_headless`, `wgpu::Limits::default().using_resolution(adapter.limits())` inherits the display resolution limits while clamping `max_buffer_size` and `max_storage_buffer_binding_size` to `MAX_GPU_BUFFER_BYTES = 256 MiB` for strict WebGPU portability.

```rust
--8<-- "laika_viewer/crates/render/src/device.rs"
```

### Step 3 · `crates/render/src/shaders/mesh.wgsl`

`mesh.wgsl` transforms `24 B` `GpuVertex` records using `112 B` `InstanceRow` storage buffers and `16 B` camera-rebased `translations`, collapsing hidden (`4`), wireframe-only (`8`), and clipping-plane widget (`32`) rows (`(inst.flags & 44u) != 0u`) offscreen in `vs_main`. In `fs_main`, it discards fragments failing any of the `≤ 6` active `clip_planes` (with `CLIP_SLACK = 2^-17` relative tolerance), reconciles mirrored determinant winding via `eff_front = front != (in.mirrored != 0u)`, tints cut open-shell backfaces toward terracotta, evaluates `Arctic` chalk, flat unlit CAD colors, or 2-lobe studio lighting using `cofactor_normal`, applies selection/hover highlights, and computes quadratic `XRay` rim-Fresnel opacity.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/mesh.wgsl"
```

### Step 4 · `crates/render/src/shaders/ribbon.wgsl`

`ribbon.wgsl` extrudes `48 B` `StrokeSegment` instances into `9`-vertex anti-aliased capsules (`0..6`) and `12 px` (`0.60`-aspect) SDF vector arrowheads (`6..9`). `vs_main` culls hidden back-facing solid creases via `det`-oriented `oct16×2` normals (`face_normal`), clips segments in 4D homogeneous space against the Reverse-Z near plane (`c.z - c.w ≤ 0`), scales pen width by physical `dpr = clamp(abs(frame.view_flags.z), 1.0, 4.0)`, and tucks shaft endpoints inside arrowhead bases. `fs_main` convolves the stroke band against an exact unit pixel square (`box_cdf` + `band_area`), evaluates 2D triangle signed distance (`tri_dist_px`) on arrowheads, and resolves coplanar and concave board-to-board seams via 2-tap screen-affine Reverse-Z plane extrapolation (`plane_z` + `axis_grad`) against read-only `scene_depth`.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl"
```

### Step 5 · `crates/render/src/shaders/point.wgsl`

`point.wgsl` renders `32 B` `MarkerDot` instances in two geometric modes selected by the sign of `d.radius_px`. Negative values (`-spacing_mm`) denote Potree `PointCloud` splats: `vs_main` projects world radius across perspective and orthographic cameras via `proj_y`, snaps `[px_i - ir, px_i + ir + 1]` to exact integer pixel bounds, shaves diagonal corners via `corner_rr = 2 * ir² - 0.001`, preserves unbiased `ndc.z` for hardware Early-Z, and outputs `alpha = 1.0` (flat unlit RGB or optional two-sided Lambert shading). Non-negative values denote standalone CAD `Point` markers expanded into smooth dark-ringed billboards with `alpha = 0.5` so downstream Eye-Dome Lighting skips them cleanly.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/point.wgsl"
```

### Step 6 · `crates/render/src/shaders/grid.wgsl`

`grid.wgsl` procedurally generates all `123` lines of the finite `CPlane` construction grid purely from `@builtin(vertex_index)` (`0..6`) and `@builtin(instance_index)` (`0..123`) with zero vertex buffers: `60` X-parallel and `60` Y-parallel minor/major/perimeter hairlines (`k ∈ [-30, -1] ∪ [1, 30]`), followed by the drafting Red `X`-axis (`120`), Green `Y`-axis (`121`), and Blue `+Z` normal tick (`122`), clipped in homogeneous space (`c.w - c.z ≥ 0`) and anti-aliased in screen pixels without radial distance fog.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/grid.wgsl"
```

### Step 7 · `crates/render/src/shaders/clip.wgsl`

`clip.wgsl` houses four entry points shared by `SectionPass`: `vs_count` and `fs_count` accumulate `-1.0 / +1.0` (`× 64.0` when selected) Jordan ray-crossing parity across opaque `FLAG_CLOSED_SOLID` triangles behind plane `idx` into `R16Float`; `vs_fs` emits a single clip-space fullscreen triangle (`(-1,-1), (3,-1), (-1,3)`); `fs_cap` intersects eye rays with plane `idx` where `count_val > 0.5`, trims against all other active clipping planes, draws inter-plane creases, `8`-neighbor borders, and `45°` architectural hatch, and writes `@builtin(frag_depth) = z_ndc`; and `fs_edl` resolves scale-invariant Reverse-Z logarithmic Eye-Dome Lighting from `(src_tex, cloud_depth)` into the main framebuffer.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/clip.wgsl"
```

### Step 8 · `crates/render/src/shaders/ssao.wgsl`

`ssao.wgsl` implements G-buffer-free ambient and floor contact shading over `Depth32Float`: `vs_main` draws a fullscreen triangle; `fs_ao` reconstructs 3D camera-rebased positions (`solid_pos`) and one-sided 4-tap surface normals (`solid_normal`) to integrate `3`-slice IGN-jittered Jimenez GTAO (`gtao_arc`) on solids (`z > 0`) and `12 × 4` footprint-culled 3D floor contact shadow rays on the ground plane (`z ≤ 0`); `fs_blur_x` runs a `7`-tap depth-aware horizontal bilateral pass; and `fs_composite_y` performs a `2 × 5` bilateral upsample while compositing exterior-only silhouettes (`zc ≤ 0` bordering `load_z > 0` solids).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ssao.wgsl"
```

### Step 9 · `crates/render/src/shaders/gizmo.wgsl`

`gizmo.wgsl` contains both passes of the 3D Gumball overlay. `vs_main` scales CSS-pixel `GizmoVertexIn` coordinates into camera-rebased millimetres by `mm_per_px`, projects through `frame.view_proj`, zooms clip coordinates into the cropped sub-tile via `c.xy * gizmo.tile_xform.xy + c.w * gizmo.tile_xform.zw`, and highlights the active/hovered handle (`f32(v.handle_id) == gizmo.axis_x.w`) in gold `vec3(0.96, 0.68, 0.08)`, while `fs_main` outputs flat unlit `vec4(in.base_rgb, 1.0)`. `vs_composite` and `fs_composite` draw the resolved `2×` sub-tile over `canvas_rect`, dividing `pixel.rgb / max(pixel.a, 0.00001)` to restore un-attenuated edge RGB after `4× MSAA` resolve against `TRANSPARENT` before `PREMULTIPLIED_ALPHA_BLENDING`.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/gizmo.wgsl"
```

### Step 10 · `crates/render/src/shaders.rs`

`shaders.rs` embeds all seven WGSL studio shader sources at compile time via `include_str!` (`MESH_WGSL`, `RIBBON_WGSL`, `POINT_WGSL`, `GRID_WGSL`, `GIZMO_WGSL`, `SSAO_WGSL`, `CLIP_WGSL`) and validates every module through `naga::front::wgsl::parse_str` and `naga::valid::Validator::new(ValidationFlags::all(), Capabilities::empty())` in `all_seven_studio_wgsl_shaders_parse_cleanly_under_naga`—guaranteeing strict WebGPU WGSL type, binding, and uniformity compliance on every test run.

```rust
--8<-- "laika_viewer/crates/render/src/shaders.rs"
```

### Step 11 · `crates/render/src/pipelines.rs`

`pipelines.rs` centralizes `DEPTH_FORMAT` (`Depth32Float`), `GIZMO_MSAA_SAMPLES` (`4`), vertex/instance buffer layouts (`24 B` `mesh_vbo_layout`, `48 B` `stroke_vbo_layout`, `32 B` `marker_vbo_layout`, `32 B` `gizmo_vbo_layout`), dummy-safe GPU buffer allocation (`upload_or_dummy`), Reverse-Z pipeline construction (`CompareFunction::GreaterEqual`, `DepthBiasState::default()`), `build_gizmo_pipelines` (`4× MSAA` `gizmo-mesh` + premultiplied `gizmo-comp`), and `begin_cad_pass`. Notice line `182`: `build_pipeline` sets `depth = (lbl != "ribbon").then_some(depth_write)`, omitting the depth attachment on `ribbon_pipe` so Stage 5 can bind `Depth32Float` as a sampled texture without triggering a WebGPU read/write hazard.

```rust
--8<-- "laika_viewer/crates/render/src/pipelines.rs"
```

### Step 12 · `crates/render/src/widget_mesh.rs`

`widget_mesh.rs` procedurally lathes the constant-CSS-pixel 13-handle 3D Gumball mesh (`gizmo_vertices`, `19,116` vertices across `24`-sided shafts of radius `2.2 px`, `14 px` × `5.5 px` cones, `5 px` scale spheres at `BALL_AT`, `[22..34]² px` planar translation slabs, `1.8 px` quarter-torus rotation arcs, and the `6 px` center hub across handle IDs `0..=12`), defines the `112 B` (`7 × 16 B`) `GizmoUniform`, computes `64 px`-aligned `2×`-supersampled sub-tile placement (`compute_gizmo_placement`), and verifies finiteness, bounds, and 13-handle completeness in `gizmo_mesh_is_finite_bounded_and_covers_all_13_handles`.

```rust
--8<-- "laika_viewer/crates/render/src/widget_mesh.rs"
```

### Step 13 · `crates/render/src/packet.rs`

`packet.rs` defines `ScenePacket` (carrying split `(geom_revision, revision)` counters, opaque-before-translucent sorted indices, `local_bounds`, `solid_rows`, Arvo's `row_world_bounds`, `ambient()`, `floor_footprint()`, and `upload_buffers`), `GizmoDrawState`, and low-level texture/pass helpers (`tex_bgl_entry`, `create_tex_2d`, `begin_color_pass`, and `build_entry_pipeline`) reused across `SectionPass`, `SsaoPass`, and `SceneGpu`.

```rust
--8<-- "laika_viewer/crates/render/src/packet.rs"
```

### Step 14 · `crates/render/src/gizmo_gpu.rs`

`gizmo_gpu.rs` implements `GizmoOverlayGpu`—lazily allocating the `64 px`-aligned `4× MSAA` color, `4× MSAA` `Depth32Float`, and `1×` `Rgba8Unorm` resolve views (`alloc_gizmo_tile`) and encoding `"gizmo-msaa"` (`LoadOp::Clear(0.0)` on depth) followed by `"gizmo-composite"`—plus `SceneGpu` helper passes (`draw_opaque_triangles`, `draw_points_pass`, color-only `encode_overlay_pass` binding `depth_view` at `@group(1)`, `draw_gizmo_pass`, `write_instances`, and `buffers_for_pick`).

```rust
--8<-- "laika_viewer/crates/render/src/gizmo_gpu.rs"
```

### Step 15 · `crates/render/src/scene_gpu.rs`

`scene_gpu.rs` owns `SceneGpu`, managing GPU uniform, storage, vertex, and index buffers alongside `grid_pipe`, `mesh_pipe`, `translucent_pipe`, `xray_pipe`, `ribbon_pipe`, `point_pipe`, `GizmoOverlayGpu`, and `AnchorRebase`. In `SceneGpu::upload`, static tessellations (`vertex_buf`, `index_buf`, `stroke_buf`, `marker_buf`) are re-uploaded only when `pkt.geom_revision` advances; when `pkt.revision` changes during interactive Gumball transforms or selection highlights (or when camera panning triggers an `AnchorRebase` jump), `instance_buf` and `translation_buf` update **in-place** via `queue.write_buffer` with zero `wgpu::Buffer` allocations.

```rust
--8<-- "laika_viewer/crates/render/src/scene_gpu.rs"
```

### Step 16 · `crates/render/src/clip.rs`

`clip.rs` implements `SectionPass` and its `80 B` (`5 × 16 B`) `CapUniform`, pre-allocating `MAX_CLIP_PLANES + 1 = 7` uniform buffers (`0..6` for per-plane cap passes and slot `6` for Eye-Dome Lighting so all passes in a frame submit from independent uniform bindings without overwriting each other before execution!) and lazily resizing `counts_tex` (`R16Float`), `cloud_color_tex`, and `cloud_depth_tex` across `encode_caps` and `encode_points_edl`.

```rust
--8<-- "laika_viewer/crates/render/src/clip.rs"
```

### Step 17 · `crates/render/src/ssao.rs`

`ssao.rs` defines the `144 B` (`9 × 16 B`) `SsaoUniform` (`from_camera`) and `SsaoPass`, lazily sizing the two DPR-scaled `R8Unorm` ping-pong attachments (`scale = (1.0 / ppp.max(1.0)).clamp(0.25, 0.5)`) and encoding the three color-only fullscreen triangle passes (`"ssao-raw"` → `"ssao-bx"` → alpha-blended `"ssao-cy"`) with `Depth32Float` bound read-only at `@group(0) @binding(0)`.

```rust
--8<-- "laika_viewer/crates/render/src/ssao.rs"
```

## Run and observe

Compile `laika-viewer-render` with strict Clippy lints, run its unit tests (`naga` validation of all seven WGSL shaders and 13-handle Gumball mesh verification), and check WebAssembly target compatibility:

```sh
cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-render
cargo check -p laika-viewer-render --target wasm32-unknown-unknown
```

Both Stage 04 unit tests—`all_seven_studio_wgsl_shaders_parse_cleanly_under_naga` (`shaders.rs:17`) and `gizmo_mesh_is_finite_bounded_and_covers_all_13_handles` (`widget_mesh.rs:259`)—execute in milliseconds even without a display server.

## Predict and try

Before running the targeted test filters below, work through two architectural predictions:

1. **Grid depth-write interaction with 3D floor shadows:** In `scene_gpu.rs:111`, `grid_pipe` is built with `depth_write = false`. Predict what happens in `ssao.wgsl` (`fs_ao` and `fs_blur_x`) if you flip `grid_pipe`'s `depth_write` flag to `true`.
2. **Constant-screen-size Gumball sub-tile bounds:** In `widget_mesh.rs:259`, every `GizmoVertex.pos_px` coordinate is bounded within `±(ARM + 3.0)` CSS pixels (`99 px`) across all `13` handle IDs (`0..=12`), and `compute_gizmo_placement` scales `pos_px` by `mm_per_px` before projecting through `view_proj`. Predict how the `64 px`-aligned `tile` texture dimensions change when you zoom the camera `100×` closer to the Gumball origin.

Run both unit tests directly by filter name to inspect them:

```sh
cargo xtest -p laika-viewer-render -- all_seven_studio_wgsl_shaders_parse_cleanly_under_naga --nocapture
cargo xtest -p laika-viewer-render -- gizmo_mesh_is_finite_bounded_and_covers_all_13_handles --nocapture
```

- **Why `grid_pipe` must keep `depth_write = false`:** `ssao.wgsl` distinguishes solid geometry (`z > 0.0`, shaded with 3-slice GTAO) from the construction-plane floor (`z ≤ 0.0`, shaded with `12 × 4` 3D ground contact rays). If `grid_pipe` wrote `z > 0.0` into `Depth32Float` along every `100 mm` grid line, `fs_ao` would misclassify `1 px` grid lines as elevated solid geometry and `fs_blur_x` / `fs_composite_y` would reject solid/floor crossings (`(zq > 0.0) != is_solid`), carving bright unshadowed grid tracks right through soft floor contact shadows! Keeping `depth_write = false` lets foreground solids occlude the grid via `GreaterEqual` while keeping `Depth32Float == 0.0` across the entire floor.
- **Zoom-invariant sub-tile footprint:** Because `mm_per_px` shrinks by `100×` when camera distance shrinks by `100×`, the world-space offset `local_mm = axes * pos_px * mm_per_px` cancels perspective magnification (`1 / c.w`), keeping `[rw, rh]` nearly constant in screen pixels (`~200–260 px` at `1×` DPR) and reusing the exact same `64 px`-aligned `GizmoTile` allocation without resizing textures during zoom!

## Question and answer

**Why does `SectionPass::encode_caps` allocate `MAX_CLIP_PLANES + 1` (`7`) separate `CapUniform` buffers instead of calling `queue.write_buffer` on a single `80 B` uniform buffer inside the `for p in 0..n` loop?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Trace when `rd.queue.write_buffer` executes relative to `enc.begin_render_pass(...)` when encoding three active clipping planes (`p = 0, 1, 2`) plus `encode_points_edl` into a single `wgpu::CommandEncoder` before `rd.queue.submit(...)`.

    **The answer:** All `queue.write_buffer` staging writes queued before `queue.submit` take effect *before* the submitted command buffer begins executing on the GPU! If `p = 0, 1, 2` and `encode_points_edl` overwrote the same `80 B` `wgpu::Buffer`, every recorded render pass in `enc` would read only the final overwrite (`plane = 0, edl = 0.25`), collapsing multi-plane section caps onto plane `0`. Indexing dedicated `ubo_bufs[0..6]` per clip plane and `ubo_bufs[6]` for `fs_edl` gives each pass in the frame an immutable uniform snapshot.

## Validation

Confirm that `cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings` reports zero warnings, `cargo xtest -p laika-viewer-render` passes offline `naga` validation of all seven WGSL shaders and 13-handle Gumball bounds checks, `cargo check -p laika-viewer-render --target wasm32-unknown-unknown` compiles cleanly without native-only blocking calls, and `laika-viewer-cli verify-stages` builds and tests `Stage 04` in an isolated workspace.

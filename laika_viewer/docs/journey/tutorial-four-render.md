# Tutorial 4 · WGPU 29 Reverse-Z studio passes, Arctic mode and hidden-line ribbons

## Goal

Build the core rendering pipelines of `L1` `laika-viewer-render` (`device`, `packet`, `pipelines`, `shaders`, `scene_gpu`, and five WGSL passes: `mesh`, `ribbon`, `point`, `grid`, and `gizmo`) with `naga` shader validation, cofactor normal lighting, Arctic clay dome shading, X-Ray translucency, and backface-culled screen-space strokes.

![Arctic clay ambient-dome shading over a bicubic NURBS wave canopy, revolved NURBS vessel, and cylindrical BRep columns](../screenshots/tutorials/t04.png)

> **Preview note:** The render above previews the Arctic clay + hidden-line ribbon passes you write in this tutorial; in the very next lesson ([Tutorial 5](tutorial-five-picking.md)) you wire offscreen PNG readback (`target/tutorial-05-pick.png`), and in [Tutorial 9](tutorial-nine-ui.md) you open the live interactive 3D window!

## How it works

`RenderDevice` wraps `(wgpu::Device, wgpu::Queue)` capped to portable `256 MiB` WebGPU buffer limits so the exact same `SceneGpu` runs headlessly in the CLI and interactively inside `eframe` on desktop and WebAssembly. `mesh.wgsl` transforms unpacked `oct32` normals by the `3×3` cofactor matrix `adj(M)` so non-uniformly scaled solids keep perpendicular lighting, while `ribbon.wgsl` decodes `StrokeSegment.facing_oct` (`oct16×2`), culls hidden back-facing solid edges (`dot(n0, to_eye) <= 0 && dot(n1, to_eye) <= 0`), and applies a `0.04%` multiplicative Reverse-Z depth nudge (`clip.z * 1.0004`) so foreground creases sit cleanly on top of their own faces without ever bleeding through occluding geometry.

![144-byte FrameUniform, cofactor studio & Arctic shading lobes, and hidden-line ribbon extrusion](../screenshots/tutorials/explain-04-render.png)

## Prerequisites and owned files

Requires [Tutorial 2](tutorial-two-geometry.md) and [Tutorial 3](tutorial-three-mesh.md). Owns **11 files** in `crates/render/` (every file `<= 225` lines):

1. `crates/render/Cargo.toml`
2. `crates/render/src/device.rs`
3. `crates/render/src/packet.rs`
4. `crates/render/src/pipelines.rs`
5. `crates/render/src/shaders.rs`
6. `crates/render/src/shaders/mesh.wgsl`
7. `crates/render/src/shaders/ribbon.wgsl`
8. `crates/render/src/shaders/point.wgsl`
9. `crates/render/src/shaders/grid.wgsl`
10. `crates/render/src/shaders/gizmo.wgsl`
11. `crates/render/src/scene_gpu.rs`

### Append-only checkpoint slice (`Stage 04`)

Append `wgpu`, `png`, `ab_glyph`, `pollster`, and `laika-viewer-render` to root `Cargo.toml`, write the 5-module `Stage 04` `crates/render/src/lib.rs` stub below ([Tutorial 5](tutorial-five-picking.md) expands `crates/render/src/lib.rs` with `snapshot`, `pick`, `canvas`, `visuals`, and `diagram`), and append `pub use laika_viewer_render as render;` to `src/lib.rs`:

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
pub mod device;
pub mod packet;
pub mod pipelines;
pub mod scene_gpu;
pub mod shaders;
```

```rust
// Append to src/lib.rs:
pub use laika_viewer_render as render;
```

## Core code walkthrough

### 16-byte-aligned `FrameUniform` and anchored section plane (`crates/render/src/device.rs:41:106`)

```rust
--8<-- "laika_viewer/crates/render/src/device.rs:41:106"
```

Because `mesh.wgsl` evaluates positions in camera-anchored coordinates `x_rel = x_world - anchor_mm`, `FrameUniform::from_camera` shifts the world section-plane offset `d_world` to `d_rel = d_world + n · anchor_mm` so `n · x_rel + d_rel == n · x_world + d_world` holds with zero `f32` cancellation.

### Multiplicative Reverse-Z bias & `oct16×2` back-edge culling (`crates/render/src/shaders/ribbon.wgsl:77:118`)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl:77:118"
```

In opaque solid modes (`ShadedEdges`, `Arctic`) with no active section cut, `vs_main` decodes both adjacent face normals `(n0, n1)` from `s.facing_oct` and discards the edge in the vertex stage whenever both faces point away from the camera, while `bias_reverse_z` nudges remaining front/silhouette edges toward the eye by `0.04%` (`~0.88 mm` at `2.2 m`).

## Build

### Step 1 · `crates/render/Cargo.toml`

- **What you're building:** `L1` render manifest linking `wgpu 29`, `png`, `ab_glyph`, native-only `pollster`, and test-only `naga`.
- **Key invariant:** Zero `egui`, `eframe`, `winit`, or `rfd` dependencies—`crates/render` compiles identically for headless servers and browser WASM.
- **Watch out for:** Gate `pollster` behind `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]` because WebAssembly cannot block the browser main thread.

```toml
--8<-- "laika_viewer/crates/render/Cargo.toml"
```

### Step 2 · `crates/render/src/device.rs`

- **What you're building:** `DisplayStyle` (`ShadedEdges`, `Shaded`, `Wireframe`, `Arctic`, `XRay`), `144 B` `FrameUniform`, and `RenderDevice`.
- **Key invariant:** Every `vec4` row in `FrameUniform` is `16`-byte aligned (`9 × 16 = 144 B`), satisfying WebGPU's strict uniform-buffer layout rules.
- **Watch out for:** `open_headless` tries hardware Vulkan/Metal/DX12 first and falls back to software adapters so CI containers without discrete GPUs still render snapshots when Mesa/lavapipe is installed.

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

- **What you're building:** `DEPTH_FORMAT` (`Depth32Float`), VBO attribute layouts (`24 B` vertex, `48 B` stroke instance, `32 B` marker instance), bind-group helpers, and `wgpu::RenderPipeline` constructors.
- **Key invariant:** Every 3D pipeline uses `CompareFunction::GreaterEqual` against `Depth32Float` cleared to `0.0` (Infinite Reverse-Z), except `gizmo` which uses `CompareFunction::Always` so handles remain visible inside solids.
- **Watch out for:** `stroke_vbo_layout` and `marker_vbo_layout` set `VertexStepMode::Instance`, avoiding WGSL `vec3<f32>` storage-buffer `16`-byte alignment traps!

```rust
--8<-- "laika_viewer/crates/render/src/pipelines.rs"
```

### Step 5 · `crates/render/src/shaders.rs`

- **What you're building:** Compile-time `include_str!` WGSL constants for the five core studio passes plus a `naga` front-end parser test.
- **Key invariant:** `all_five_studio_wgsl_shaders_parse_cleanly_under_naga` catches WGSL syntax or type errors on every `cargo xtest` run even on headless runners with zero GPU adapter.
- **Watch out for:** `pick.wgsl` is embedded in `pick.rs` in [Tutorial 5](tutorial-five-picking.md), so `Stage 04` has zero forward file references and compiles standalone immediately!

```rust
--8<-- "laika_viewer/crates/render/src/shaders.rs"
```

### Step 6 · `crates/render/src/shaders/mesh.wgsl`

- **What you're building:** Solid surface shader with `oct32_decode`, `cofactor_normal`, section-plane discard + backface cut tint, Studio key/fill/rim lighting, Arctic clay dome shading, and gold/cyan selection/hover highlights.
- **Key invariant:** `!front_facing` flips `n` toward the eye and tints exposed section-cut interiors terracotta (`vec3(0.84, 0.44, 0.34)`) when `frame.cplane_origin.w > 0.5`.
- **Watch out for:** `FLAG_HIDDEN` (`bit 2 = 4u`) collapses hidden vertices outside the clip volume (`vec4(2.0, 2.0, 2.0, 1.0)`) without rebuilding the scene VBO!

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/mesh.wgsl"
```

### Step 7 · `crates/render/src/shaders/ribbon.wgsl`

- **What you're building:** Screen-space antialiased quad extrusion (`corners 0..6`) + `11 px` directional arrowhead triangles (`corners 6..9`) with `oct16×2` hidden-line culling.
- **Key invariant:** `edge_dist` interpolates across `[-half_w - 1, +half_w + 1]` in physical pixels so `fs_main` computes smooth `1 px` coverage anti-aliasing without MSAA.
- **Watch out for:** Disable `facing_oct` back-edge culling automatically when `style` is `Wireframe` (`2.0`), `XRay` (`4.0`), or when a section plane slices open interiors (`cplane_origin.w >= 0.5`).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl"
```

### Step 8 · `crates/render/src/shaders/point.wgsl`

- **What you're building:** Dual-mode billboard shader drawing crisp `1.5 px`-ringed CAD reference points (`NO_NORMAL`) and lit spherical `PointCloud` splats (`oct32` normal).
- **Key invariant:** Reconstructing `z_sphere = sqrt(1 - r^2)` across each circular splat gives dense `.xyz` survey scans true 3D relief even without surface triangulation.
- **Watch out for:** Discard fragments with `r > 1.0` so square billboards clip cleanly to circles in the depth buffer.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/point.wgsl"
```

### Step 9 · `crates/render/src/shaders/grid.wgsl`

- **What you're building:** Procedural `CPlane` reference grid (`100 mm` minor cells, `1,000 mm = 1 m` major lines, red `+X` and green `+Y` axes) with `fwidth` screen-space anti-aliasing.
- **Key invariant:** Distance fade `exp(-dist_mm / (distance_m * 4500))` prevents Moiré aliasing near the horizon at any SI zoom scale.
- **Watch out for:** Write `depth_write = false` on `grid_pipe` so floor lines blend cleanly without occluding geometry at `Z = 0`.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/grid.wgsl"
```

### Step 10 · `crates/render/src/shaders/gizmo.wgsl`

- **What you're building:** Always-on-top RGB Gumball axis & arrowhead shader highlighting hovered/dragged handles (`sub_id != 0`) in warm gold.
- **Key invariant:** `Gizmo` handle coordinates are already subtracted against `anchor_mm` on the CPU, so `gizmo.wgsl` projects `s.p0` and `s.p1` directly through `frame.view_proj`.
- **Watch out for:** Guard zero-length axis projections (`seg_len < 1e-4`) when looking straight down an active axis.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/gizmo.wgsl"
```

### Step 11 · `crates/render/src/scene_gpu.rs`

- **What you're building:** `SceneGpu` managing revision-tracked GPU buffer synchronization, `AnchorRebase` updates, and the 5-stage Reverse-Z draw sequence.
- **Key invariant:** `SceneGpu::upload` only re-uploads geometry buffers when `pkt.revision != self.uploaded_revision` and only re-uploads `translation_buf` when `revision` or `rebase.anchor_mm` (`50 m` hysteresis) changes!
- **Watch out for:** Always draw `grid` -> `solids` -> `ribbons` -> `points` -> `gizmo` so opaque solids populate `Depth32Float` before alpha-blended ribbons and splats test against it.

```rust
--8<-- "laika_viewer/crates/render/src/scene_gpu.rs"
```

## Run and observe

Validate all five studio WGSL shaders under `naga` and check both native and `wasm32` targets right now:

```sh
cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-render
cargo check -p laika-viewer-render --target wasm32-unknown-unknown
```

## Predict and try

Predict what happens to a `100 mm`-thick timber beam at `d = 2.2 m` camera distance if `bias_reverse_z` in `ribbon.wgsl` used an additive bias `clip.z + 2.0e-5 * clip.w` with `z_near = 1e-4 * d`:

- At the beam (`w ≈ d`), `z_ndc = z_near / w = 1e-4`, so adding `+2.0e-5` increases `z_ndc` by `20%`—pulling back-side edges **forward by `~360 mm`**, straight through the `100 mm` beam!
- Multiplying `clip.z * 1.0004` shifts depth by `0.04%` (`~0.88 mm`), keeping creases crisp on front faces and `100%` occluded behind `2 mm` sheets.

## Question and answer

**Why does `mesh.wgsl` transform normals with the `3×3` cofactor matrix `adj(M)` instead of `(inst.model * vec4(n, 0.0)).xyz`?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Take a `45°` bevel face with normal `n = (1, 0, 1) / sqrt(2)` and scale `X` by `10` (`M = diag(10, 1, 1)`). The stretched surface becomes nearly horizontal (`slope 1/10`, true normal `(1, 0, 10) / sqrt(101)`), whereas `M * n` points nearly horizontal `(10, 0, 1)`!

    **The answer:** Surface normals are covectors that transform by `(M^-1)^T`. Because `adj(M) = det(M) * (M^-1)^T` is a pure polynomial of three cross products (`cross(c1, c2)`, `cross(c2, c0)`, `cross(c0, c1)`), normalizing `adj(M) * n` gives the exact perpendicular normal under arbitrary non-uniform scaling without ever dividing by a near-zero determinant.

## Validation

Verified via `cargo clippy -p laika-viewer-render -- -D warnings` (`0` warnings), `naga` WGSL validation, `cargo check -p laika-viewer-render --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 04`).

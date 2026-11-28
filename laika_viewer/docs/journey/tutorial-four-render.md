# Tutorial 4 · WGPU 29 Reverse-Z studio passes, Arctic mode and ribbons

## Goal

Build the core rendering pipelines of `L1` `laika-viewer-render` (`device`, `shaders`, `scene_gpu`, and five WGSL passes: `mesh`, `ribbon`, `point`, `grid`, and `gizmo`) with `naga` shader validation, cofactor normal lighting, Arctic clay shading, X-Ray translucency, and antialiased screen-space strokes.

![Arctic museum-board ambient dome shading on the showcase pavilion with NURBS canopy and BRep columns](../screenshots/tutorials/t04.png)

## How it works

`RenderDevice` wraps `(wgpu::Device, wgpu::Queue)` capped to portable `256 MiB` WebGPU buffer limits so the exact same `SceneGpu` runs headlessly in the CLI and interactively inside `eframe` on desktop and WebAssembly. `mesh.wgsl` transforms unpacked `oct32` normals by the `3×3` cofactor matrix `adj(M)` so non-uniformly scaled solids keep perpendicular lighting, while `ribbon.wgsl` and `point.wgsl` bind `StrokeSegment` (`48 B`) and `MarkerDot` (`32 B`) as instanced vertex buffers (`VertexStepMode::Instance`)—avoiding `vec3<f32>` storage-struct padding pitfalls and extruding crisp pixel-width strokes, `11 px` arrowheads, and circular splats directly in clip space.

![144-byte FrameUniform, cofactor studio & Arctic shading lobes, and screen-space ribbon extrusion](../screenshots/tutorials/explain-04-render.png)

## Prerequisites and owned files

Requires [Tutorial 2](tutorial-two-geometry.md) and [Tutorial 3](tutorial-three-mesh.md). Owns **9 files** in `crates/render/`:

1. `crates/render/Cargo.toml`
2. `crates/render/src/device.rs`
3. `crates/render/src/shaders.rs`
4. `crates/render/src/scene_gpu.rs`
5. `crates/render/src/shaders/mesh.wgsl`
6. `crates/render/src/shaders/ribbon.wgsl`
7. `crates/render/src/shaders/point.wgsl`
8. `crates/render/src/shaders/grid.wgsl`
9. `crates/render/src/shaders/gizmo.wgsl`

### Compilable checkpoint slice (`Stage 04`)

Add `"crates/render"` to `[workspace].members` in `Cargo.toml`, expose `pub mod device; pub mod scene_gpu; pub mod shaders;` in `crates/render/src/lib.rs`, and add `pub use laika_viewer_render as render;` in root `src/lib.rs`. ([Tutorial 5](tutorial-five-picking.md) appends `pub mod pick;` and `pub mod diagram;` without modifying these files.)

## Core code walkthrough

### 16-byte-aligned `FrameUniform` and anchored section plane (`crates/render/src/device.rs:41:106`)

```rust
--8<-- "laika_viewer/crates/render/src/device.rs:41:106"
```

Because `mesh.wgsl` evaluates positions in camera-anchored coordinates `x_rel = x_world - anchor_mm`, `FrameUniform::from_camera` shifts the world section-plane offset `d_world` to `d_rel = d_world + n · anchor_mm` so `n · x_rel + d_rel == n · x_world + d_world` holds with zero `f32` cancellation.

## Build

### Step 1 · `crates/render/Cargo.toml`

Create `crates/render/Cargo.toml` (notice zero `egui`, `eframe`, `winit`, or `rfd` dependencies; `pollster` is gated to `not(target_arch = "wasm32")` and `naga` validates WGSL in `dev-dependencies`).

```toml
--8<-- "laika_viewer/crates/render/Cargo.toml"
```

### Step 2 · `crates/render/src/device.rs`

Type `crates/render/src/device.rs` for `DisplayStyle`, `144 B` `FrameUniform`, and `RenderDevice`.

```rust
--8<-- "laika_viewer/crates/render/src/device.rs"
```

### Step 3 · `crates/render/src/shaders.rs`

Type `crates/render/src/shaders.rs` embedding all WGSL sources and validating every shader entry point through `naga::front::wgsl::parse_str`.

```rust
--8<-- "laika_viewer/crates/render/src/shaders.rs"
```

### Step 4 · `crates/render/src/shaders/mesh.wgsl`

Type `crates/render/src/shaders/mesh.wgsl` implementing `oct32_decode`, `cofactor_normal`, section clipping, Studio + Arctic + X-Ray shading, and selection/hover highlights.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/mesh.wgsl"
```

### Step 5 · `crates/render/src/shaders/ribbon.wgsl`

Type `crates/render/src/shaders/ribbon.wgsl` to extrude `StrokeSegment` instances into antialiased pixel-width quads (`0..6`) plus optional arrowhead caps (`6..9`) with `+2e-5 * w` Reverse-Z bias.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl"
```

### Step 6 · `crates/render/src/shaders/point.wgsl`

Type `crates/render/src/shaders/point.wgsl` for signed-distance CAD point badges and spherical point-cloud splats.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/point.wgsl"
```

### Step 7 · `crates/render/src/shaders/grid.wgsl` and `gizmo.wgsl`

Type `grid.wgsl` (antialiased `fwidth` `CPlane` floor grid with red/green `X`/`Y` axes) and `gizmo.wgsl` (always-on-top Gumball handle pass):

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/grid.wgsl"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/gizmo.wgsl"
```

### Step 8 · `crates/render/src/scene_gpu.rs`

Type `crates/render/src/scene_gpu.rs` to manage GPU vertex/index/instance/translation buffers and encode the Reverse-Z CAD draw sequence.

```rust
--8<-- "laika_viewer/crates/render/src/scene_gpu.rs"
```

## Run and observe

Validate all WGSL modules with `naga` and check both native and `wasm32` compilation:

```sh
cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-render
cargo check -p laika-viewer-render --target wasm32-unknown-unknown
```

`all_six_wgsl_shaders_parse_cleanly_under_naga` parses every shader module cleanly with zero warnings.

## Predict and try

Predict what happens to shading on a beam scaled non-uniformly by `(10.0, 1.0, 1.0)` if `mesh.wgsl` transformed normals with `(inst.model * vec4(n, 0.0)).xyz` instead of `cofactor_normal(inst.model, n)`. Scaling `X` by `10` tilts naive tangent-transformed normals toward `+X` instead of keeping them perpendicular to tilted faces; the cofactor matrix `adj(M) = det(M) * M^-T` preserves exact surface perpendicularity without computing a singular matrix inverse.

## Question and answer

**Why does `ribbon.wgsl` multiply perspective `clip.z` by `1.0004` (plus `oct16×2` back-face culling) instead of adding a constant `+2.0e-5 * clip.w`?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Under Infinite Reverse-Z (`z_ndc = z_near / z_eye`), an additive `z_ndc` offset `\Delta z_ndc` shifts eye depth by `\Delta z_eye ≈ (z_eye^2 / z_near) * \Delta z_ndc`, which grows *quadratically* with camera distance and pulls hidden back edges right through thin beams and slabs!

    **The answer:** Scaling `clip.z * (1.0 + 4.0e-4)` multiplies `z_ndc` by `1.0004`, which corresponds to dividing `z_eye` by `1.0004`—an exact `0.04%` eye-depth nudge (`~0.88 mm` at `2.2 m`) at every zoom scale, paired with `dot(n0, to_eye) > 0 || dot(n1, to_eye) > 0` so back-facing solid edges never poke through front faces.

## Validation

Verified via `cargo clippy -p laika-viewer-render -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-render`, `cargo check -p laika-viewer-render --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 04`).

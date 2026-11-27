# Tutorial 5 · Cropped Rg32Uint GPU picking, PNG snapshots and Wood diagrams

## Goal

Complete `L1` `laika-viewer-render` (`pick.wgsl`, `pick.rs`, `diagram.rs`, and `lib.rs`) with a cropped `19×19 px` `Rg32Uint` GPU ID pick pass, headless `RGBA8` PNG snapshot rendering, and a pure-Rust Wood-style technical sheet rasterizer.

![X-Ray translucent Fresnel mode revealing internal joint pockets, columns, and ring geometry](../screenshots/tutorials/t05.png)

## How it works

Reading back a full `4K` ID texture on hover would stall PCIe/UMA bandwidth. Instead, `pick_id_at` sets a `19×19 px` hardware scissor rectangle around `(cursor_x, cursor_y)`, renders `(entity_slot, sub_id)` into an `Rg32Uint` target with Reverse-Z `Depth32Float`, copies only that `256 B`-row-aligned `19×19` tile to a staging buffer, and returns the closest non-zero `EntityId` to the cursor center. Alongside `render_scene_rgba8` (which drives visual snapshot tests and `laika-viewer-cli exec --render`), `diagram.rs` rasterizes anti-aliased Wood-style 3-panel technical diagrams using `ab_glyph` and `ThemeTokens` in 100% pure Rust.

![Cropped 19x19 Rg32Uint GPU pick window, offscreen RGBA8 PNG readback, and pure-Rust technical sheet renderer](../screenshots/tutorials/explain-05-picking.png)

## Prerequisites and owned files

Requires [Tutorial 4](tutorial-four-render.md). Appends **4 files** to `crates/render/`:

1. `crates/render/src/shaders/pick.wgsl`
2. `crates/render/src/pick.rs`
3. `crates/render/src/diagram.rs`
4. `crates/render/src/lib.rs`

### Compilable checkpoint slice (`Stage 05`)

`crates/render/src/lib.rs` now exports all five modules (`device`, `diagram`, `pick`, `scene_gpu`, `shaders`) without modifying any file written in Tutorial 4.

## Core code walkthrough

### `Rg32Uint` solid + curve pick shader (`crates/render/src/shaders/pick.wgsl:39:113`)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pick.wgsl:39:113"
```

`vs_mesh` writes `inst.entity_slot` (`0` = empty background, `>= 1` = `EntityId`) for solid faces while `vs_stroke` inflates thin curves to at least `4 px` half-width (`max(s.width_px, 4.0)`) so `1.4 px` wireframes and NURBS curves remain effortless to click.

## Build

### Step 1 · `crates/render/src/shaders/pick.wgsl`

Type `crates/render/src/shaders/pick.wgsl` with `vs_mesh`, `vs_stroke`, and `@location(0) vec2<u32>` fragment output.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pick.wgsl"
```

### Step 2 · `crates/render/src/pick.rs`

Type `crates/render/src/pick.rs` implementing `render_scene_rgba8`, `pick_id_at` (`256`-byte `COPY_BYTES_PER_ROW_ALIGNMENT`), and `encode_rgba_png`.

```rust
--8<-- "laika_viewer/crates/render/src/pick.rs"
```

### Step 3 · `crates/render/src/diagram.rs`

Type `crates/render/src/diagram.rs` to rasterize crisp 3-card Wood-style technical diagrams directly to PNG using `ThemeTokens` and `NotoSans`.

```rust
--8<-- "laika_viewer/crates/render/src/diagram.rs"
```

### Step 4 · `crates/render/src/lib.rs`

Update `crates/render/src/lib.rs` to export `pick` and `diagram` alongside `device`, `scene_gpu`, and `shaders`.

```rust
--8<-- "laika_viewer/crates/render/src/lib.rs"
```

## Run and observe

Verify both native `naga` tests and `wasm32` compilation for the completed `laika-viewer-render` crate:

```sh
cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-render
cargo check -p laika-viewer-render --target wasm32-unknown-unknown
```

## Predict and try

Predict why `padded_bpr = (w * 4).div_ceil(256) * 256` is required before `copy_texture_to_buffer` in `pick.rs`. WebGPU enforces `wgpu::COPY_BYTES_PER_ROW_ALIGNMENT == 256`: a `19 px` `Rg32Uint` pick window is `19 * 8 = 152` bytes wide, so passing `152` without rounding up to `256` triggers a WebGPU validation error.

## Question and answer

**Why does `pick.rs` search a `19×19 px` window by squared pixel distance (`dx^2 + dy^2`) instead of reading a single `1×1` pixel under the cursor?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Consider clicking a `1.4 px` polyline or NURBS circle on a high-DPI trackpad: even a `2 px` hand tremor misses an exact `1×1` pixel center, whereas picking the nearest non-zero pixel inside a `9 px` radius snaps cleanly to thin geometry while preferring exact direct hits (`dist_sq == 0`) over nearby neighbours.

    **The answer:** A `19×19` (`±9 px`) hardware-scissored `Rg32Uint` window costs only `19 * 256 = 4,864` bytes to map while giving CAD-grade aperture tolerance on thin curves and vertices, with Reverse-Z depth testing ensuring occluded back-side edges never beat visible foreground faces.

## Validation

Verified via `cargo clippy -p laika-viewer-render -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-render`, `cargo check -p laika-viewer-render --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 05`).

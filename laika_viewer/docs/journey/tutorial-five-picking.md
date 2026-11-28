# Tutorial 5 · Cropped Rg32Uint GPU picking, PNG snapshots and Wood diagrams

## Goal

Complete `L1` `laika-viewer-render` (`pick.wgsl`, `snapshot.rs`, `pick.rs`, `canvas.rs`, `diagram.rs`, and `lib.rs`) with a cropped `19×19 px` `Rg32Uint` GPU ID pick pass, headless `RGBA8` PNG snapshot rendering, and a pure-Rust Wood-style technical sheet rasterizer—rendering your **first live headless GPU PNG**!

![X-Ray Fresnel translucency revealing the internal cylindrical bore of a perforated BRep block, cone core, and torus ring](../screenshots/tutorials/t05.png)

## How it works

Reading back a full `4K` ID texture on hover would stall PCIe/UMA bandwidth. Instead, `pick_id_at` sets a `19×19 px` hardware scissor rectangle around `(cursor_x, cursor_y)`, renders `(entity_slot, sub_id)` into an `Rg32Uint` target with Reverse-Z `Depth32Float` and section-plane discard parity, copies only that `256 B`-row-aligned `19×19` tile (`4,864` bytes) to a staging buffer, and returns the closest non-zero `EntityId` to the cursor center. Alongside `snapshot.rs` (`render_scene_rgba8` + `encode_rgba_png`), `canvas.rs` and `diagram.rs` rasterize anti-aliased Wood-style 3-panel technical diagrams (`NurbsAndBrepPatch`, `CroppedPickWindow`, `McpJsonRpcSchema`, ...) using `ab_glyph` and `ThemeTokens` in `100%` pure Rust.

![Cropped 19x19 Rg32Uint GPU pick window, offscreen RGBA8 PNG readback, and pure-Rust technical sheet renderer](../screenshots/tutorials/explain-05-picking.png)

## Prerequisites and owned files

Requires [Tutorial 4](tutorial-four-render.md). Completes `crates/render/` with **6 files**:

1. `crates/render/src/shaders/pick.wgsl`
2. `crates/render/src/snapshot.rs`
3. `crates/render/src/pick.rs`
4. `crates/render/src/canvas.rs`
5. `crates/render/src/diagram.rs`
6. `crates/render/src/lib.rs`

### Compilable checkpoint slice (`Stage 05`)

No root `Cargo.toml` changes are needed—`crates/render/src/lib.rs` (Step 6) now exports all seven `crates/render` modules (`canvas`, `device`, `diagram`, `pick`, `pipelines`, `scene_gpu`, `shaders`, `snapshot`).

## Core code walkthrough

### `Rg32Uint` solid + curve pick shader with section parity (`crates/render/src/shaders/pick.wgsl:39:122`)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pick.wgsl:39:122"
```

`vs_mesh` writes `(inst.entity_slot, 0u)` for solid faces while `vs_stroke` inflates thin curves to at least `4 px` half-width (`max(s.width_px, 4.0)`) so `1.4 px` NURBS curves remain effortless to click. `fs_pick` applies the exact same section-plane `discard` as `mesh.wgsl`, ensuring sliced-away geometry never intercepts clicks!

## Build

### Step 1 · `crates/render/src/shaders/pick.wgsl`

- **What you're building:** Integer ID shader (`vs_mesh`, `vs_stroke`, `fs_pick`) outputting `@location(0) vec2<u32>(entity_slot, sub_id)` into `Rg32Uint`.
- **Key invariant:** Integer `@location` varyings in WGSL **must** carry `@interpolate(flat)`—WebGPU forbids perspective interpolation on `u32` attributes.
- **Watch out for:** Keep `bias_reverse_z` in `vs_stroke` so topological BRep edges win `GreaterEqual` ties against their own parent faces when selecting in `Edge` mode.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pick.wgsl"
```

### Step 2 · `crates/render/src/snapshot.rs`

- **What you're building:** Offscreen `Rgba8Unorm` + `Depth32Float` renderer (`render_scene_rgba8`), synchronous staging-buffer mapper (`map_buffer_sync`), and `encode_rgba_png`.
- **Key invariant:** `padded_bpr = (w * 4).div_ceil(256) * 256` satisfies `wgpu::COPY_BYTES_PER_ROW_ALIGNMENT == 256` for arbitrary viewport widths, stripping row padding during CPU unpack.
- **Watch out for:** `encode_rgba_png` stays available on `wasm32`, while blocking `poll(wait_indefinitely)` helpers are cleanly gated to `#[cfg(not(target_arch = "wasm32"))]`.

```rust
--8<-- "laika_viewer/crates/render/src/snapshot.rs"
```

### Step 3 · `crates/render/src/pick.rs`

- **What you're building:** `PickHit` and `pick_id_at` (`19×19 px` scissored `Rg32Uint` pass) plus a headless visual & GPU pick unit test writing `target/tutorial-05-pick.png`!
- **Key invariant:** `copy_texture_to_buffer` sets `origin = (x0, y0, 0)` and `Extent3d = (win_w, win_h, 1)`, transferring `< 5 KB` instead of `33 MB` on a `2K` display.
- **Watch out for:** If `RenderDevice::open_headless()` finds no adapter on a bare container, the unit test prints `"no GPU adapter; skipped"` so CI stays explicit and green.

```rust
--8<-- "laika_viewer/crates/render/src/pick.rs"
```

### Step 4 · `crates/render/src/canvas.rs`

- **What you're building:** Pure-Rust anti-aliased `Canvas` and cell-local `Painter` (`ab_glyph` TrueType glyph outlines, subpixel lines, polylines, and `1 px` hairlines).
- **Key invariant:** Coverage blending composites over opaque `#ffffff` / `#f4f4f2` `ThemeTokens` grounds with deterministic integer rounding across Linux, macOS, and Windows.
- **Watch out for:** Apply horizontal kerning `scaled.kern(prev, gid)` between adjacent glyphs so technical formulas (`z_ndc = z_near / (-z_cam)`) read cleanly.

```rust
--8<-- "laika_viewer/crates/render/src/canvas.rs"
```

### Step 5 · `crates/render/src/diagram.rs`

- **What you're building:** `DiagramCard`, `DiagramVisual` (`14` specialized CAD/GPU diagrams including `NurbsAndBrepPatch` and `McpJsonRpcSchema`), `TechnicalSheet`, and `render_technical_sheet_png`.
- **Key invariant:** Fixed `1440 × 560` card geometry (`3 × 438 px` columns + `24 px` gutters) guarantees zero text/border overlap across all `12` course architecture sheets.
- **Watch out for:** Style every background, rule, badge, and accent exclusively from `tokens: &ThemeTokens`.

```rust
--8<-- "laika_viewer/crates/render/src/diagram.rs"
```

### Step 6 · `crates/render/src/lib.rs`

- **What you're building:** Final `crates/render/src/lib.rs` exporting all passes, offscreen snapshots, `Rg32Uint` picking, and Wood-style diagram rendering.
- **Key invariant:** Native-only synchronous readback functions (`pick_id_at`, `render_scene_rgba8`) carry `#[cfg(not(target_arch = "wasm32"))]` while `SceneGpu`, `DisplayStyle`, and `FrameUniform` build everywhere.
- **Watch out for:** Replace the interim 4-module `Stage 04` `lib.rs` stub with this complete file.

```rust
--8<-- "laika_viewer/crates/render/src/lib.rs"
```

## Run and observe

Lint, compile for `wasm32`, and run the `laika-viewer-render` tests—which now **render a real `640×360` BRep viewport PNG and verify `Rg32Uint` GPU picking**:

```sh
cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-render -- --nocapture
cargo check -p laika-viewer-render --target wasm32-unknown-unknown
ls -lh target/tutorial-05-pick.png
```

Open `target/tutorial-05-pick.png` in any image viewer to inspect your newly built Reverse-Z Studio + Ribbon + Grid pipeline rendering a `220×220×220 mm` `laika_rs::BRep` solid, while `pick_id_at` confirms `Some(EntityId(7))` at `(320, 180)` and `None` at `(8, 8)`!

## Predict and try

In `pick.rs`'s `offscreen_render_and_cropped_rg32uint_pick_identify_brep_and_write_png` test, predict what `pick_id_at(&rd, &gpu, 640, 360, 320, 180)` returns if you pass `Some([0.0, 0.0, -1.0, -200.0])` (a horizontal section plane below the entire `[-110, +110] mm` box) into `gpu.prepare_frame`:

```sh
cargo xtest -p laika-viewer-render -- offscreen_render_and_cropped --nocapture
```

Because `pick.wgsl` evaluates `dot(frame.section_plane.xyz, world_rel) + frame.section_plane.w < 0.0` and executes `discard`, every pixel of the clipped box vanishes from `Rg32Uint` and `pick_id_at` returns `None`! Try toggling `DisplayStyle::Arctic` in that test and re-opening `target/tutorial-05-pick.png` to see your Arctic clay dome shader in action.

## Question and answer

**Why does `pick.rs` search a `19×19 px` window by squared pixel distance (`dx^2 + dy^2`) instead of reading a single `1×1` pixel under the cursor?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Consider clicking a `1.4 px` polyline or NURBS circle on a high-DPI trackpad: even a `2 px` hand tremor misses an exact `1×1` pixel center, whereas picking the nearest non-zero pixel inside a `9 px` radius snaps cleanly to thin geometry while preferring exact direct hits (`dist_sq == 0`) over nearby neighbours.

    **The answer:** A `19×19` (`±9 px`) hardware-scissored `Rg32Uint` window costs only `19 * 256 = 4,864` bytes to map while giving CAD-grade aperture tolerance on thin curves and vertices, with Reverse-Z depth testing ensuring occluded back-side edges never beat visible foreground faces.

## Validation

Verified via `cargo clippy -p laika-viewer-render -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-render` (`2/2` passed + `target/tutorial-05-pick.png` verified), `cargo check -p laika-viewer-render --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 05`).

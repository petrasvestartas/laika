# Tutorial 5 · Cropped Rg32Uint GPU picking, PNG snapshots and Wood diagrams

## Goal

Complete `L1` `laika-viewer-render` (`pick.wgsl`, `snapshot.rs`, `pick.rs`, `pick_async.rs`, `canvas.rs`, `visuals.rs`, `diagram.rs`, and `lib.rs`—all **15 modules** of `crates/render`) with a cropped `19×19 px` `Rg32Uint` GPU ID pick pass across solids, curves, CAD points, and Potree `PointCloud` splats, headless `RGBA8` PNG snapshot rendering, and a pure-Rust Wood-style technical sheet rasterizer (`13` course architecture sheets across `16` `DiagramVisual` variants)—rendering your **first live headless GPU PNG**!

![X-Ray Fresnel translucency revealing the internal cylindrical bore of a perforated BRep block, cone core, and torus ring](../screenshots/tutorials/t05.png)

## How it works

Reading back a full `4K` ID texture on hover would stall PCIe/UMA bandwidth. Instead, `pick_id_at` (and cross-platform `AsyncPicker`) sets a `19×19 px` hardware scissor rectangle around `(cursor_x, cursor_y)`, renders `(entity_slot, sub_id)` into an `Rg32Uint` target with Reverse-Z `Depth32Float` and multi-plane section-clip discard parity, copies only that `256 B`-row-aligned `19×19` tile (`4,864` bytes) to a staging buffer, and decodes the closest non-zero `PickHit` (`EntityId` + face/edge/point `sub_id`) to the cursor center. Alongside `snapshot.rs` (`render_scene_with_options`, `render_scene_rgba8`, and `encode_rgba_png`), `canvas.rs`, `visuals.rs`, and `diagram.rs` rasterize anti-aliased Wood-style 3-panel technical diagrams (`NurbsAndBrepPatch`, `CroppedPickWindow`, `CPlaneGrid`, `PotreeOctreeEdl`, `McpJsonRpcSchema`, ...—all `16` `DiagramVisual` figures across the `13` course architecture sheets) using `ab_glyph` and `ThemeTokens` in `100%` pure Rust.

![Cropped 19x19 Rg32Uint GPU pick window, offscreen RGBA8 PNG readback, and pure-Rust technical sheet renderer](../screenshots/tutorials/explain-05-picking.png)

## Prerequisites and owned files

Requires [Tutorial 4](tutorial-four-render.md). Completes `crates/render/` with **8 files** (every file `<= 280` lines):

1. `crates/render/src/shaders/pick.wgsl`
2. `crates/render/src/snapshot.rs`
3. `crates/render/src/pick.rs`
4. `crates/render/src/pick_async.rs`
5. `crates/render/src/canvas.rs`
6. `crates/render/src/visuals.rs`
7. `crates/render/src/diagram.rs`
8. `crates/render/src/lib.rs`

### Append-only checkpoint slice (`Stage 05`)

No root `Cargo.toml` or `src/lib.rs` changes are needed—Step 7 expands `crates/render/src/lib.rs` from Stage 04's `9`-module stub to export all **`15` modules** of `crates/render`.

## Core code walkthrough

### `Rg32Uint` face, curve, CAD point & Potree splat pick shader (`crates/render/src/shaders/pick.wgsl:73:138`, `crates/render/src/shaders/pick.wgsl:150:230`)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pick.wgsl:73:138"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pick.wgsl:150:230"
```

Every primitive class in `pick.wgsl` shares the same `Rg32Uint` `(slot, sub_id)` attachment and `Depth32Float` Reverse-Z buffer while tailoring its screen footprint and `sub_id` payload:

- **Solids (`vs_mesh`) & Thin Curves (`vs_stroke`):** `vs_mesh` outputs `(inst.entity_slot, v.vert_id / 3u)` for triangle/face sub-selection, whereas `vs_stroke` inflates thin curves to at least `4 px` half-width (`max(s.width_px, 4.0)`), biases `clip.z` forward in Reverse-Z so topological BRep edges win ties against parent faces, and sets `EDGE_SUB_TAG` (`s.sub_id | 0x80000000u`) so `decode_pick_window` can filter `PickFilter::{Any, Faces, Edges}` from a single pass.
- **Potree `PointCloud` Splats vs Standalone CAD `Point`s (`vs_point` + `fs_pick`):** When `d.radius_px < 0.0` (`PointCloud` splat), `vs_point` computes the **exact same** pixel-snapped Potree world-spaced disc radius `rad = clamp(world_r * proj_y * (0.5 * vp.y) / max(c.w, 1.0e-5), r_min, 8.0)`, integer pixel bounds `[px_i - ir, px_i + ir + 1]`, `corner_rr = 2.0 * f32(ir * ir) - 0.001`, and **exact unbiased `ndc.z`** as `point.wgsl`—ensuring pixel-for-pixel occlusion parity between what you see and what you click, while returning `(entity_slot, d.sub_id)` where `d.sub_id` is the cloud's **`original_point_id`** even under Potree octree LOD decimation! Conversely, standalone CAD `Point`s (`d.radius_px >= 0.0`) expand to at least a **`4.5 px` circular pick tolerance** (`rad = max(d.radius_px * max(frame.view_flags.w, 0.25), 4.5)`, `length(in.uv) <= 1.0` in `fs_pick`). Finally, `is_clipped` discards any pixel sliced away by active `clip_planes` (`<= 6`).

### Headless Arctic floor-shadow & cropped `Rg32Uint` pick verification (`crates/render/src/snapshot.rs:214:268`)

```rust
--8<-- "laika_viewer/crates/render/src/snapshot.rs:214:268"
```

`offscreen_render_arctic_shadows_and_cropped_rg32uint_pick_verify_png` places a `220×220×220 mm` `BRep` box at `world_translations_mm = [[0.0, 0.0, 110.0]]` so its world Z-span `[0, +220] mm` rests flush on the `Z = 0` `CPlane` floor, renders `DisplayStyle::Arctic` into `target/tutorial-05-pick.png`, verifies quantitatively that `SsaoPass`'s 3D floor contact shadow darkens `(320, 280)` beneath the box relative to the unoccluded `(12, 12)` Arctic background, and asserts `pick_id_at` resolves `Some(EntityId(7))` at `(320, 180)` and `None` at `(8, 8)`.

## Build

### Step 1 · `crates/render/src/shaders/pick.wgsl`

- **What you're building:** Integer ID shader (`vs_mesh`, `vs_stroke`, `vs_point`, `fs_pick`) outputting `@location(0) vec2<u32>(entity_slot, sub_id)` into `Rg32Uint`.
- **Key invariant:** Integer `@location` varyings in WGSL **must** carry `@interpolate(flat)`—WebGPU forbids perspective interpolation on `u32` and `i32` attributes.
- **Watch out for:** Keep `z_biased` on `vs_stroke` (`EDGE_SUB_TAG = 0x80000000u`) and standalone CAD `Point`s (`>= 4.5 px`), while keeping exact unbiased `ndc.z` on `PointCloud` splats (`d.radius_px < 0.0`) so dense scans self-occlude identically to `point.wgsl`.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pick.wgsl"
```

### Step 2 · `crates/render/src/snapshot.rs`

- **What you're building:** Offscreen `Rgba8Unorm` + `Depth32Float` renderer (`render_scene_with_options`, `render_scene_rgba8_ao`, `render_scene_rgba8`), `encode_rgba_png`, and the `offscreen_render_arctic_shadows_and_cropped_rg32uint_pick_verify_png` integration test writing `target/tutorial-05-pick.png`!
- **Key invariant:** `padded_bpr = (w * 4).div_ceil(256) * 256` satisfies `wgpu::COPY_BYTES_PER_ROW_ALIGNMENT == 256` for arbitrary viewport widths, stripping row padding during CPU unpack.
- **Watch out for:** `encode_rgba_png` stays available on `wasm32`, while blocking `poll(wait_indefinitely)` helpers are cleanly gated to `#[cfg(not(target_arch = "wasm32"))]`.

```rust
--8<-- "laika_viewer/crates/render/src/snapshot.rs"
```

### Step 3 · `crates/render/src/pick.rs`

- **What you're building:** `PICK_WGSL`, `PickFilter`, `PickWindow`, `PickHit`, `pick_id_at` (`19×19 px` scissored `Rg32Uint` pass across `mesh`, `stroke`, and `point` pipelines), `decode_pick_window`, and `map_buffer_sync`.
- **Key invariant:** `copy_texture_to_buffer` sets `origin = (x0, y0, 0)` and `Extent3d = (win.w, win.h, 1)`, transferring `< 5 KB` instead of `33 MB` on a `2K` display.
- **Watch out for:** Clear `Rg32Uint` to `wgpu::Color::TRANSPARENT` (`(0, 0)`) so `EntityId::from_pick_slot(0) == None` cleanly rejects background pixels.

```rust
--8<-- "laika_viewer/crates/render/src/pick.rs"
```

### Step 4 · `crates/render/src/canvas.rs`

- **What you're building:** Pure-Rust anti-aliased `Canvas` and cell-local `Painter` (`ab_glyph` TrueType glyph outlines, subpixel lines, `0.60`-aspect anti-aliased vector arrowheads via `draw_arrow`, polylines, and `1 px` hairlines).
- **Key invariant:** `draw_arrow` trims the line shaft ahead of the triangular tip so rectangular caps never poke past sharp vector arrowheads across all `13` course architecture sheets.
- **Watch out for:** Apply horizontal kerning `scaled.kern(prev, gid)` between adjacent glyphs so technical formulas (`z_ndc = z_near / (-z_cam)`) read cleanly.

```rust
--8<-- "laika_viewer/crates/render/src/canvas.rs"
```

### Step 5 · `crates/render/src/visuals.rs`

- **What you're building:** Geometric vector figure renderer (`draw_visual`) for all **`16` `DiagramVisual` technical cards** (`NurbsAndBrepPatch`, `ReverseZFrustum`, `CroppedPickWindow`, `McpJsonRpcSchema`, `CPlaneGrid`, `PotreeOctreeEdl`, ...).
- **Key invariant:** Every vector stroke, frame, directional arrow (`p.arrow`), and formula callout uses `ThemeTokens` colours (`accent_primary`, `selection_gold`, `hover_cyan`, `ink_primary`).
- **Watch out for:** Draw the subtle `24 px` drafting grid first so vector geometry and labels sit crisply above it.

```rust
--8<-- "laika_viewer/crates/render/src/visuals.rs"
```

### Step 6 · `crates/render/src/diagram.rs`

- **What you're building:** `DiagramCard`, `DiagramVisual` (`16` variants), `TechnicalSheet`, and `render_technical_sheet_png` (`1440 × 560` 3-column sheet layout).
- **Key invariant:** Fixed `3 × 438 px` card columns + `24 px` gutters guarantee zero text/border overlap across all **`13` course architecture sheets**.
- **Watch out for:** Return `Error::io` if `FontRef::try_from_slice` receives invalid font bytes rather than panicking.

```rust
--8<-- "laika_viewer/crates/render/src/diagram.rs"
```

### Step 7 · `crates/render/src/lib.rs`

- **What you're building:** Final `15`-module `crates/render/src/lib.rs` exporting all studio passes, `SectionPass`, `SsaoPass`, `ScenePacket`, offscreen snapshots, `Rg32Uint` synchronous + async picking, and Wood-style diagram rendering.
- **Key invariant:** Native-only synchronous readback functions (`pick_id_at`, `render_scene_rgba8`, `render_scene_with_options`) carry `#[cfg(not(target_arch = "wasm32"))]` while `AsyncPicker`, `SceneGpu`, `DisplayStyle`, `RenderOptions`, and `FrameUniform` build everywhere.
- **Watch out for:** Replace the interim `9`-module `Stage 04` `lib.rs` stub with this complete `15`-module file.

```rust
--8<-- "laika_viewer/crates/render/src/lib.rs"
```

### Step 8 · `crates/render/src/pick_async.rs`

- **What you're building:** Cross-platform `AsyncPicker` (`PickFilter::{Any, Faces, Edges}`, `PickKind::{Hover, Click}`, `has_pending()`, non-blocking `map_async` state machine, and `naga` + window-decode unit test) sharing the exact `19×19 px` `Rg32Uint` scissor pass across native desktop and browser WebGPU (`wasm32`).
- **Key invariant:** `has_pending()` distinguishes unencoded click requests from in-flight buffer mappings (`is_busy()`), so idle viewports never submit redundant GPU passes while waiting for `map_async` to resolve!

```rust
--8<-- "laika_viewer/crates/render/src/pick_async.rs"
```

## Run and observe

Lint, compile for `wasm32`, and run all `4` `laika-viewer-render` tests—which **render a real `640×360` Arctic BRep + floor-shadow viewport PNG and verify `Rg32Uint` GPU picking**:

```sh
cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-render -- --nocapture
cargo check -p laika-viewer-render --target wasm32-unknown-unknown
ls -lh target/tutorial-05-pick.png
```

Open `target/tutorial-05-pick.png` in any image viewer to inspect your Reverse-Z `Arctic` + `SsaoPass` + `Ribbon` pipeline rendering a `220×220×220 mm` `laika_rs::BRep` solid resting on `Z = 0` (`world_translations_mm = [0, 0, 110]`, Z-span `[0, +220] mm`) with soft 3D `CPlane` floor contact shadows, while `pick_id_at` confirms `Some(EntityId(7))` at `(320, 180)` and `None` at `(8, 8)`!

## Predict and try

Run the headless snapshot + GPU pick test directly by its filter name (`snapshot.rs:217`):

```sh
cargo xtest -p laika-viewer-render -- offscreen_render_arctic_shadows --nocapture
```

Now predict what `pick_id_at(&rd, &gpu, 640, 360, 320, 180)` returns in `offscreen_render_arctic_shadows_and_cropped_rg32uint_pick_verify_png` if you pass `Some([0.0, 0.0, 1.0, -250.0])` (a horizontal clip plane keeping only `Z >= 250 mm`, above the entire `[0, +220] mm` box) into `gpu.prepare_frame`:

- Because `pick.wgsl` evaluates `is_clipped` (`dot(pl.xyz, w) + pl.w - slack < 0.0` against `frame.clip_planes[0]`) and executes `discard`, every pixel of the sliced-away `[0, +220] mm` box vanishes from `Rg32Uint` and `pick_id_at` returns `None`!
- Next, try switching `DisplayStyle::Arctic` to `DisplayStyle::ShadedEdges` (the flat unlit CAD default, `lighting == false`, `uses_post_pass() == false`) in `render_scene_rgba8` (commenting out the floor-shadow darkness assertion on line `258`) and re-open `target/tutorial-05-pick.png` to compare pure flat unlit `[0.84, 0.72, 0.56]` CAD faces + crisp black BRep edges against sculpted `Arctic` chalk + `Z = 0` contact shadows!

## Question and answer

**Why does `pick.rs` search a `19×19 px` window by squared pixel distance (`dx^2 + dy^2`) instead of reading a single `1×1` pixel under the cursor?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Consider clicking a `1.4 px` polyline, NURBS circle, or sparse `PointCloud` splat on a high-DPI trackpad: even a `2 px` hand tremor misses an exact `1×1` pixel center, whereas picking the nearest non-zero pixel inside a `9 px` radius snaps cleanly to thin geometry while preferring exact direct hits (`dist_sq == 0`) over nearby neighbours.

    **The answer:** A `19×19` (`±9 px`) hardware-scissored `Rg32Uint` window costs only `19 * 256 = 4,864` bytes to map while giving CAD-grade aperture tolerance on thin curves, vertices, and point clouds, with Reverse-Z depth testing ensuring occluded back-side edges never beat visible foreground faces.

## Validation

Verified via `cargo clippy -p laika-viewer-render -- -D warnings` (`0` warnings), `cargo xtest -p laika-viewer-render` (`4/4` passed + `target/tutorial-05-pick.png` verified), `cargo check -p laika-viewer-render --target wasm32-unknown-unknown`, and `laika-viewer-cli verify-stages` (`Stage 05`).

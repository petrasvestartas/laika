# Tutorial 5 · Scissored Rg32Uint GPU picking, async readback, offscreen PNG snapshots and vector technical sheets

## Goal

Complete all `18` modules (`31` files) of `laika-viewer-render` with a cropped `19×19` (`4.3 KB`) sub-frustum `Rg32Uint` GPU picker across meshes, paged strokes/points, and GPU-subdivided NURBS (`nurbs_pick.wgsl`), non-blocking `AsyncPicker` readback, 6-pass headless `RGBA8` PNG snapshots (`target/tutorial-05-pick.png`), and CPU vector technical sheets.

![Studio viewport with a Wood-green perforated BRep block, axial cone core, and torus ring](../screenshots/tutorials/t05.png)

## How it works

`laika-viewer-render` resolves exact `(entity_slot, sub_id)` hits without allocating full-viewport ID textures (`99.5 MB` at `3840 × 2160` 4K) by combining a `19×19` sub-frustum clip-space matrix (`crop_clip`), `256`-byte row-aligned staging copies, and offscreen `RGBA8` composition:

- **Cropped `19×19` sub-frustum `Rg32Uint` tile (`pick_pipes.rs`, `pick.wgsl`, `nurbs_pick.wgsl`, `pick.rs`):** `PickWindow::around` clamps a `±9 px` cursor box `[x0, y0, w, h]`, `PickPipelines::write_crop` uploads `pick_crop`, and `crop_clip` shears and scales homogeneous clip coordinates directly into a fixed `19×19` (`361`-texel) `Rg32Uint` (`2,888 B`) + `Depth32Float` (`1,444 B`) tile (`4,332 B ≈ 4.3 KB` total VRAM, `0` resize reallocations) with identical subpixel accuracy across meshes, paged strokes, `TriangleStrip` points, and GPU NURBS surfaces/curves.
- **Synchronous vs non-blocking readback (`pick.rs`, `pick_async.rs`):** `decode_pick_window` resolves the closest hit inside a circular `R = 9 px` disk with `(distance_px_sq, !is_edge)` tie-breaking across `19 × 256 = 4,864 B`; native tests call blocking `pick_id_at`, while desktop `eframe` and `wasm32` browsers drive `AsyncPicker` via `encode_if_pending` → `queue.submit` → `begin_map_after_submit` → `poll_harvest`.
- **Headless 6-pass PNGs & CPU vector sheets (`snapshot.rs`, `canvas.rs`, `visuals.rs`, `diagram.rs`):** `render_scene_with_options` executes all six [Tutorial 4](tutorial-four-render.md) passes offscreen and strips `256 B` row padding into `encode_rgba_png`, while `Canvas` rasterizes `1440 × 560` technical sheets and `1280 × 720` split equilibrium slides without a GPU.

![19×19 cropped sub-frustum Rg32Uint GPU picker, R = 9 px tie-break, and 4,864 B row-aligned staging buffer](../screenshots/tutorials/explain-05-cropped-pick-frustum.png)

## Prerequisites and owned files

Requires [Tutorial 4](tutorial-four-render.md). This chapter adds the remaining **10 files** in `crates/render/`:

1. `crates/render/src/shaders/pick.wgsl`
2. `crates/render/src/shaders/nurbs_pick.wgsl`
3. `crates/render/src/pick_pipes.rs`
4. `crates/render/src/pick.rs`
5. `crates/render/src/pick_async.rs`
6. `crates/render/src/snapshot.rs`
7. `crates/render/src/canvas.rs`
8. `crates/render/src/visuals.rs`
9. `crates/render/src/diagram.rs`
10. `crates/render/src/lib.rs`

### Append-only checkpoint slice (`Stage 05`)

Root `Cargo.toml` and `src/lib.rs` are unchanged from [Tutorial 4](tutorial-four-render.md); Step 10 replaces the interim Stage 04 `crates/render/src/lib.rs` stub with the full `18`-module crate root.

## Core code walkthrough

### Cropped sub-frustum `crop_clip`, culling masks & GPU NURBS picking (`crates/render/src/shaders/pick.wgsl:40:100`, `114:240`, `crates/render/src/shaders/nurbs_pick.wgsl:87:155`, `168:216`)

![Reverse-Z stroke depth forward bias, back-edge occlusion, and instance culling masks in pick.wgsl](../screenshots/tutorials/explain-05-pick-depth-bias.png)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pick.wgsl:40:100"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pick.wgsl:114:240"
```

- **Sub-frustum shear-scale (`crop_clip`):** Given full viewport `vp = (vw, vh)` and `pick_crop = [x0, y0, w, h]`, mapping full-viewport pixel `(x_full, y_full)` onto local tile `[0, w] × [0, h]` (`set_viewport(0, 0, w, h)`) multiplies homogeneous `c = (c.x, c.y, c.z, c.w)` into `cx = (vp.x / w) · c.x + ((vp.x - 2 · x0 - w) / w) · c.w` and `cy = (vp.y / h) · c.y + ((2 · y0 + h - vp.y) / h) · c.w`, shrinking 4K pick targets from `3840 × 2160 × 12 B = 99.5 MB` to `19 × 19 × 12 B = 4,332 B` (`4.3 KB`).
- **Culling masks (`44u` vs `4u`), `CLIP_SLACK` & `z_biased`:** `vs_mesh` culls `(flags & 44u) != 0u` (`HIDDEN | WIREFRAME_ONLY | CLIPPING_PLANE`), whereas `vs_stroke` and `vs_point` (`0..4` `TriangleStrip`) cull only `4u`; `vs_stroke` inflates strokes to `max(width_px, 4.0) * dpr`, tags `EDGE_SUB_TAG = 0x8000_0000`, and biases Reverse-Z depth forward (`* 1.0008` persp, `+ 6e-5` ortho), while `fs_pick` shifts local fragment `in.clip_pos.xy + pick_crop.xy` back to full-viewport coordinates for integer Potree splat disk tests.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/nurbs_pick.wgsl:87:155"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/nurbs_pick.wgsl:168:216"
```

- **Shader-subdivided NURBS picking (`nurbs_pick.wgsl`):** `vs_pick_surf` and `vs_pick_curve` binary-search `nurbs_surfaces` (`prefix_quads`) and `nurbs_curves` (`prefix_segs`), evaluate rational `cox_basis` (`order ≤ 8`), extrude `vs_pick_curve` with `z_b` and `EDGE_SUB_TAG`, pass positions through `crop_clip`, and enforce 6-plane `CLIP_SLACK` discard in `fs_pick`.

### `PickPipelines`, border-clamped `PickWindow` & Euclidean tie-break (`crates/render/src/pick_pipes.rs:9:76`, `crates/render/src/pick.rs:40:56`, `67:179`)

```rust
--8<-- "laika_viewer/crates/render/src/pick_pipes.rs:9:76"
```

```rust
--8<-- "laika_viewer/crates/render/src/pick.rs:40:56"
```

```rust
--8<-- "laika_viewer/crates/render/src/pick.rs:67:179"
```

- **Unified 5-pipeline pass (`encode_pick_pass`):** Rasterizes `pipes.mesh` and `pipes.nurbs_surf` even under `PickFilter::Edges` so solid faces populate `Depth32Float` inside `0..win.w × 0..win.h` and occlude rear edges (`GreaterEqual`), draws paged `stroke_chunks` (`0..6`), `marker_chunks` (`0..4` `TriangleStrip`), and `nurbs_curve` (`0..6`), and copies `win.w × win.h` from `Origin3d::ZERO` with `PICK_ROW_BYTES = 256` (`≤ 4,864 B`).
- **Circular `R = 9 px` tie-break (`decode_pick_window`):** Skips background `slot == 0` and filtered primitives, requires `distance_px_sq ≤ 81`, and orders candidates by `(distance_px_sq, !is_edge)` so closer pixels win first and equal-distance ties select edges.

### Generation-guarded `AsyncPicker` on native & `wasm32` (`crates/render/src/pick_async.rs:99:226`)

```rust
--8<-- "laika_viewer/crates/render/src/pick_async.rs:99:226"
```

- **Zero-reallocation tile & submit-then-map lifecycle:** `AsyncPicker::new` allocates one permanent `19×19` `id_tex` + `depth_tex` (`4.3 KB`) and `4,864 B` `readback` buffer; `encode_if_pending` writes `pick_crop` and records `encode_pick_pass`, `begin_map_after_submit` starts `map_async` after `queue.submit`, and `poll_harvest` drops stale `Hover` results whose `inf.generation != self.generation`.

### 6-pass offscreen snapshots, `256 B` scanline unpack & `tri_sdf` arrows (`crates/render/src/snapshot.rs:65:175`, `213:267`, `crates/render/src/canvas.rs:54:99`, `135:152`)

![Signed-distance triangle arrowhead rasterization (tri_sdf) and 256-byte padded RGBA8 scanline unpack](../screenshots/tutorials/explain-05-arrow-sdf.png)

```rust
--8<-- "laika_viewer/crates/render/src/snapshot.rs:65:175"
```

```rust
--8<-- "laika_viewer/crates/render/src/snapshot.rs:213:267"
```

`render_scene_with_options` executes all six render stages into offscreen `Rgba8Unorm` and `Depth32Float` attachments, aligns readback stride to `padded_bpr = (w * 4).div_ceil(256) * 256`, and strips row padding before `encode_rgba_png`. `offscreen_render_arctic_shadows_and_cropped_rg32uint_pick_verify_png` renders a `[0, 0, 110]` `BRep` box in `DisplayStyle::Arctic` to `target/tutorial-05-pick.png`, verifies floor contact shadow darkening at `(320, 280)` vs `(12, 12)`, and asserts `pick_id_at` returns `Some(EntityId(7))` at `(320, 180)` and `None` at `(8, 8)`.

```rust
--8<-- "laika_viewer/crates/render/src/canvas.rs:54:99"
```

```rust
--8<-- "laika_viewer/crates/render/src/canvas.rs:135:152"
```

`Canvas::draw_line` rasterizes `0.5 px`-stepped capsule strokes, while `draw_arrow` tucks the shaft `1 px` into a `0.60`-aspect head shaded via `tri_sdf` (`clamp(0.5 - d, 0.0, 1.0)`).

## Build

### Step 1 · `crates/render/src/shaders/pick.wgsl`

Implements `crop_clip`, `vs_mesh`, `vs_stroke`, `4`-vertex `vs_point`, and `fs_pick`, emitting flat `Rg32Uint` `(slot, sub_id)` pairs into the cropped `19×19` tile.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pick.wgsl"
```

### Step 2 · `crates/render/src/shaders/nurbs_pick.wgsl`

Implements `vs_pick_surf`, `vs_pick_curve`, and `fs_pick` so GPU-subdivided `NurbsSurface` quads and `NurbsCurve` spans pick inside the same `19×19` sub-frustum tile.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/nurbs_pick.wgsl"
```

### Step 3 · `crates/render/src/pick_pipes.rs`

Builds `PickPipelines` (`mesh`, `stroke`, `TriangleStrip` `point`, `nurbs_surf`, `nurbs_curve`) and uploads the `16 B` `pick_crop` `[x0, y0, w, h]` uniform.

```rust
--8<-- "laika_viewer/crates/render/src/pick_pipes.rs"
```

### Step 4 · `crates/render/src/pick.rs`

Defines `PickFilter`, border-clamped `PickWindow`, cropped `encode_pick_pass`, circular `R = 9 px` `decode_pick_window`, and native blocking `pick_id_at`.

```rust
--8<-- "laika_viewer/crates/render/src/pick.rs"
```

### Step 5 · `crates/render/src/pick_async.rs`

Implements non-blocking `AsyncPicker` over a fixed `19×19` (`4.3 KB`) tile + `4,864 B` staging buffer and tests `naga` parsing (`pick.wgsl` + `nurbs_pick.wgsl`), corner clamping, and filter decoding.

```rust
--8<-- "laika_viewer/crates/render/src/pick_async.rs"
```

### Step 6 · `crates/render/src/snapshot.rs`

Runs the 6-stage render graph offscreen, unpacks `256 B`-aligned `RGBA8` rows into PNG bytes, and tests `Arctic` shadows and `19×19` `Rg32Uint` picking.

```rust
--8<-- "laika_viewer/crates/render/src/snapshot.rs"
```

### Step 7 · `crates/render/src/canvas.rs`

Implements the CPU `RGBA8` `Canvas` with capsule lines, `tri_sdf` arrowheads, kerned `ab_glyph` text, and cell-local `Painter` helpers.

```rust
--8<-- "laika_viewer/crates/render/src/canvas.rs"
```

### Step 8 · `crates/render/src/visuals.rs`

Draws the `24 px` drafting grid and all `16` `ThemeTokens`-styled `DiagramVisual` vector figures inside technical sheet cards.

```rust
--8<-- "laika_viewer/crates/render/src/visuals.rs"
```

### Step 9 · `crates/render/src/diagram.rs`

Renders `1440 × 560` 3-card `TechnicalSheet` PNGs and `1280 × 720` split 3D/2D Force Density equilibrium slides.

```rust
--8<-- "laika_viewer/crates/render/src/diagram.rs"
```

### Step 10 · `crates/render/src/lib.rs`

Declares all `18` modules of `laika-viewer-render` and re-exports cross-platform GPU, `RowSpan`, picking, diagram, and `cfg`-gated native snapshot APIs.

```rust
--8<-- "laika_viewer/crates/render/src/lib.rs"
```

## Run and observe

Check Clippy lints, run all unit and headless GPU tests (writing `target/tutorial-05-pick.png`), and verify `wasm32` compilation:

```sh
cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-render -- --nocapture
cargo check -p laika-viewer-render --target wasm32-unknown-unknown
ls -lh target/tutorial-05-pick.png
```

Inspect `target/tutorial-05-pick.png` to verify `Arctic` GTAO creases, 3D floor contact shadows beneath the `[0, 0, 110]` `BRep` cube, and analytical `ribbon.wgsl` edges.

## Predict and try

Predict the outcomes of `crop_clip` Potree splat shifts and `(distance_px_sq, !is_edge)` tie-breaking, then run both targeted tests:

```sh
cargo xtest -p laika-viewer-render -- offscreen_render_arctic_shadows_and_cropped_rg32uint_pick_verify_png --nocapture
cargo xtest -p laika-viewer-render -- pick_wgsl_parses_and_decode_pick_window_resolves_object_edge_and_face_hits --nocapture
```

1. **Cropped Potree splat coordinates (`pick.wgsl:228`):** Because `set_viewport(0, 0, win.w, win.h)` gives `in.clip_pos.xy ∈ [0, win.w] × [0, win.h]`, adding `pick_crop.xy` (`[x0, y0]`) before `floor(...) - in.center` recovers exact full-viewport integer pixel indices.
2. **Lexicographic `(distance_px_sq, !is_edge)` tie-break (`pick_async.rs:258:267`):** Under `PickFilter::Any`, face `sub_id = 11` at `(9, 9)` (`(0, true)`) beats edge `5` at `(12, 9)` (`(9, false)`) on distance first; at equal squared distance `d² = 1`, `(1, false) < (1, true)` selects the edge.

## Question and answer

**Why transform clip coordinates with `crop_clip` into a `19×19` attachment instead of binding a full-viewport `Rg32Uint` texture with `set_scissor_rect(x0, y0, 19, 19)`?**

??? tip "Answer"
    A scissored full-viewport `Rg32Uint` (`8 B/px`) + `Depth32Float` (`4 B/px`) pair still allocates `99.5 MB` at `3840 × 2160` (`4K`) and reallocates on every window resize. `crop_clip` maps `[x0, x0 + w] × [y0, y0 + h]` onto `[-c.w, +c.w]²` with identical floating-point rasterization while keeping total pick VRAM at `4,332 B` (`4.3 KB`) forever.

## Validation

Confirm zero warnings from `cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, four passing shader, gizmo, decode, and `Arctic` PNG + `Rg32Uint` pick tests from `cargo xtest -p laika-viewer-render`, clean `wasm32-unknown-unknown` compilation, and `Stage 05` verification via `laika-viewer-cli verify-stages`.

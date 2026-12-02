# Tutorial 5 · Scissored Rg32Uint GPU picking, async readback, offscreen PNG snapshots and vector technical sheets

## Goal

Complete all `16` modules of `laika-viewer-render` with a hardware-scissored `19×19` `Rg32Uint` GPU picker, non-blocking native and `wasm32` `AsyncPicker` readback, 6-pass headless `RGBA8` PNG snapshots (`target/tutorial-05-pick.png`), and CPU vector technical sheets.

![Arctic GTAO viewport highlighting a GPU-picked perforated BRep block in selection yellow alongside an axial cone core, encircling torus ring, and finite CPlane grid](../screenshots/tutorials/t05.png)

## How it works

`laika-viewer-render` matches visible `Depth32Float` geometry pixel-for-pixel without full-frame ID readbacks by combining hardware scissor clipping, `256`-byte row-aligned staging copies, and offscreen `RGBA8` composition:

- **Scissored `19×19` `Rg32Uint` pass (`pick.wgsl`, `pick.rs`):** `PickWindow::around` clamps a `±9 px` cursor box, `encode_pick_pass` sets `set_scissor_rect` on `Rg32Uint` + `Depth32Float` and copies at most `19 × 256 = 4,864 B`, and `decode_pick_window` resolves the closest hit inside a circular `R = 9 px` disk with `(distance_px_sq, !is_edge)` tie-breaking.
- **Synchronous vs non-blocking readback (`pick.rs`, `pick_async.rs`):** Headless native tests call blocking `pick_id_at`, while desktop `eframe` and `wasm32` browsers drive `AsyncPicker` across frames via `encode_if_pending` → `queue.submit` → `begin_map_after_submit` → `poll_harvest` guarded by a `generation` counter.
- **Headless 6-pass PNGs & CPU vector sheets (`snapshot.rs`, `canvas.rs`, `visuals.rs`, `diagram.rs`):** `render_scene_with_options` executes all six [Tutorial 4](tutorial-four-render.md) passes offscreen and strips `256 B` row padding into `encode_rgba_png`, while `Canvas` rasterizes `1440 × 560` technical sheets and `1280 × 720` split equilibrium slides without a GPU.

![19×19 hardware-scissored Rg32Uint pick window, Euclidean tie-break, and 256-byte row-aligned staging buffer](../screenshots/tutorials/explain-05-picking.png)

## Prerequisites and owned files

Requires [Tutorial 4](tutorial-four-render.md). This chapter adds the remaining **8 files** in `crates/render/`:

1. `crates/render/src/shaders/pick.wgsl`
2. `crates/render/src/pick.rs`
3. `crates/render/src/pick_async.rs`
4. `crates/render/src/snapshot.rs`
5. `crates/render/src/canvas.rs`
6. `crates/render/src/visuals.rs`
7. `crates/render/src/diagram.rs`
8. `crates/render/src/lib.rs`

### Append-only checkpoint slice (`Stage 05`)

Root `Cargo.toml` and `src/lib.rs` are unchanged from [Tutorial 4](tutorial-four-render.md); Step 8 replaces the Stage 04 `crates/render/src/lib.rs` stub with the full 16-module crate root.

## Core code walkthrough

### Culling masks, `CLIP_SLACK` parity, Reverse-Z `z_biased` strokes & point disks (`crates/render/src/shaders/pick.wgsl:39:230`)

![Reverse-Z stroke depth forward bias, back-edge occlusion, and instance culling masks in pick.wgsl](../screenshots/tutorials/explain-05-pick-depth-bias.png)

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pick.wgsl:39:230"
```

- **Flat integer varyings & asymmetric culling (`44u` vs `4u`):** Every integer field on `PickOut` carries `@interpolate(flat)`; `vs_mesh` culls `(inst.flags & 44u) != 0u` (`4 | 8 | 32`) so hidden, wireframe-only, and clipping-plane interiors never block clicks, whereas `vs_stroke` and `vs_point` cull only `(inst.flags & 4u) != 0u` so wireframe cages and `ClippingPlane` borders remain clickable.
- **Section-plane discard parity (`is_clipped`):** Evaluates `CLIP_SLACK = 7.62939453125e-6` (`2^-17`) across all `≤ 6` `frame.clip_planes` while exempting `(flags & 32u) != 0u`, discarding sliced-away walls in `fs_pick` so clicks pass into exposed interiors.
- **Inflated stroke quad & Reverse-Z `z_biased` (`vs_stroke`):** `vs_mesh` emits `(inst.entity_slot, v.vert_id / 3u)` (`triangle_id`), while `vs_stroke` inflates strokes to `pick_half_w = max(s.width_px, 4.0) * dpr`, tags `out.sub_id = s.sub_id | 0x80000000u` (`EDGE_SUB_TAG`), and biases depth forward via `min(clip.z * 1.0008, clip.w)` in perspective (`0.08%` closer) or `min(clip.z + 6.0e-5, 1.0)` in orthographic so front creases beat parent faces without back-edges punching through solids.
- **Dual `PickOut.rr` point coverage (`vs_point`, `fs_pick`):** Potree splats (`d.radius_px < 0.0`) reuse `point.wgsl`'s `proj_y` integer bounds `[px_i - ir, px_i + ir + 1]`, `corner_rr`, and unbiased `ndc.z` (`out.rr ≥ 0.0`, testing `dd.x² + dd.y² ≤ in.rr` and preserving `original_point_id`), while CAD `Point`s (`d.radius_px ≥ 0.0`) emit `max(..., 4.5) * dpr` quads with `z_biased` and `out.rr = -1.0` (`length(in.uv) ≤ 1.0`).

### Border-clamped `PickWindow`, filter occlusion & Euclidean tie-break (`crates/render/src/pick.rs:39:56`, `92:186`)

```rust
--8<-- "laika_viewer/crates/render/src/pick.rs:39:56"
```

```rust
--8<-- "laika_viewer/crates/render/src/pick.rs:92:186"
```

- **Saturating border clamp (`PickWindow::around`):** Clamps `[cx, cy]` into `[0..vw, 0..vh]` and shrinks `(w, h)` from `19×19` down to `10×10` at corners via `saturating_sub(9)`, guaranteeing `x0 + w ≤ vw` and `y0 + h ≤ vh` for `set_scissor_rect` and `copy_texture_to_buffer`.
- **Solid occlusion under `PickFilter::Edges` (`encode_pick_pass`):** Always rasterizes `pipes.mesh` first to populate `Depth32Float` inside the scissor box so rear-side edges fail `GreaterEqual`, then conditionally draws `pipes.stroke` (`filter != Faces`) and `pipes.point` (`filter == Any`), and copies `win.w × win.h` with `PICK_ROW_BYTES = 256` (`≤ 4,864 B`).
- **Circular `R = 9 px` aperture & tie-break (`decode_pick_window`):** Skips empty texels (`slot == 0`, `EntityId::from_pick_slot(0) == None`) and filtered primitives, requires `distance_px_sq ≤ 81`, and compares `(distance_px_sq, !is_edge)` lexicographically so closer pixels win first and equal-distance ties favor edges (`!is_edge == false`) before stripping `EDGE_SUB_TAG`.

### Generation-guarded `AsyncPicker` on native & `wasm32` (`crates/render/src/pick_async.rs:87:231`)

```rust
--8<-- "laika_viewer/crates/render/src/pick_async.rs:87:231"
```

- **Click priority (`request_click` vs `request_hover`):** `request_click` increments `self.generation` and overwrites `self.pending`, whereas `request_hover` returns `false` whenever `inflight.is_some()` or a `Click` is already queued.
- **Submit-then-map ordering (`encode_if_pending` → `begin_map_after_submit`):** WebGPU forbids `COPY_DST` writes into a mapped buffer, so `encode_if_pending` records the scissored pass and copy onto the frame `CommandEncoder` (`copied = true`), and `begin_map_after_submit` invokes `map_async(MapMode::Read, ...)` + `wake()` only after `queue.submit`.
- **Non-blocking harvest (`poll_harvest`):** Polls `PollType::Poll`, decodes the `4,864 B` slice via `decode_pick_window`, calls `readback.unmap()`, and drops stale `Hover` results whose `inf.generation != self.generation` while always delivering `Click` hits.

### 6-pass offscreen snapshots, `256 B` scanline unpack & `tri_sdf` arrows (`crates/render/src/snapshot.rs:65:175`, `213:267`, `crates/render/src/canvas.rs:54:99`, `135:152`)

![Signed-distance triangle arrowhead rasterization (tri_sdf) and 256-byte padded RGBA8 scanline unpack](../screenshots/tutorials/explain-05-arrow-sdf.png)

```rust
--8<-- "laika_viewer/crates/render/src/snapshot.rs:65:175"
```

```rust
--8<-- "laika_viewer/crates/render/src/snapshot.rs:213:267"
```

`render_scene_with_options` executes all six render stages into offscreen `Rgba8Unorm` and `Depth32Float` attachments, aligns readback stride to `padded_bpr = (w * 4).div_ceil(256) * 256` (`COPY_BYTES_PER_ROW_ALIGNMENT = 256`), and strips trailing row padding (`raw[start..start + w * 4]`) before `encode_rgba_png`. In `offscreen_render_arctic_shadows_and_cropped_rg32uint_pick_verify_png`, a `220 mm` `BRep` box at `[0, 0, 110]` rests flush on `Z = 0`, writes `target/tutorial-05-pick.png` in `DisplayStyle::Arctic`, asserts that floor shadow pixel `(320, 280)` is more than `10` levels darker than background `(12, 12)`, and verifies `pick_id_at` returns `Some(EntityId(7))` at `(320, 180)` and `None` at `(8, 8)`.

```rust
--8<-- "laika_viewer/crates/render/src/canvas.rs:54:99"
```

```rust
--8<-- "laika_viewer/crates/render/src/canvas.rs:135:152"
```

`Canvas::draw_line` steps along `(x0, y0) → (x1, y1)` at `0.5 px` intervals with capsule coverage `1 - clamp(hypot - r + 0.5, 0, 1)`, while `draw_arrow` tucks the shaft `1 px` inside a `0.60`-aspect head (`head = clamp(6 * width, 11.0, 0.55 * len)`, `half = 0.30 * head`). `tri_sdf` projects pixel center `(px + 0.5, py + 0.5)` onto all three triangle edges and signs Euclidean distance `best_d2.sqrt()` by winding cross products `min_side`, mapping `clamp(0.5 - d, 0.0, 1.0)` to `1 px` coverage.

## Build

### Step 1 · `crates/render/src/shaders/pick.wgsl`

Implements `vs_mesh`, `vs_stroke`, `vs_point`, and `fs_pick`, emitting flat `Rg32Uint` `(slot, sub_id)` pairs with `CLIP_SLACK` parity and Reverse-Z stroke bias.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pick.wgsl"
```

### Step 2 · `crates/render/src/pick.rs`

Defines `PickFilter`, border-clamped `PickWindow`, `PickPipelines`, scissored `encode_pick_pass`, circular `R = 9 px` `decode_pick_window`, and native blocking `pick_id_at`.

```rust
--8<-- "laika_viewer/crates/render/src/pick.rs"
```

### Step 3 · `crates/render/src/pick_async.rs`

Implements non-blocking `AsyncPicker` over a persistent `4,864 B` staging buffer and tests `naga` parsing, corner clamping, and filter decoding.

```rust
--8<-- "laika_viewer/crates/render/src/pick_async.rs"
```

### Step 4 · `crates/render/src/snapshot.rs`

Runs the 6-stage render graph offscreen, unpacks `256 B`-aligned `RGBA8` rows into PNG bytes, and tests `Arctic` shadows and picking.

```rust
--8<-- "laika_viewer/crates/render/src/snapshot.rs"
```

### Step 5 · `crates/render/src/canvas.rs`

Implements the CPU `RGBA8` `Canvas` with capsule lines, `tri_sdf` arrowheads, kerned `ab_glyph` text, and cell-local `Painter` helpers.

```rust
--8<-- "laika_viewer/crates/render/src/canvas.rs"
```

### Step 6 · `crates/render/src/visuals.rs`

Draws the `24 px` drafting grid and all `16` `ThemeTokens`-styled `DiagramVisual` vector figures inside technical sheet cards.

```rust
--8<-- "laika_viewer/crates/render/src/visuals.rs"
```

### Step 7 · `crates/render/src/diagram.rs`

Renders `1440 × 560` 3-card `TechnicalSheet` PNGs and `1280 × 720` split 3D/2D Force Density equilibrium slides.

```rust
--8<-- "laika_viewer/crates/render/src/diagram.rs"
```

### Step 8 · `crates/render/src/lib.rs`

Declares all `16` modules of `laika-viewer-render` and re-exports cross-platform GPU, picking, diagram, and `cfg`-gated native snapshot APIs.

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

Predict the outcomes of section-clipped picking and `(distance_px_sq, !is_edge)` tie-breaking, then run both targeted tests:

```sh
cargo xtest -p laika-viewer-render -- offscreen_render_arctic_shadows_and_cropped_rg32uint_pick_verify_png --nocapture
cargo xtest -p laika-viewer-render -- pick_wgsl_parses_and_decode_pick_window_resolves_object_edge_and_face_hits --nocapture
```

1. **Section-plane pick parity (`snapshot.rs:259`):** Passing `Some([0.0, 0.0, 1.0, -250.0])` (`Z ≥ 250 mm`) clips the entire `[0, +220] mm` box via `is_clipped` in `fs_pick`, leaving the `19×19` `Rg32Uint` window at `(0, 0)` so `pick_id_at` returns `Ok(None)`.
2. **Lexicographic `(distance_px_sq, !is_edge)` tie-break (`pick_async.rs:258:265`):** Under `PickFilter::Any`, face `sub_id = 11` at `(9, 9)` (`(0, true)`) beats edge `5` at `(12, 9)` (`(9, false)`) on distance first; at equal squared distance `d² = 1`, `(1, false) < (1, true)` selects the edge.

## Question and answer

**Why does `encode_pick_pass` in `pick.rs` still draw `pipes.mesh` when `filter == PickFilter::Edges`?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Consider clicking near the silhouette of an opaque `BRep` cube in `PickFilter::Edges` mode while a hidden rear crease projects behind the cursor.

    **The answer:** `vs_stroke` in `pick.wgsl` does not cull back-facing edges so open shells, clipped interiors, and wireframes remain pickable; drawing `pipes.mesh` first populates `Depth32Float` so rear edges fail `GreaterEqual`, while `decode_pick_window` discards `(slot, face_id)` texels lacking `EDGE_SUB_TAG`.

## Validation

Confirm zero warnings from `cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, four passing shader, gizmo, decode, and `Arctic` PNG + `Rg32Uint` pick tests from `cargo xtest -p laika-viewer-render`, clean `wasm32-unknown-unknown` compilation, and `Stage 05` verification via `laika-viewer-cli verify-stages`.

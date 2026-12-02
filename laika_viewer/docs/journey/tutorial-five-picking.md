# Tutorial 5 · Scissored Rg32Uint GPU picking, async readback, offscreen PNG snapshots and vector technical sheets

## Goal

Complete `L1` `laika-viewer-render` across all fifteen modules (`pick.wgsl`, `pick.rs`, `pick_async.rs`, `snapshot.rs`, `canvas.rs`, `visuals.rs`, `diagram.rs`, and `lib.rs`) by building a hardware-scissored `19×19 px` `Rg32Uint` GPU ID picker over solids, topological edges, curves, CAD points, and Potree `PointCloud` splats, a non-blocking cross-platform `AsyncPicker` state machine for native desktop and browser WebGPU, a 6-pass headless `RGBA8` PNG snapshot renderer, and a pure-Rust anti-aliased vector technical sheet and presentation compositor—producing your first live headless GPU viewport PNG (`target/tutorial-05-pick.png`).

![Arctic GTAO viewport highlighting a GPU-picked perforated BRep block in selection yellow alongside an axial cone core, encircling torus ring, and finite CPlane grid](../screenshots/tutorials/t05.png)

## How it works

Geometric ray-triangle and ray-NURBS intersection on the CPU struggles to match GPU rasterization at pixel boundaries: curved trim loops, active multi-plane section cuts, `1.5 px` screen-space strokes, and millions of Potree octree splats would each require separate spatial accelerators that can still disagree with what `Depth32Float` actually displays on screen. Conversely, rendering a full-viewport `Rg32Uint` (`8 B/px`) ID texture and copying all `3840 × 2160 × 8 B ≈ 66.4 MB` back to CPU memory on every `60 Hz` pointer move would saturate PCIe or unified memory bandwidth and stall frame pacing.

`laika-viewer-render` achieves exact pixel-for-pixel visual parity at negligible bandwidth by combining **hardware scissor clipping**, **sub-rectangle staging copies**, and **two complementary readback paths**:

1. **Scissored `19×19` `Rg32Uint` ID pass (`pick.wgsl`, `pick.rs`):** Around cursor pixel `(cx, cy)`, `PickWindow::around` computes a border-clamped `19×19 px` (`±9 px` radius) rectangle. `encode_pick_pass` opens a Reverse-Z `Rg32Uint` + `Depth32Float` pass cleared to `(0, 0)` and `0.0`, sets `pass.set_scissor_rect(win.x0, win.y0, win.w, win.h)` so the GPU discards every fragment outside those `≤ 361` pixels prior to shading, and draws solid meshes, inflated curve/edge ribbons, and Potree/CAD point discs with identical `CLIP_SLACK` section-plane discard parity. `copy_texture_to_buffer` then copies *only* that `win.w × win.h` sub-tile using WebGPU's mandatory `256`-byte row pitch (`19 × 256 = 4,864 B` maximum—over `13,000×` smaller than a `4K` readback!), and `decode_pick_window` resolves the closest hit inside a circular `R = 9 px` Euclidean aperture while breaking distance ties in favor of topological edges.
2. **Synchronous CLI/test readback vs non-blocking `AsyncPicker` (`pick.rs`, `pick_async.rs`):** Headless native tests call `pick_id_at` (`PollType::wait_indefinitely()`), whereas interactive desktop and `wasm32` browser viewports—where blocking the main thread is prohibited—drive `AsyncPicker`: encoding the scissored pass onto the frame's `CommandEncoder`, invoking `map_async` + `wake()` after `queue.submit`, and harvesting `HarvestedPick` on the next frame under a monotonic `generation` counter that drops stale hovers without losing clicks.
3. **Offscreen 6-pass `RGBA8` snapshots & pure-Rust vector sheets (`snapshot.rs`, `canvas.rs`, `visuals.rs`, `diagram.rs`):** `render_scene_with_options` executes the complete 6-stage frame render graph from [Tutorial 4](tutorial-four-render.md) into offscreen textures, unpacks `256`-byte-aligned staging scanlines into tightly packed `RGBA8` pixels, and encodes PNG images via `encode_rgba_png`—powering headless regression tests, CLI batch rendering, `1440 × 560` 3-column architectural specification sheets (`render_technical_sheet_png`), and `1280 × 720` split 3D/2D equilibrium slides (`compose_stage_split_png`).

![19×19 hardware-scissored Rg32Uint pick window, Euclidean tie-break, and 256-byte row-aligned staging buffer](../screenshots/tutorials/explain-05-picking.png)

## Prerequisites and owned files

Requires [Tutorial 4](tutorial-four-render.md). This chapter completes `crates/render/` with **8 files** in bottom-up topological dependency order:

1. `crates/render/src/shaders/pick.wgsl`
2. `crates/render/src/pick.rs`
3. `crates/render/src/pick_async.rs`
4. `crates/render/src/snapshot.rs`
5. `crates/render/src/canvas.rs`
6. `crates/render/src/visuals.rs`
7. `crates/render/src/diagram.rs`
8. `crates/render/src/lib.rs`

### Append-only checkpoint slice (`Stage 05`)

Root `Cargo.toml` and `src/lib.rs` already include `laika-viewer-render` and its workspace dependencies from [Tutorial 4](tutorial-four-render.md); Step 8 completes `crates/render/src/lib.rs` to export all `15` modules and public types of the crate.

## Core code walkthrough

### Culling masks, `CLIP_SLACK` parity, Reverse-Z `z_biased` strokes & dual `PickOut.rr` point disks (`crates/render/src/shaders/pick.wgsl:58:138`, `150:230`)

![Reverse-Z stroke depth forward bias, back-edge occlusion, and instance culling masks in pick.wgsl](../screenshots/tutorials/explain-05-pick-depth-bias.png)

`pick.wgsl` shares `@group(0)` (`FrameUniform`, `instances`, `translations`) with the visual studio shaders and writes `@location(0) vec2<u32>(in.slot, in.sub_id)` into an unblended `Rg32Uint` attachment backed by `Depth32Float` (`CompareFunction::GreaterEqual`). Because WebGPU forbids perspective interpolation on integer stage variables, every `u32` and `i32` field on `PickOut` (`slot`, `sub_id`, `flags`, `center`) carries `@interpolate(flat)`:

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pick.wgsl:58:138"
```

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pick.wgsl:150:230"
```

Trace the four precision invariants uniting `vs_mesh`, `vs_stroke`, `vs_point`, and `fs_pick`:

- **Asymmetric instance culling masks (`44u` vs `4u`):** `vs_mesh` collapses instances matching `(inst.flags & 44u) != 0u`, where `44 = 4 | 8 | 32` (`FLAG_HIDDEN = 4`, `FLAG_WIREFRAME_ONLY = 8`, `FLAG_CLIPPING_PLANE = 32`). Hidden objects, wireframe cages, and section-plane widgets therefore never write solid face IDs or block clicks through their interiors. By contrast, `vs_stroke` and `vs_point` test *only* `(inst.flags & 4u) != 0u` (`FLAG_HIDDEN`, plus `corner ≥ 6u` so 6-vertex stroke quads skip arrowhead vertices `6..9`)—keeping wireframe cages and interactive `ClippingPlane` border frames directly selectable by clicking their strokes!
- **Exact section-clip discard parity (`is_clipped`):** `is_clipped` evaluates the identical `CLIP_SLACK = 7.62939453125e-6` (`2^-17`) coordinate-scaled half-space test across all `≤ 6` `frame.clip_planes` as `mesh.wgsl` and `point.wgsl`, while exempting `(flags & 32u) != 0u` so a clipping plane widget never clips its own selectable frame. Any solid wall sliced away by an active section plane executes `discard` in `fs_pick`, allowing clicks to pass straight into exposed internal components.
- **6-vertex stroke pick quad, `EDGE_SUB_TAG` & Reverse-Z forward bias (`vs_stroke`):** `vs_mesh` writes `(inst.entity_slot, v.vert_id / 3u)` (`triangle_id`), whereas `vs_stroke` expands thin curves and BRep creases to `pick_half_w = max(s.width_px, 4.0) * dpr` (`≥ 8 px` wide ribbon at `1×` DPR) and sets the high bit `EDGE_SUB_TAG = 0x80000000u` on `out.sub_id = s.sub_id | 0x80000000u`. So that visible topological creases win `GreaterEqual` depth tests against their own parent triangles without letting occluded back-side edges punch through solid thickness, `vs_stroke` biases homogeneous `clip.z` slightly forward (`z_biased`): multiplicatively via `min(clip.z * 1.0008, clip.w)` in perspective (`|clip.w - 1.0| ≥ 1e-4`, pulling depth `~0.08%` closer at every scale) and additively via `min(clip.z + 6.0e-5, 1.0)` in orthographic projection.
- **Dual `PickOut.rr` Potree splats vs CAD `Point` disks (`vs_point` + `fs_pick`):** When `d.radius_px < 0.0` (a Potree `PointCloud` splat), `vs_point` executes the exact same `world_r`, `proj_y`, integer pixel bounds `[px_i - ir, px_i + ir + 1]`, diagonal trim `corner_rr = 2 * ir² - 0.001`, and **unbiased `ndc.z`** calculation as `point.wgsl`, setting `out.rr ≥ 0.0` and `out.sub_id = d.sub_id` (preserving the cloud's `original_point_id` across octree LOD reordering). When `d.radius_px ≥ 0.0` (a standalone CAD `Point`), `vs_point` expands `uv ∈ [-1, 1]²` to at least `4.5 * dpr` pixels with `z_biased` and sets sentinel `out.rr = -1.0` (shared by `vs_mesh` and `vs_stroke` with `uv = (0, 0)`). In `fs_pick`, `in.rr ≥ 0.0` tests integer squared distance `dd.x² + dd.y² ≤ in.rr`, whereas `in.rr < 0.0` discards `length(in.uv) > 1.0`.

### Border-clamped `PickWindow::around`, filter-aware `encode_pick_pass` & Euclidean tie-break (`crates/render/src/pick.rs:39:56`, `92:186`)

`pick.rs` orchestrates the hardware-scissored `Rg32Uint` pass, sub-tile buffer copy, and circular Euclidean hit resolver shared by synchronous `pick_id_at` and non-blocking `AsyncPicker`:

```rust
--8<-- "laika_viewer/crates/render/src/pick.rs:39:56"
```

```rust
--8<-- "laika_viewer/crates/render/src/pick.rs:92:186"
```

Examine the three stages of the pick pipeline in `pick.rs`:

1. **Saturating border clamp (`PickWindow::around`):** Given `PICK_RADIUS = 9`, an interior cursor at `(100, 100)` produces `(x0, y0, w, h) = (91, 91, 19, 19)`. Near a viewport edge or corner such as `(0, vh - 1)`, `saturating_sub(9)` clamps `x0 = 0` and `(c + 10).min(lim).saturating_sub(o).max(1)` shrinks `(w, h)` to `(10, 10)` while preserving exact `cursor_x` and `cursor_y` coordinates—guaranteeing `x0 + w ≤ vw` and `y0 + h ≤ vh` so `set_scissor_rect` and `copy_texture_to_buffer` never trigger WebGPU out-of-bounds validation errors.
2. **Filter-aware occlusion in `encode_pick_pass`:** Notice lines `107:122`: `pipes.mesh` **always** draws (`if idx_cnt > 0`), even when `filter == PickFilter::Edges`! Solid triangles must populate `Depth32Float` inside the `19×19` scissor box so creases and edges on the far side of an opaque BRep fail `GreaterEqual` against foreground faces instead of being picked through solid matter. Next, `pipes.stroke` runs when `filter != PickFilter::Faces`, and `pipes.point` runs when `filter == PickFilter::Any`. Finally, `copy_texture_to_buffer` copies from `origin = (win.x0, win.y0, 0)` with `PICK_ROW_BYTES = 256` (`19 × 8 B = 152 B` of active `Rg32Uint` texels per row padded to WebGPU's `256 B` copy alignment, totaling at most `19 × 256 = 4,864 B`).
3. **Circular `R = 9 px` disk & `(distance_px_sq, !is_edge)` tie-break (`decode_pick_window`):** For each texel `(rx, ry)` in `0..win.w × 0..win.h`, `decode_pick_window` reads little-endian `(slot, raw_sub)` at byte offset `ry * 256 + rx * 8`. Empty background texels (`slot == 0`, `EntityId::from_pick_slot(0) == None`) and primitives excluded by `PickFilter` (`is_edge = (raw_sub & EDGE_SUB_TAG) != 0`) are skipped. Checking `distance_px_sq ≤ PICK_RADIUS * PICK_RADIUS` (`81`) carves a true isotropic circle inside the `19×19` square (rejecting diagonal corners `(±9, ±9)` where `d² = 162 > 81`). Candidate hits compare lexicographically via `(distance_px_sq, !is_edge) < (b.distance_px_sq, !b.is_edge)`: closer pixels always win first, and at equal squared distance an edge (`!is_edge == false`) beats an adjacent face (`!is_edge == true`) before `raw_sub & !EDGE_SUB_TAG` strips the tag bit.

### Non-blocking `generation`-guarded `AsyncPicker` across native & `wasm32` (`crates/render/src/pick_async.rs:136:231`)

On browser WebGPU (`wasm32-unknown-unknown`), GPU buffer mapping is strictly asynchronous: `BufferSlice::map_async` resolves only when control returns to the browser event loop. `AsyncPicker` bridges this gap cleanly across frames on both desktop and WebAssembly using a single persistent `4,864 B` staging buffer and an atomic `ready` flag (`0` = pending, `1` = mapped, `2` = error):

```rust
--8<-- "laika_viewer/crates/render/src/pick_async.rs:136:231"
```

Follow a pick request across its multi-frame lifecycle:

- **Click priority over hover (`request_click` vs `request_hover`):** `request_click` increments `self.generation` and unconditionally stores `PendingPick { kind: PickKind::Click { .. } }`. Conversely, `request_hover` returns `false` whenever an `inflight` mapping is active or a `Click` is already queued in `self.pending`—ensuring pointer hover motion never overwrites a user click or attempts to write into a currently mapped staging buffer. `has_pending()` reports whether a render pass needs to be encoded, whereas `is_busy()` remains true until `inflight` finishes mapping.
- **Submit-then-map ordering (`encode_if_pending` → `queue.submit` → `begin_map_after_submit`):** WebGPU forbids using a `wgpu::Buffer` as a `COPY_DST` inside `queue.submit` while `map_async` is active on it. Therefore `encode_if_pending` records the scissored `19×19` render and copy commands onto the main frame's `CommandEncoder` and sets `self.copied = true`; immediately *after* `rd.queue.submit(...)`, `begin_map_after_submit` calls `readback.slice(..).map_async(MapMode::Read, ...)`, storing `1` or `2` into `self.ready` (`Ordering::Release`), invoking `wake()` (such as `egui::Context::request_repaint()`), and kicking `rd.device.poll(PollType::Poll)`.
- **Generation-guarded harvest (`poll_harvest`):** On the woken frame, `poll_harvest` polls `PollType::Poll` non-blockingly, checks `self.ready.load(Ordering::Acquire)`, decodes the mapped bytes via `decode_pick_window`, and immediately calls `self.readback.unmap()` so the `4,864 B` buffer is ready for the next query. If `inf.generation != self.generation` (meaning a newer click or `cancel()` arrived while an old `Hover` was in flight), the stale hover is discarded (`return None`), whereas `Click` results always deliver.

### 6-pass offscreen snapshots, `256 B` scanline unpack & analytical `tri_sdf` drafting (`crates/render/src/snapshot.rs:93:175`, `213:267`, `crates/render/src/canvas.rs:54:99`, `135:152`)

![Signed-distance triangle arrowhead rasterization (tri_sdf) and 256-byte padded RGBA8 scanline unpack](../screenshots/tutorials/explain-05-arrow-sdf.png)

`snapshot.rs` drives the complete 6-stage render graph headlessly into offscreen `Rgba8Unorm` and `Depth32Float` attachments, handles WebGPU's `256`-byte row-alignment contract during readback, and verifies both `Arctic` floor contact shadows and `Rg32Uint` picking in an end-to-end GPU test:

```rust
--8<-- "laika_viewer/crates/render/src/snapshot.rs:93:175"
```

```rust
--8<-- "laika_viewer/crates/render/src/snapshot.rs:213:267"
```

WebGPU requires `TexelCopyBufferLayout::bytes_per_row` to be an exact multiple of `wgpu::COPY_BYTES_PER_ROW_ALIGNMENT == 256`. For an arbitrary image width `w` (`4 * w` raw RGBA bytes per scanline), `padded_bpr = (w * 4).div_ceil(256) * 256` rounds each row stride up to the next `256`-byte boundary (for example, `w = 500` requires `2,000` pixel bytes plus `48` trailing padding bytes = `2,048 B/row`). After `map_buffer_sync` maps the `padded_bpr * h` buffer, lines `168:173` strip the trailing row padding by copying `raw[row * padded_bpr .. row * padded_bpr + w * 4]` into a contiguous `w * h * 4` `Vec<u8>` ready for `encode_rgba_png`. In `offscreen_render_arctic_shadows_and_cropped_rg32uint_pick_verify_png` (`snapshot.rs:214`), a `220 × 220 × 220 mm` `BRep` box translated to `[0.0, 0.0, 110.0]` rests flush on `Z = 0` (`[0, +220] mm`), writes `target/tutorial-05-pick.png` in `DisplayStyle::Arctic`, asserts quantitatively on line `255` that `SsaoPass`'s 3D floor contact shadow darkens pixel `(320, 280)` beneath the box by more than `10` intensity levels relative to the unoccluded `(12, 12)` `Arctic` background, and verifies `pick_id_at` resolves `Some(EntityId(7))` at `(320, 180)` and `None` at `(8, 8)`.

Alongside 3D snapshots, `canvas.rs`, `visuals.rs`, and `diagram.rs` provide a zero-dependency CPU `RGBA8` vector drafting engine for architectural specification sheets and presentation slides:

```rust
--8<-- "laika_viewer/crates/render/src/canvas.rs:54:99"
```

```rust
--8<-- "laika_viewer/crates/render/src/canvas.rs:135:152"
```

`Canvas::draw_line` steps along `(x0, y0) → (x1, y1)` at `0.5 px` subpixel intervals and blends capsule distance coverage `1.0 - clamp(hypot(px - cx, py - cy) - r + 0.5, 0.0, 1.0)`. `Canvas::draw_arrow` sizes a `0.60`-aspect triangular head (`head = clamp(6 * width, 11.0, 0.55 * len)`, `half = 0.30 * head`—matching `ribbon.wgsl`), stops the line shaft at `bx + ux * 1.0` (`1 px` tucked inside the base so round line caps never protrude past the sharp tip while preventing neck gaps), and rasterizes the triangle's pixel bounding box via `tri_sdf`: projecting each pixel center `(px + 0.5, py + 0.5)` onto all three triangle edges `(p0→p1, p1→p2, p2→p0)` to obtain exact Euclidean boundary distance `best_d2.sqrt()` signed by winding cross products `min_side`, mapped to `1 px` analytical coverage `clamp(0.5 - d, 0.0, 1.0)`.

## Build

### Step 1 · `crates/render/src/shaders/pick.wgsl`

`pick.wgsl` implements the four WGSL entry points of the integer ID pass: `vs_mesh` (`(flags & 44u) != 0u` solid culling, outputting `entity_slot` and `vert_id / 3u` triangle index), `vs_stroke` (`(flags & 4u) != 0u` culling so wireframe and clipping-plane strokes remain clickable, `max(width_px, 4.0) * dpr` pick inflation, `EDGE_SUB_TAG = 0x80000000u`, and projection-aware `z_biased`), `vs_point` (exact pixel-snapped Potree splat discs returning `original_point_id` at unbiased `ndc.z` when `radius_px < 0.0` vs `≥ 4.5 * dpr` circular CAD `Point` quads when `radius_px ≥ 0.0`), and `fs_pick` (evaluating dual `in.rr` disc coverage and `is_clipped` `CLIP_SLACK` section-plane discard before emitting `vec2<u32>(in.slot, in.sub_id)`).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pick.wgsl"
```

### Step 2 · `crates/render/src/pick.rs`

`pick.rs` embeds `PICK_WGSL` and defines `PickFilter` (`Any`, `Edges`, `Faces`), border-clamped `PickWindow::around`, `PickHit`, `PickPipelines`, `encode_pick_pass` (applying `set_scissor_rect` on `Rg32Uint` + `Depth32Float`, always rasterizing `pipes.mesh` for solid depth occlusion before conditionally drawing `pipes.stroke` and `pipes.point`, and copying the sub-tile with `PICK_ROW_BYTES = 256`), `decode_pick_window` (enforcing circular `R = 9 px` aperture `distance_px_sq ≤ 81` and `(distance_px_sq, !is_edge)` edge-priority tie-breaking), and native synchronous `pick_id_at` + `map_buffer_sync`.

```rust
--8<-- "laika_viewer/crates/render/src/pick.rs"
```

### Step 3 · `crates/render/src/pick_async.rs`

`pick_async.rs` builds the cross-platform `AsyncPicker` (`PickKind::{Click, Hover}`, `HarvestedPick`, `request_click`, `request_hover`, `cancel`, `has_pending`, `is_busy`, `encode_if_pending`, `begin_map_after_submit`, and `poll_harvest`) around a single persistent `4,864`-byte staging buffer and lazily cached `(Rg32Uint, Depth32Float)` attachments so desktop `eframe` and browser `wasm32` WebGPU share identical zero-stall picking. Its unit test `pick_wgsl_parses_and_decode_pick_window_resolves_object_edge_and_face_hits` validates all `4` entry points of `pick.wgsl` under `naga`, verifies interior (`19×19`) and corner-clamped (`10×10`) `PickWindow` geometry, and tests `PickFilter::{Any, Edges, Faces}` resolution.

```rust
--8<-- "laika_viewer/crates/render/src/pick_async.rs"
```

### Step 4 · `crates/render/src/snapshot.rs`

`snapshot.rs` implements headless offscreen viewport rendering (`render_scene_with_options`, `render_scene_rgba8_ao`, and `render_scene_rgba8`), running the full 6-stage render graph (`draw_base_pass` → `SectionPass::encode_caps` → `SsaoPass::encode` → `SectionPass::encode_points_edl` → `SceneGpu::encode_overlay_pass` → `SceneGpu::draw_gizmo_pass`), unpacking `256`-byte-aligned scanlines (`padded_bpr = (w * 4).div_ceil(256) * 256`), and encoding standard 8-bit RGBA PNG bytes in `encode_rgba_png` (compiled on both native and `wasm32` targets). Its GPU integration test `offscreen_render_arctic_shadows_and_cropped_rg32uint_pick_verify_png` renders `target/tutorial-05-pick.png` and verifies both 3D `Arctic` floor contact shadows and `Rg32Uint` object picking.

```rust
--8<-- "laika_viewer/crates/render/src/snapshot.rs"
```

### Step 5 · `crates/render/src/canvas.rs`

`canvas.rs` implements the pure-Rust anti-aliased `Canvas` (`blend`, `fill_rect`, `stroke_rect`, subpixel capsule `draw_line`, tucked `0.60`-aspect `draw_arrow` backed by analytical 2D triangle signed distance `tri_sdf`, and `ab_glyph` outline `draw_text` with pairwise kerning `scaled.kern(prev, gid)`) alongside the cell-local `Painter` coordinate adapter (`seg`, `arrow`, `txt`, `framed`, `poly`).

```rust
--8<-- "laika_viewer/crates/render/src/canvas.rs"
```

### Step 6 · `crates/render/src/visuals.rs`

`visuals.rs` renders the `24 px` drafting grid and geometric vector diagrams (`draw_visual`) across all `16` `DiagramVisual` variants (`LayeredStack`, `UnitScaleAndBounds`, `ReverseZFrustum`, `SkewRayGizmo`, `OctahedralSphere`, `AnchorRebasePrecision`, `NurbsAndBrepPatch`, `StudioShadingLobes`, `CroppedPickWindow`, `UndoSnapshotRing`, `WireEnvelopeGuard`, `DottedCommandBus`, `McpJsonRpcSchema`, `WebAndDesktopParity`, `CPlaneGrid`, and `PotreeOctreeEdl`) styled from `ThemeTokens`.

```rust
--8<-- "laika_viewer/crates/render/src/visuals.rs"
```

### Step 7 · `crates/render/src/diagram.rs`

`diagram.rs` defines `DiagramCard`, `DiagramVisual`, `TechnicalSheet`, `render_technical_sheet_png` (`1440 × 560` 3-column sheet layout with `3 × 438 px` cards and `24 px` gutters), and `compose_stage_split_png`—compositing a `1280 × 720` split presentation frame that pairs a `640 × 720` WebGPU `RGBA8` viewport render on the left with the Force Density nodal equilibrium equation `(C_N^T Q C_N) x_N = p_N - (C_N^T Q C_F) x_F`, incidence/stiffness matrices `(C_N, Q, C_F)`, and closed Thrust Network reciprocal force polygon `Gamma*` (`f_i = q_i * l_i`) on the right.

```rust
--8<-- "laika_viewer/crates/render/src/diagram.rs"
```

### Step 8 · `crates/render/src/lib.rs`

`lib.rs` completes the `crates/render` crate root across all `15` modules, re-exporting cross-platform GPU and diagram APIs (`SectionPass`, `SsaoPass`, `DisplayStyle`, `FrameUniform`, `RenderDevice`, `RenderOptions`, `SceneGpu`, `ScenePacket`, `GizmoDrawState`, `AsyncPicker`, `HarvestedPick`, `PickKind`, `PickFilter`, `PickHit`, `PickWindow`, `decode_pick_window`, `encode_rgba_png`, `render_technical_sheet_png`, `compose_stage_split_png`) while gating native-only blocking helpers (`pick_id_at`, `render_scene_rgba8`, `render_scene_rgba8_ao`, `render_scene_with_options`) behind `#[cfg(not(target_arch = "wasm32"))]`.

```rust
--8<-- "laika_viewer/crates/render/src/lib.rs"
```

## Run and observe

Lint, verify WebAssembly compilation, and run all four `laika-viewer-render` unit and GPU integration tests—rendering a live headless `640 × 360` `Arctic` viewport snapshot to `target/tutorial-05-pick.png`:

```sh
cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-render -- --nocapture
cargo check -p laika-viewer-render --target wasm32-unknown-unknown
ls -lh target/tutorial-05-pick.png
```

Open `target/tutorial-05-pick.png` in an image viewer to inspect the `220 × 220 × 220 mm` `laika_rs::BRep` cube resting flush on `Z = 0` (`world_translations_mm = [0.0, 0.0, 110.0]`) with half-resolution Jimenez GTAO creases, soft 3D floor contact shadows, and analytical `ribbon.wgsl` edges, while `pick_id_at` confirms `Some(EntityId(7))` at `(320, 180)` and `None` at `(8, 8)`.

## Predict and try

Run the headless snapshot + GPU pick test (`snapshot.rs:214`) and the `pick.wgsl` / window-decode test (`pick_async.rs:247`) directly by filter name:

```sh
cargo xtest -p laika-viewer-render -- offscreen_render_arctic_shadows_and_cropped_rg32uint_pick_verify_png --nocapture
cargo xtest -p laika-viewer-render -- pick_wgsl_parses_and_decode_pick_window_resolves_object_edge_and_face_hits --nocapture
```

Before modifying anything, work out two concrete predictions from the shader and decoder rules:

1. **Section-plane pick parity:** In `offscreen_render_arctic_shadows_and_cropped_rg32uint_pick_verify_png` (`snapshot.rs:259`), the `BRep` box spans `Z ∈ [0, +220] mm`. What does `pick_id_at(&rd, &gpu, 640, 360, 320, 180)` return if you pass `Some([0.0, 0.0, 1.0, -250.0])` (retaining only world points with `Z ≥ 250 mm`) as the section plane in `gpu.prepare_frame`?
   - `FrameUniform::from_options_ppp` rebases `[0, 0, 1, -250]` around `anchor_mm`, and `fs_pick` evaluates `is_clipped(in.flags, in.world_rel)` (`dot(pl.xyz, w) + pl.w - slack < 0.0`). Every fragment of the `[0, +220] mm` box executes `discard`, leaving the `19×19` `Rg32Uint` window at `(0, 0)` so `pick_id_at` returns `Ok(None)`.
2. **Lexicographic `(distance_px_sq, !is_edge)` tie-breaking:** In `pick_wgsl_parses_and_decode_pick_window_resolves_object_edge_and_face_hits` (`pick_async.rs:258:265`), texel `(9, 9)` (cursor center, `distance_px_sq == 0`) holds face `sub_id = 11` while texel `(12, 9)` (`3 px` right, `distance_px_sq == 9`) holds edge `EDGE_SUB_TAG | 5`. Why does `PickFilter::Any` return the face (`sub_id = 11`), and what would `PickFilter::Any` return if the edge were instead at `(9, 9)` alongside a face at `(10, 9)` (`distance_px_sq == 1`)—or if an adjacent pixel at `distance_px_sq == 1` competed with an edge also at `distance_px_sq == 1`?
   - Because `distance_px_sq` is the *first* tuple element in `(distance_px_sq, !is_edge)`, a direct cursor hit on a face (`(0, true)`) strictly beats a nearby edge `3 px` away (`(9, false)`), preventing nearby creases from stealing clicks aimed squarely inside a face; when both an edge (`(1, false)`) and a face (`(1, true)`) sit at the *same* pixel distance `d² = 1`, `false < true` breaks the tie deterministically in favor of the topological edge!

## Question and answer

**Why does `encode_pick_pass` in `pick.rs` still rasterize `pipes.mesh` (`0..idx_cnt`) when the caller requests `PickFilter::Edges`?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Imagine clicking near the silhouette of an opaque `BRep` cube in `PickFilter::Edges` mode while a hidden rear-bottom crease of that same cube passes directly behind the cursor in 2D screen projection. What happens in `Depth32Float` if `pipes.mesh` is skipped?

    **The answer:** Unlike `ribbon.wgsl`, `vs_stroke` in `pick.wgsl` does not cull back-facing edges so open shells, clipped interiors, and wireframe models remain selectable from any angle; instead, it relies on `Depth32Float` (`CompareFunction::GreaterEqual`) to occlude hidden back-side edges behind solid faces. Rasterizing `pipes.mesh` first populates `Depth32Float` across the `19×19` scissor window so rear edges fail the Reverse-Z depth test, while `decode_pick_window` filters out any remaining `(slot, face_id)` texels lacking `EDGE_SUB_TAG`.

## Validation

Confirm that `cargo clippy -p laika-viewer-render --all-targets -- -D warnings` finishes with zero warnings, `cargo xtest -p laika-viewer-render` passes all four shader, window-decode, and headless `Arctic` PNG + `Rg32Uint` pick tests (`target/tutorial-05-pick.png`), `cargo check -p laika-viewer-render --target wasm32-unknown-unknown` compiles the complete 15-module crate cleanly for WebAssembly, and `laika-viewer-cli verify-stages` verifies `Stage 05`.

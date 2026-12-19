# Tutorial 5 · Cropped Rg32Uint GPU picking, async readback, offscreen PNG snapshots and vector technical sheets

## Goal

Complete all `56` modules (`89` files) of `laika-viewer-render` with a cropped `19×19` (`4.3 KB`) sub-frustum `Rg32Uint` GPU picker across meshes, paged strokes/points, and GPU-subdivided NURBS (`nurbs_pick.wgsl`), non-blocking `AsyncPicker` readback, `FrameComposer` headless `RGBA8` PNG snapshots (`target/tutorial-05-pick.png`), CPU vector technical sheets, and pixel-identical GPU frustum-, occlusion-culling tests, and the `Realistic` shadow, IBL and shadow-cache tests, compute point rasterizer parity, LOD and benchmark tests, dirty-row upload tests, byte-identical overlay culling tests, and GPU scene v2 parity, memory, cluster-culling, picking and upload tests.

![Studio viewport with a Wood-green perforated BRep block, axial cone core, and torus ring](../screenshots/tutorials/t05.png)

## How it works

`laika-viewer-render` resolves exact `(entity_slot, sub_id)` hits in constant GPU memory by narrowing the projection frustum to a `19×19` cursor window (`crop_clip`), reading back a `256`-byte row-aligned staging buffer, and sharing `FrameComposer` for offscreen `RGBA8` snapshots:

- **Cropped `19×19` sub-frustum `Rg32Uint` tile (`pick_pipes.rs`, `pick.wgsl`, `nurbs_pick.wgsl`, `pick.rs`):** `PickWindow::around` clamps a `±9 px` cursor box `[x0, y0, w, h]`, `PickPipelines::write_crop` updates the `16 B` `pick_crop` uniform, and `crop_clip` shears and scales homogeneous clip coordinates directly into a fixed `19×19` (`361`-texel) `Rg32Uint` (`2,888 B`) + `Depth32Float` (`1,444 B`) target (`4,332 B` total VRAM) across meshes, paged strokes, `TriangleStrip` points, and GPU NURBS surfaces/curves.
- **Synchronous vs non-blocking readback (`pick.rs`, `pick_async.rs`):** `decode_pick_window` selects the closest hit inside a circular `R = 9 px` disk with `(distance_px_sq, !is_edge)` tie-breaking across `19 × 256 = 4,864 B`; native tests call blocking `pick_id_at`, while desktop `eframe` and `wasm32` browsers drive `AsyncPicker` via `encode_if_pending` → `queue.submit` → `begin_map_after_submit` → `poll_harvest`.
- **Headless `FrameComposer` PNGs & CPU vector sheets (`snapshot.rs`, `canvas.rs`, `visuals.rs`, `diagram.rs`):** `render_scene_with_options` runs `FrameComposer::encode_cad_frame` offscreen and strips `256 B` row padding into `encode_rgba_png`, while `Canvas` rasterizes `1440 × 560` technical sheets and `1280 × 720` split equilibrium slides on the CPU.

## Prerequisites and owned files

Requires [Tutorial 4](tutorial-four-render.md). This chapter adds the remaining **23 files** in `crates/render/`:

1. `crates/render/src/shaders/pick.wgsl`
2. `crates/render/src/shaders/nurbs_pick.wgsl`
3. `crates/render/src/pick_pipes.rs`
4. `crates/render/src/pick.rs`
5. `crates/render/src/pick_async.rs`
6. `crates/render/src/snapshot.rs`
7. `crates/render/src/canvas.rs`
8. `crates/render/src/visuals.rs`
9. `crates/render/src/diagram.rs`
10. `crates/render/src/cull_tests.rs`
11. `crates/render/src/occlusion_tests.rs`
12. `crates/render/src/occlusion_history_tests.rs`
13. `crates/render/src/tests_realistic.rs`
14. `crates/render/src/points_test_util.rs`
15. `crates/render/src/points_cs_tests.rs`
16. `crates/render/src/points_lod_tests.rs`
17. `crates/render/src/points_cs_bench.rs`
18. `crates/render/src/overlay_test_util.rs`
19. `crates/render/src/overlay_cull_tests.rs`
20. `crates/render/src/scene2_tests.rs`
21. `crates/render/src/scene2_gpu_tests.rs`
22. `crates/render/src/lib.rs`
23. `crates/render/src/tests_dirty_rows.rs`

### Append-only checkpoint slice (`Stage 05`)

Root `Cargo.toml` and `src/lib.rs` are unchanged from [Tutorial 4](tutorial-four-render.md); Step 22 replaces the interim Stage 04 `crates/render/src/lib.rs` stub with the full `56`-module crate root.

## Core code walkthrough

Each code block below is a read-only excerpt that explains an idea. Type the full files in **Build**.

### Sub-frustum `crop_clip`, culling masks & GPU NURBS picking (`crates/render/src/shaders/pick.wgsl:32:121`, `133:213`, `crates/render/src/shaders/nurbs_pick.wgsl:87:128`, `141:188`)

Click and hover picking only inspect pixels within `R = 9 px` of the pointer. Applying an exact homogeneous shear-scale (`crop_clip`) after `frame.view_proj` maps the cursor's `[x0, x0 + w] × [y0, y0 + h]` viewport window onto `[-c.w, +c.w]²`, so hardware clipping and Reverse-Z depth occlusion run at full subpixel precision inside a fixed `19×19` attachment.

![Reverse-Z stroke depth forward bias, back-edge occlusion, and instance culling masks in pick.wgsl](../screenshots/tutorials/explain-05-pick-depth-bias.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 32–121 of `crates/render/src/shaders/pick.wgsl`. Type the full file in [Step 1 · `pick.wgsl`](#step-1-cratesrendersrcshaderspickwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pick.wgsl:32:121"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 133–213 of `crates/render/src/shaders/pick.wgsl`. Type the full file in [Step 1 · `pick.wgsl`](#step-1-cratesrendersrcshaderspickwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pick.wgsl:133:213"
```

- **Sub-frustum shear-scale (`crop_clip`):** For full viewport `vp = (vw, vh)` and `pick_crop = [x0, y0, w, h]`, mapping full-viewport pixel `(x_full, y_full)` to local tile `[0, w] × [0, h]` (`set_viewport(0, 0, w, h)`) transforms homogeneous `c = (c.x, c.y, c.z, c.w)` to `cx = (vp.x / w) · c.x + ((vp.x - 2 · x0 - w) / w) · c.w` and `cy = (vp.y / h) · c.y + ((2 · y0 + h - vp.y) / h) · c.w`.
- **Culling masks, stroke bias & splat coordinates:** `vs_mesh` culls `FLAG_CULLED_SOLID` (`44u = HIDDEN | WIREFRAME_ONLY | CLIPPING_PLANE`), whereas `vs_stroke` and `vs_point` (`0..4` `TriangleStrip`) cull only `FLAG_HIDDEN` (`4u`). `vs_stroke` widens pens to `max(width_px, 4.0) * dpr`, tags `EDGE_SUB_TAG = 0x8000_0000`, and biases Reverse-Z depth forward (`* 1.0008` persp, `+ 6e-5` ortho), while `fs_pick` shifts `in.clip_pos.xy + pick_crop.xy` back to full-viewport pixels for integer Potree splat disk tests and `clip_planes_ok` discard.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 87–128 of `crates/render/src/shaders/nurbs_pick.wgsl`. Type the full file in [Step 2 · `nurbs_pick.wgsl`](#step-2-cratesrendersrcshadersnurbs_pickwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/nurbs_pick.wgsl:87:128"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 141–188 of `crates/render/src/shaders/nurbs_pick.wgsl`. Type the full file in [Step 2 · `nurbs_pick.wgsl`](#step-2-cratesrendersrcshadersnurbs_pickwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/nurbs_pick.wgsl:141:188"
```

- **Shader-subdivided NURBS picking (`nurbs_pick.wgsl`):** `vs_pick_surf` and `vs_pick_curve` binary-search `nurbs_surfaces` (`prefix_quads`) and `nurbs_curves` (`prefix_segs`), evaluate rational `cox_basis` (`order ≤ 8`), extrude curve segments with forward-biased `z_b` and `EDGE_SUB_TAG`, project through `crop_clip`, and enforce 6-plane `clip_planes_ok` discard in `fs_pick`.

### `PickPipelines`, border-clamped `PickWindow` & Euclidean tie-break (`crates/render/src/pick_pipes.rs:9:83`, `crates/render/src/pick.rs:37:63`, `67:203`)

Near viewport edges, a `±9 px` box around the cursor clips naturally to `1..=19` pixels in width and height. `PickWindow::around` clamps those bounds, `PickPipelines` caches all five `Rg32Uint` pipelines alongside `crop_bg`, and `decode_pick_window` resolves the winning `(EntityId, sub_id)` pair inside the `R = 9 px` disk.

![19×19 cropped sub-frustum Rg32Uint GPU picker, R = 9 px tie-break, and 4,864 B row-aligned staging buffer](../screenshots/tutorials/explain-05-cropped-pick-frustum.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 9–83 of `crates/render/src/pick_pipes.rs`. Type the full file in [Step 3 · `pick_pipes.rs`](#step-3-cratesrendersrcpick_pipesrs).

```rust
--8<-- "laika_viewer/crates/render/src/pick_pipes.rs:9:83"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 37–63 of `crates/render/src/pick.rs`. Type the full file in [Step 4 · `pick.rs`](#step-4-cratesrendersrcpickrs).

```rust
--8<-- "laika_viewer/crates/render/src/pick.rs:37:63"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 67–203 of `crates/render/src/pick.rs`. Type the full file in [Step 4 · `pick.rs`](#step-4-cratesrendersrcpickrs).

```rust
--8<-- "laika_viewer/crates/render/src/pick.rs:67:203"
```

- **Unified 5-pipeline pass (`encode_pick_pass`):** Always rasterizes `pipes.mesh` and `pipes.nurbs_surf` (even under `PickFilter::Edges`) so solid faces populate `Depth32Float` inside `0..win.w × 0..win.h` and occlude hidden back edges (`GreaterEqual`), then draws paged `stroke_chunks` (`0..6`), `marker_chunks` (`0..4` `TriangleStrip`), and `nurbs_curve` (`0..6`), copying `win.w × win.h` from `Origin3d::ZERO` with `PICK_ROW_BYTES = 256` (`≤ 4,864 B`).
- **Circular `R = 9 px` tie-break (`decode_pick_window`):** Ignores background `slot == 0` and filtered primitives, requires `distance_px_sq ≤ 81`, and compares `(distance_px_sq, !is_edge)` so closer texels win first and equal-distance ties favor edges over faces.

### Generation-guarded `AsyncPicker` on native & `wasm32` (`crates/render/src/pick_async.rs:98:226`)

Browser WebGPU forbids blocking `Device::poll` waits on the UI thread. `AsyncPicker` decouples pass submission from `map_async` harvesting over a permanent `19×19` tile and `4,864 B` staging buffer, tagging each request with a monotonic generation counter so superseded hovers never overwrite newer clicks.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 98–226 of `crates/render/src/pick_async.rs`. Type the full file in [Step 5 · `pick_async.rs`](#step-5-cratesrendersrcpick_asyncrs).

```rust
--8<-- "laika_viewer/crates/render/src/pick_async.rs:98:226"
```

- **Submit-then-map lifecycle:** `encode_if_pending` writes `pick_crop` and records `encode_pick_pass` onto the frame's `CommandEncoder`, `begin_map_after_submit` initiates `map_async` once `queue.submit` finishes, and `poll_harvest` decodes completed slices while dropping stale `Hover` results whose `inf.generation != self.generation`.

### Instance-array copies: `(EntityId, copy index)` hits (`crates/render/src/pick.rs:65:86`)

An instance array draws each copy as its own row, and the pick shader writes each row's `entity_slot` unchanged. A copy row's slot sets the top bit over its packet row (`COPY_SLOT_TAG | row`, [Tutorial 1](tutorial-one-model.md)), so `decode_pick_window` still finds the closest texel without knowing about arrays, and `PickHit::resolve` maps the tagged slot through the packet's `ArrayRows` to the array's `EntityId` and the copy `index`.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 65–86 of `crates/render/src/pick.rs`. Type the full file in [Step 4 · `pick.rs`](#step-4-cratesrendersrcpickrs).

```rust
--8<-- "laika_viewer/crates/render/src/pick.rs:65:86"
```

- **Where to resolve:** `ViewportTarget::harvest_pick` resolves every `AsyncPicker` harvest against the packet it drew, `Viewer::pick_gpu` resolves synchronous picks, and box and lasso selection read `ScenePacket::pick_target(slot)` row by row ([Tutorial 9](tutorial-nine-ui.md)). An untagged slot resolves to `index: None`, so plain objects keep their hits.
- **Cost:** no shader, texture format or readback change: `Rg32Uint` keeps `(entity_slot, sub_id)`, and `EntityId` slots stay below `2³¹`.

### Offscreen `FrameComposer` snapshots, `256 B` scanline unpack & `tri_sdf` arrows (`crates/render/src/snapshot.rs:63:170`, `209:263`, `crates/render/src/canvas.rs:70:115`, `151:168`)

Headless CLI renders and automated regression tests reuse `FrameComposer::encode_cad_frame` against an offscreen `Rgba8Unorm` texture, while architectural diagram cards rasterize crisp lines, arrowheads, and `ab_glyph` typography directly on the CPU.

![Signed-distance triangle arrowhead rasterization (tri_sdf) and 256-byte padded RGBA8 scanline unpack](../screenshots/tutorials/explain-05-arrow-sdf.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 63–170 of `crates/render/src/snapshot.rs`. Type the full file in [Step 6 · `snapshot.rs`](#step-6-cratesrendersrcsnapshotrs).

```rust
--8<-- "laika_viewer/crates/render/src/snapshot.rs:63:170"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 209–263 of `crates/render/src/snapshot.rs`. Type the full file in [Step 6 · `snapshot.rs`](#step-6-cratesrendersrcsnapshotrs).

```rust
--8<-- "laika_viewer/crates/render/src/snapshot.rs:209:263"
```

- **Kept composers (`snapshot_composer`, `render_scene_on`):** `render_scene_with_options` builds a fresh `FrameComposer` per image; tests that compare settings, such as overlay culling on and off, keep one composer per setting and render through `render_scene_on`, like the live viewer keeps one per viewport.
- **Row-aligned readback (`snapshot.rs`):** WebGPU `copy_texture_to_buffer` requires `bytes_per_row` to be a multiple of `256` (`padded_bpr = (w * 4).div_ceil(256) * 256`); `render_scene_with_options` strips any trailing scanline padding before `encode_rgba_png`. `offscreen_render_arctic_shadows_and_cropped_rg32uint_pick_verify_png` renders a `[0, 0, 110]` `BRep` box in `DisplayStyle::Arctic` to `target/tutorial-05-pick.png`, verifies floor shadow darkening at `(320, 280)` vs `(12, 12)`, and asserts `pick_id_at` returns `Some(EntityId(7))` at `(320, 180)` and `None` at `(8, 8)`.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 70–115 of `crates/render/src/canvas.rs`. Type the full file in [Step 7 · `canvas.rs`](#step-7-cratesrendersrccanvasrs).

```rust
--8<-- "laika_viewer/crates/render/src/canvas.rs:70:115"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 151–168 of `crates/render/src/canvas.rs`. Type the full file in [Step 7 · `canvas.rs`](#step-7-cratesrendersrccanvasrs).

```rust
--8<-- "laika_viewer/crates/render/src/canvas.rs:151:168"
```

- **CPU drafting primitives (`canvas.rs`):** `Canvas::draw_line` samples `0.5 px`-stepped anti-aliased capsules, and `draw_arrow` tucks the shaft `1 px` into a `0.60`-aspect head shaded from signed triangle distance `tri_sdf` (`clamp(0.5 - d, 0.0, 1.0)`).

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

Implements non-blocking `AsyncPicker` over a fixed `19×19` tile and `4,864 B` staging buffer, testing `naga` validation, corner clamping, and filter decoding.

```rust
--8<-- "laika_viewer/crates/render/src/pick_async.rs"
```

### Step 6 · `crates/render/src/snapshot.rs`

Runs `FrameComposer` offscreen, unpacks `256 B`-aligned `RGBA8` rows into PNG bytes, and tests `Arctic` shadows and `19×19` `Rg32Uint` picking.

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

### Step 10 · `crates/render/src/cull_tests.rs`

Renders a `20×20` box field with and without `CullPass`, asserting identical pixels, compacted close-up and full-buffer whole-field draws, and an in-order `90,000`-row multi-block scan.

```rust
--8<-- "laika_viewer/crates/render/src/cull_tests.rs"
```

### Step 11 · `crates/render/src/occlusion_tests.rs`

Builds a `32×32` box wall in front of a `30,870`-box crowd and checks that occlusion keeps every frame byte-identical across views, styles, a section plane and an orbit, while phase 2 draws under a tenth of the frustum survivors.

```rust
--8<-- "laika_viewer/crates/render/src/occlusion_tests.rs"
```

### Step 12 · `crates/render/src/occlusion_history_tests.rs`

Checks that boxes revealed by a pan draw on the first frame, that camera cuts and geometry changes reset history, and that small, sparse or unoccluded scenes skip phase 1.

```rust
--8<-- "laika_viewer/crates/render/src/occlusion_history_tests.rs"
```

### Step 13 · `crates/render/src/tests_realistic.rs`

Checks the `Realistic` style headlessly: the reverse-Z light frustum convention, a box shadow that darkens only the catcher behind it, a sky-lit sphere, zero shadow redraws across an orbit, and byte-identical other styles after a `Realistic` frame, sharing one device without debug labels, which keeps them out of a Vulkan loader race between debug labelling and another test's driver enumeration.

```rust
--8<-- "laika_viewer/crates/render/src/tests_realistic.rs"
```

### Step 14 · `crates/render/src/points_test_util.rs`

Shares the compute point fixtures: Morton-shuffled synthetic clouds, one label-free test device, an offscreen `FrameComposer` frame whose rasterizer can be switched, and statistics readback.

```rust
--8<-- "laika_viewer/crates/render/src/points_test_util.rs"
```

### Step 15 · `crates/render/src/points_cs_tests.rs`

Requires splat, `u64` and forced `u32` compute images to match pixel for pixel at `1 px` and default sizes, with EDL, occluding solids, clipping, hidden rows, highlights, two marker chunks, and picking.

```rust
--8<-- "laika_viewer/crates/render/src/points_cs_tests.rs"
```

### Step 16 · `crates/render/src/points_lod_tests.rs`

Checks level-ordered node tables and chunk-split batches, LOD point counts that shrink with distance within the budget, and frustum-culled batch counters.

```rust
--8<-- "laika_viewer/crates/render/src/points_lod_tests.rs"
```

### Step 17 · `crates/render/src/points_cs_bench.rs`

Times splats against `u64` and `u32` compute rasterization, LOD off and on, on a synthetic octree terrain at `1920×1080` with GPU timestamps (`--ignored`).

```rust
--8<-- "laika_viewer/crates/render/src/points_cs_bench.rs"
```

### Step 18 · `crates/render/src/overlay_test_util.rs`

Builds the overlay fixture (a wall of bricks hiding a crowd of bricks, each with its edges and a CAD point, and NURBS curves in front of and behind the wall) and an offscreen frame that reads back the `128` overlay argument words.

```rust
--8<-- "laika_viewer/crates/render/src/overlay_test_util.rs"
```

### Step 19 · `crates/render/src/overlay_cull_tests.rs`

Checks that chunks never cross a row and cover every overlay once, that frames are byte-identical with culling off, frustum only and frustum plus ink pyramid across `5` views, `5` display styles and a section plane, that the pyramid keeps about the wall's edges, that culling falls back to whole pages when it keeps `7/8`, and that markers stay identical with point clouds and Eye-Dome Lighting.

```rust
--8<-- "laika_viewer/crates/render/src/overlay_cull_tests.rs"
```

### Step 20 · `crates/render/src/scene2_tests.rs`

Renders box fields, instanced `BRep` tori and a wall in front of a crowd as v1 and GPU scene v2 packets in all six display styles, with section planes, `XRay` and occlusion culling on and off, and requires identical pixels; also checks that `unpool` restores the v1 triangles and that shown translucent rows stay in the index buffer.

```rust
--8<-- "laika_viewer/crates/render/src/scene2_tests.rs"
```

### Step 21 · `crates/render/src/scene2_gpu_tests.rs`

Checks that `10,000` instanced boxes store one mesh plus `32 + 112 B` per row, that cluster culling draws fewer triangles than chunk culling behind a wall (occlusion off and on), that picks on instanced rows return the row and its mesh-local triangle, and that a moved row uploads `160 B` and never the pool.

```rust
--8<-- "laika_viewer/crates/render/src/scene2_gpu_tests.rs"
```

### Step 22 · `crates/render/src/lib.rs`

Declares all `56` modules of `laika-viewer-render` and re-exports `FrameComposer`, `EdlPass`, `RowSpan`, GPU picking, diagram, and `cfg`-gated native snapshot APIs.

```rust
--8<-- "laika_viewer/crates/render/src/lib.rs"
```

### Step 23 · `crates/render/src/tests_dirty_rows.rs`

Reads the instance and translation buffers back after range uploads and whole uploads and requires identical bytes, renders `ShadedEdges` and `Realistic` drag frames both ways and requires identical pixels, and counts shadow passes: a selection keeps the cached shadow map, a move redraws it.

```rust
--8<-- "laika_viewer/crates/render/src/tests_dirty_rows.rs"
```

## Run and observe

Check Clippy lints, run all unit and headless GPU tests (writing `target/tutorial-05-pick.png`), and verify `wasm32` compilation:

```sh
cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-render -- --nocapture
cargo check -p laika-viewer-render --target wasm32-unknown-unknown
ls -lh target/tutorial-05-pick.png
```

`chunks_tile_the_index_buffer_in_draw_order_and_stop_at_the_opaque_split` checks CPU chunking, `gpu_culling_draws_fewer_indices_and_leaves_the_picture_unchanged` compares culled and unculled frames byte for byte and reads back both indirect draw pairs, and `multi_block_scan_compacts_rows_in_order_across_scan_slices` checks compacted order across `352` scan blocks:

```sh
cargo xtest -p laika-viewer-render -- cull --nocapture
```

The occlusion tests compare frames with `CullPass::occlusion` on and off byte for byte and read the `128` indirect words back: `args[24]` is the phase-1 depth draw, `args[30]` the frustum survivors, and the compacted pair the phase-2 draw:

```sh
cargo xtest -p laika-viewer-render -- occlusion --nocapture
```

`realistic_box_shadow_darkens_only_the_catcher_behind_it` reads the catcher inside and outside a box's key-light shadow under a validation error scope, and `camera_orbit_reuses_the_cached_shadow_map_and_scene_edits_redraw_it` counts one shadow pass across five orbit frames, then one more for a scene edit and one for a clip plane:

```sh
cargo xtest -p laika-viewer-render -- tests_realistic --nocapture
```

`range_writes_leave_the_same_buffers_as_whole_uploads` applies `40` random row edits, reads both buffers back after each and covers direct range writes, staged range copies and the whole-buffer fallback; `drag_frames_match_whole_uploads_pixel_for_pixel` and `a_selection_keeps_the_shadow_map_and_a_move_redraws_it` check the frames and the `ShadowKey`:

```sh
cargo xtest -p laika-viewer-render -- dirty --nocapture
```

The overlay culling tests render each frame three times (culling off, frustum only, frustum plus ink pyramid) and require identical pixels; `hidden_edges_cost_far_fewer_segments_behind_a_wall` reads the indirect words back and requires identical pixels from both settings, and the pyramid to keep under twice the wall's edges, under half the markers and fewer than half the curves but not none (those in front of the wall stay):

```sh
cargo xtest -p laika-viewer-render -- overlay --nocapture
```

The GPU scene v2 tests render every frame from a v1 packet and from a pooled packet and require identical pixels; `cluster_culling_draws_fewer_triangles_than_chunk_culling` reads both indirect draws back (`259,870` against `311,552` triangles with frustum culling, `238,704` against `325,088` with occlusion), and `ten_thousand_instanced_boxes_store_one_mesh_and_their_rows` asserts the resident bytes:

```sh
cargo xtest -p laika-viewer-render -- scene2 --nocapture
```

The compute point tests render the same clouds with splats, the `u64` path and the forced `u32` WebGPU fallback and require identical pixels; the LOD tests read back the batch and node counters. The benchmark is ignored by default and takes the point counts (millions) and the adapter from the environment:

```sh
cargo xtest -p laika-viewer-render -- points --nocapture
LAIKA_BENCH_POINTS=10,50 LAIKA_BENCH_ADAPTER=nvidia cargo xtest -p laika-viewer-render -- points_benchmark --ignored --nocapture
```

Inspect `target/tutorial-05-pick.png` to verify `Arctic` GTAO creases, 3D floor contact shadows beneath the `[0, 0, 110]` `BRep` cube, and analytical `ribbon.wgsl` edges.

## Predict and try

Predict the outcomes of `crop_clip` Potree splat shifts and `(distance_px_sq, !is_edge)` tie-breaking, then run both targeted tests:

```sh
cargo xtest -p laika-viewer-render -- offscreen_render_arctic_shadows_and_cropped_rg32uint_pick_verify_png --nocapture
cargo xtest -p laika-viewer-render -- pick_wgsl_parses_and_decode_pick_window_resolves_object_edge_and_face_hits --nocapture
```

1. **Cropped Potree splat coordinates (`pick.wgsl:201`):** Because `set_viewport(0, 0, win.w, win.h)` gives `in.clip_pos.xy ∈ [0, win.w] × [0, win.h]`, adding `pick_crop.xy` (`[x0, y0]`) before `floor(...) - in.center` recovers exact full-viewport integer pixel indices.
2. **Lexicographic `(distance_px_sq, !is_edge)` tie-break (`pick_async.rs:258:267`):** Under `PickFilter::Any`, face `sub_id = 11` at `(9, 9)` (`(0, true)`) beats edge `5` at `(12, 9)` (`(9, false)`) on distance first; at equal squared distance `d² = 1`, `(1, false) < (1, true)` selects the edge.

## Question and answer

**Why transform clip coordinates with `crop_clip` into a `19×19` attachment instead of binding a full-viewport `Rg32Uint` texture with `set_scissor_rect(x0, y0, 19, 19)`?**

??? tip "Answer"
    A scissored full-viewport `Rg32Uint` + `Depth32Float` pair still allocates textures proportional to the window resolution and must reallocate whenever the viewport resizes. `crop_clip` maps `[x0, x0 + w] × [y0, y0 + h]` onto `[-c.w, +c.w]²` with identical floating-point rasterization while keeping the pick color, depth, and `4,864 B` staging buffers fixed at `19×19` permanently.

## Validation

Confirm zero warnings from `cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, passing shader, gizmo, decode, `Arctic` PNG + `Rg32Uint` pick, culling, occlusion, `Realistic`, compute point, dirty-row, overlay culling and GPU scene v2 tests (plus the ignored benchmark) from `cargo xtest -p laika-viewer-render`, clean `wasm32-unknown-unknown` compilation, and `Stage 05` verification via `laika-viewer-cli verify-stages`.

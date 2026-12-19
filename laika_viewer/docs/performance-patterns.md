# Small code, bounded work

## Stage animation follows the same ownership

The stage's scene adapter keeps object row identities. `set_placement` writes a changed placement; `set_reveal` changes the row's line fraction and point scale. Colour and hidden state have their own row updates. Rebuild display geometry only when its shape changes. An object row is currently 112 bytes, including four effect floats; all shader and compute consumers must use that layout.

The mathematics painter caches rasterized glyphs by font, glyph ID and pixel size. An atlas overflow clears its packing state and requests another paint; it must not silently leave missing symbols. Stage frame scaling and scene-camera projection are separate responsibilities: changing the slide size must preserve their agreement.

A deck's fonts and YAML are fetched alongside WebAssembly. These are startup optimizations, not proof of steady-state frame performance. Measure the actual device and scene; [phone diagnostics](phone-performance.md) and the [shader probe](debugging.md#probe-a-phone-only-shader-failure) address different failure modes.

## You are building

Use the same design for each extension:

```text
input → named State action → source or view state → changed GPU rows → frame
```

A shorter function is useful when it also removes work or makes ownership clearer. Moving the same work into a generic framework is not a performance improvement.

## Starting point

Every lesson ends at a **checkpoint**, a complete crate under `docs/lessons/<id>/`; the code blocks are included from those crates. The course runs 00 to 37, from an empty project to the maintained viewer.

## Step 1 · Name when the work runs

| When | Existing pattern | Keep out of this path |
|---|---|---|
| Load or geometry edit | `Scene` walks source once and uploads rows | Camera-dependent document copies |
| Scene structure changes | `Hierarchy::refresh` checks `row_revision` | Rebuilding a tree on expand or hide |
| Selection or visibility changes | One named action changes flags | A second hide set or undo cursor |
| Pointer moves | Preview the affected object/control | Kernel history transactions per event |
| Frame | Uniform writes, cached preparation, draw calls | Source tessellation or hierarchy construction |
| Scene release | Drop source handles and upload staging | Strong references held by observer caches |

**READ ONLY — `src/app/layers.rs`, `rows`.** One walk counts all document and type buckets. For N objects and D documents, work is O(N + D), with D counters and six fixed type counters. Building each document's member list merely to count it costs O(D × N) and allocates temporary row vectors.

**READ ONLY — `src/app/hierarchy.rs`, `row_of`.** The outer map chooses the document; the inner map accepts a borrowed `&str`. Looking up a GUID does not need a fresh `Rc<str>`. Keep document identity in the key: different placements can share GUIDs.

## Step 2 · Keep one mutation path

**READ ONLY — `src/state/edit.rs`, `toggle_layer`, and `src/state/panel.rs`, `set_rows_hidden`.** Both document/type controls and hierarchy controls use the same visibility writer. It updates `Scene.hidden`, writes only changed GPU flags, and clears selection only when hiding selected rows.

The target rows are sorted by `layers::of_layer` or `Hierarchy::targets`. That permits binary-search membership checks; a nested linear search can turn a large group action into quadratic work. If another caller supplies rows, preserve this contract.

Do not add an index merely to avoid a short scan. Add one when it avoids repeated expensive work, and name the event that invalidates it.

## Step 3 · Decide whether capacity stays

**READ ONLY — `src/engine/gpu/upload.rs`, `drop_rows`.**

```rust
*v = Vec::new();
```

Assignment drops the old vector and its elements, then leaves an empty vector with no allocation. Upload staging is finished, so retaining capacity has no purpose here.

Use `clear()` for bounded scratch space that will be filled again. It keeps capacity. Drop or replace a vector when the owning scene or operation ends. Do not call `shrink_to_fit` every frame: that turns reuse into allocator work.

For a graph budget, check vertices against the remaining capacity **before** subtracting them to check edges. Saturating subtraction alone does not reject too many vertices when the edge count is zero. If indexing cannot finish a document, omit its entire index and report the limit; a partial group must never pretend to cover all descendants.

## Step 4 · Change the teaching source once

- Explain the principle once, then link later lessons to it.
- Use the existing **You are building → Starting point → Steps → Check → What changed → Try → Questions and answers** structure.
- A new lesson needs the complete wiring, its lifecycle cleanup and an observable check. “Copy the relevant methods” is an orientation guide, not a replayable lesson.
- A lesson edit changes the crate in `docs/lessons/<id>/` and the line ranges its page references. A production-only improvement belongs in a clearly labelled supplement until its lesson crate carries it.
- Keep limitations beside commands: supported geometry, coordinate units, selection scope and memory limits.

## Check

```sh
cargo xtest -j4 --lib
cargo clippy -j4 --lib -- -D warnings
docs/serve.sh build --quiet
```

`docs/serve.sh build` fails on a lesson snippet that points at a missing file; `cargo check` inside `docs/lessons/<id>/` proves that lesson compiles. Neither runs the browser. Native tests do not prove browser interaction; browser checks need a usable WebGPU adapter.

## What changed

Review scope: course structure and runtime source, with focused review of ownership, upload release, frame preparation, editing, selection and panels. The integrated lesson replay matches all 114 maintained runtime/build files. This is not a proof of every shader or geometry algorithm.

Applied: one-pass bucket counts, borrowed hierarchy lookups, one visibility writer, corrected graph capacity checks, and direct staging-vector release. These remove identifiable loops or allocations; no frame-rate improvement is claimed without a benchmark.

Further work needs separate measurements: batch large flag updates into GPU writes and bound retained undo snapshots. The optional editing lessons are now individually replayable. Keep the existing lane and checkpoint machinery rather than introducing another framework.

## Course site weight

Most of the course is highlighted code, so a page weighs what the markup around each token weighs. Each change below was measured on the built site, in the order listed:

| Change | Where | Before → after |
|---|---|---|
| No per-line anchors or line spans | `pymdownx.highlight` in `mkdocs.yml` | all pages 23.95 → 17.06 MB of HTML |
| Whole kernel files on their own pages | `docs/kernel/*.md` | `07-boundaries` 2.01 → 0.35 MB, search index 3.04 → 2.54 MB |
| `.w` and `.n` tokens unwrapped between tags | `docs/hooks/lean_html.py` | all pages 16.94 → 12.53 MB |
| PNG screenshots sized, lazy unless first with no code above | `docs/hooks/lean_html.py` | `command-line-walkthrough` fetches 450 → 133 KB of images before scrolling; lessons 22-32 no longer fetch their end-of-page screenshot (18-91 KB) |
| Build tools and sources not published | `exclude_docs` in `mkdocs.yml` | 226 fewer files, 687 → 461 |

With the CPU slowed 4x in Chrome, `12-picking` (47,534 → 23,848 elements) reaches DOMContentLoaded in 790 ms instead of 1,862 ms, and `07-boundaries` in 332 ms instead of 1,698 ms. The rendered pages stayed pixel-identical and the copy button copies the same text.

- A whole kernel file is a page under `docs/kernel/` with `search: exclude: true`, linked from the lesson; never include it inline.
- The hook unwraps `.n` only because Material paints it in the plain code colour: if `--md-code-hl-name-color` is ever themed, stop unwrapping `.n`. A token next to plain text keeps its span, because one merged text run moves the glyphs after it by 1/64 px.
- SVGs keep no size attribute and load eagerly: a size on a scaled SVG changes how Chrome rasterises it, and an unsized lazy image would move an anchor target.
- Measured and left out: `navigation.instant` (the largest pages show their heading later, and a local build downloads every stylesheet twice) and a Roboto preload (first paint 0.1-0.2 s later on a slow connection).

## Try

On a large local scene, open the panel and repeatedly hide/show a group. Index storage should stay stable until the scene structure changes. Compare a document with many small groups against one flat group; total bucket-counting work should depend on object count, not object count multiplied by group count.

## Questions and answers

**Why keep explicit loops?** Their bounds and allocations are visible. Use an iterator when it avoids a temporary collection or expresses the same operation more clearly.

**Why not rewrite every old lesson?** Its checkpoint is reproducible. Change a lesson when teaching or measured behavior improves, then regenerate and verify that checkpoint.

**Does a memory limit prevent every crash?** No. It bounds the resource it names. Source geometry, history, GPU allocations and browser overhead need separate accounting.

## Full-floor rotation and wheel zoom

Camera movement must not rebuild source geometry. The maintained viewer coalesces input while GPU work is pending, then draws the latest camera pose. Chrome and native builds request high-performance graphics by default. Firefox retains the lower-power preference: on the local Firefox 157 full-floor check, requesting high performance repeatedly lost the driver connection while the same navigation passed at lower power. `?gpu=low`, `?gpu=high` and `?gpu=default` override the preference; default leaves adapter choice to the browser. These are preferences, not a guarantee of a particular adapter. Type `Report` to inspect the actual adapter.

Wheel events now enter the same temporary navigation policy as orbit and pinch. Each nonzero wheel event extends a 200 ms burst. A wheel pose queued behind busy GPU work remains pending until a frame draws it, even if that interval expires. Slow frames can temporarily use plane-based ink visibility and omit outlines; after the burst ends the viewer redraws with exact visibility and returns to idle. Canvas resolution and MSAA remain unchanged. A window blur or lost-pointer event cancels the wheel burst.

A cheaper navigation frame does not prove that full detail is cheap. After changing tiers, the policy waits for one second of timed movement before testing a more expensive tier. Idle time does not count. This bounds repeated expensive retries while still allowing detail to recover when the view becomes cheaper; the final resting frame remains full quality.

An October 7 local native test on Intel RPL-S graphics rendered the 529-object timber-floor fixture at 1200×800, opacity 0.95, for 30 orbit frames: full-quality median 94.4 ms (11 fps), temporary tier 1 median 21.9 ms (46 fps). The ink pass dominated full-quality cost. These measurements describe this local fixture and hardware, not the user's Lenovo. The browser regression separately verifies real wheel input, learned temporary tiers, full-quality restoration and no idle loop; it deliberately advances the timing clock to exercise the policy and is not a speed benchmark.

The actual `wood/examples/templates_vault_4_dome.cpp` output is a second fixture: 800 voussoirs and 2320 contacts. The same local Intel adapter, dimensions, opacity and 30-frame orbit sweep produced these native readback measurements:

| Scene | Earlier full-quality baseline | Current automatic navigation |
| --- | ---: | ---: |
| Timber floor, 529 objects | 94.4 ms / 11 fps | 40.9 ms / 24 fps |
| Vault dome, 800 objects | 42.5 ms / 24 fps | 21.2 ms / 47 fps |

The dome entered tier 1 at frame 4, about 156 ms after its first slow frame. The floor reached tier 1 at frame 3 and tier 2 at frame 6. An earlier dome run without the retry interval repeatedly returned to exact visibility and had a 37.2 ms median despite 12.4 ms temporary frames. These separate runs show why cheap-frame timing alone should not immediately restore the expensive navigation path. They are local observations, include GPU readback and temporarily trade ink visibility detail for responsiveness; they do not establish Lenovo or browser frame rates. The actual Chrome checks verify queued input, full-quality restoration and idle for both fixtures.

The final default Firefox 157 configuration separately passes the same full-floor wheel and orbit checks, full-quality restoration and idle. As in Chrome’s policy regression, the test advances the timing clock to exercise temporary tiers; it does not measure Firefox frame rates.

## GPU frustum culling

`CullPass` ([Tutorial 4](journey/tutorial-four-render.md)) tests `≤ 3072`-index triangle chunks against the view frustum on the GPU. A two-level scan keeps the per-chunk cost flat up to `10⁶` chunks. The scan pass then picks, on the GPU, between drawing the compacted survivors and drawing the original index buffer: compaction costs about `42` drawn indices per visible chunk plus a third of a drawn index per copied index, so it only runs while that stays below the indices it culls. Scenes whose chunks average under `32` indices are not culled at all.

Frame GPU time on a local RTX 4080 Laptop GPU (Vulkan, `1920×1080`, `Shaded`, timestamp queries, median of 50 frames; ranges span repeated runs):

| Scene | View | Culling off | Culling on |
| --- | --- | ---: | ---: |
| `250,000` box rows (`9.0M` indices) | close, `864` indices drawn | 0.52–0.58 ms | 0.08–0.11 ms |
| same | `25%` visible, compacted | 0.56 ms | 0.41 ms |
| same | `55%` visible, full buffer | 0.60 ms | 0.65 ms |
| same | whole scene, full buffer | 0.54–0.61 ms | 0.59–0.68 ms |
| `100,489` box rows (`3.6M` indices) | close / whole | 0.22 / 0.26 ms | 0.07 / 0.31 ms |
| `1,024` rows × `256` boxes (`9.4M` indices, `3,072` chunks) | close, `1.6%` drawn | 0.48–0.54 ms | 0.10–0.11 ms |
| same | `62%` visible, compacted | 0.64 ms | 0.55 ms |
| same | whole scene, full buffer | 0.49–0.56 ms | 0.52–0.60 ms |
| `10⁶` rows × `12` triangles (`36M` indices) | close / whole | 0.85 / 1.32 ms | 0.54 / 1.80–2.07 ms |
| `10⁶` one-triangle rows | any | 0.51–0.53 ms | same (not culled) |

Before the two-level scan and the full-buffer fallback, the `250,000`-row scene took 0.68–0.91 ms close up and 1.39 ms whole, and the dense scene 0.88 ms whole.

Culling pays most for close views and costs about `0.03–0.07 ms` when everything is visible. The exception is about `10⁶` rows whose instance and chunk data (`~160 MB`) exceed the L2 cache: `cs_cull` alone then takes `0.45 ms`, and only hierarchical culling over groups of rows would avoid reading every row. Compare a scene both ways with `SceneGpu::cull.enabled` (`FrameComposer::gpu.cull.enabled = false` draws the full index buffer directly); the picture is identical either way.

## GPU Hi-Z occlusion culling

`OcclusionPass` ([Tutorial 4](journey/tutorial-four-render.md)) adds two-phase Hi-Z occlusion culling for opaque solids on scenes of at least `2²⁰` indices. Phase 1 draws last frame's visible opaque chunks depth-only, a compute pass reduces that depth to a farthest-depth pyramid, and phase 2 keeps the frustum survivors whose box is not behind the pyramid. The base pass then draws the survivors in their original order, so the picture is byte-identical with occlusion on or off. When phase 1 would cost more than it culls, the GPU turns occlusion off and the CPU, reading that decision back a few frames later, records frustum culling only plus a learning frame every eighth frame.

Frame GPU time on a local RTX 4080 Laptop GPU (Vulkan, `1920×1080`, `Shaded`, timestamp queries around `encode_cad_frame`, median of 96 frames; the occlusion column's mean includes learning frames):

| Scene | View | No culling | Frustum | Frustum + occlusion | Indices drawn (frustum → occlusion) |
| --- | --- | ---: | ---: | ---: | ---: |
| `240,000`-brick running-bond assembly (`8.6M` indices) | outside, oblique | 1.26 ms | 1.05 ms | 0.57 ms | `8.64M` → `0.96M` |
| same | outside, front | 0.77 ms | 0.89 ms | 0.33 ms | `8.64M` → `0.24M` |
| `250,000` box rows (`9.0M` indices) | whole scene | 0.55 ms | 0.69 ms | 0.70 ms (mean 0.71) | off: does not pay |
| same | close | 0.53 ms | 0.10 ms | 0.10 ms (mean 0.11) | `864` (off) |
| same | grazing | 0.55 ms | 0.69 ms | 0.69 ms (mean 0.71) | off: does not pay |
| `1,024` rows × `256` boxes (`9.4M` indices) | whole scene | 0.55 ms | 0.58 ms | 0.58 ms (mean 0.59) | off: does not pay |
| same | close | 0.48 ms | 0.07 ms | 0.07 ms (mean 0.08) | `3,072` (off) |

In the brick views, phase 1, the pyramid and phase 2 take `0.27–0.45 ms` and the color pass `0.05–0.12 ms`. Where occlusion does not pay, a normal frame costs `0.004–0.005 ms` more than frustum culling alone and a learning frame `0.08–0.17 ms` more, `0.01–0.02 ms` averaged over eight frames.

One box per `≤ 3072`-index chunk limits what the pyramid can hide: a large chunk projects to a large rectangle and tests against a coarse mip, where any gap to the background (`0`) keeps it visible. Grids of small, separated boxes, seen whole or at a grazing angle, therefore stay on frustum culling. Compare both ways with `SceneGpu::cull.occlusion = false`, which keeps frustum culling.

## Overlay culling

Creases, edges, CAD points and NURBS curves are drawn after the solids, against final depth, and were drawn whole every frame: `170,986` strokes on the timber floor cost `7.6 ms` of an Intel iGPU frame even when most lie behind boards or off screen. `SceneGpu::encode_overlay_cull` ([Tutorial 4](journey/tutorial-four-render.md), `overlay_cull.rs`, `overlay_cull.wgsl`) now culls chunks of `≤ 64` items of one row against the pixel-padded frustum and an *ink pyramid* of the current depth, compacts the kept ids per slot (kind and `128 MiB` page), and the stroke, marker and curve passes pull them with `draw_indirect`. The ink pyramid is built from depth minus the most `plane_z` can extrapolate across a pixel, so a chunk is dropped only when every fragment it could produce would fail the ribbon's or marker's own depth test: frames are byte-identical with culling off, frustum only, or frustum plus pyramid (`overlay_cull_tests.rs`, engine `tests_overlay_cull.rs`). A slot that keeps at least `7/8` of its items draws its whole page instead.

The CPU decides per frame whether culling can pay. It skips scenes under `8,192` overlay items and, from each row's overlay box in world space, frames where every row is inside the view; it builds the pyramid only when solids write depth (not `Wireframe` or `XRay`, opacity `≥ 0.999`) and at least `32,768` items meet the frustum. Markers are culled before the point pass (not while cloud points take the compute path), strokes and curves after it. Picking keeps its full draws.

GPU time at `1920×1080`, `ShadedEdges`, median of 60 frames with the four settings interleaved each frame; frame is `encode_cad_frame`, ink is the strokes-and-curves cull plus the overlay pass recorded once more after it:

| Adapter | Scene | View | Off: frame / ink | Frustum | Frustum + ink pyramid | Shipped thresholds | Strokes + curve segments drawn (off → shipped) |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| RTX 4080 Laptop (Vulkan) | timber floor (`654` rows, `170,986` items) | whole | 0.403 / 0.316 ms | 0.430 / 0.343 | 0.445 / 0.354 | 0.445 / 0.354 | `170,986` → `137,934` |
| same | same | low, outside | 0.288 / 0.231 | 0.288 / 0.231 | 0.265 / 0.207 | 0.265 / 0.206 | → `110,353` |
| same | same | close | 0.244 / 0.187 | 0.089 / 0.034 | 0.115 / 0.058 | 0.089 / 0.034 | → `4,060` |
| same | vault dome (`dome.pb`, `1,600` rows, `25,280` items) | whole / low / close | 0.151 / 0.159 / 0.206 | 0.151 / 0.159 / 0.217 | 0.206 / 0.205 / 0.232 | 0.151 / 0.159 / 0.217 | → `25,280` / `25,280` / `10,584` |
| same | demo vault (`10` rows, `1,355` items) | any | 0.051–0.052 | 0.052–0.071 | 0.096–0.098 | 0.051–0.052 | not culled |
| Intel RPL-S iGPU (Vulkan) | timber floor | whole | 8.399 / 7.586 | 8.456 / 7.635 | 7.968 / 7.107 | 7.962 / 7.114 | → `137,934` |
| same | same | low, outside | 8.291 / 7.671 | 8.293 / 7.667 | 6.536 / 5.856 | 6.526 / 5.854 | → `110,353` |
| same | same | close | 4.286 / 4.033 | 0.479 / 0.209 | 0.889 / 0.627 | 0.468 / 0.209 | → `4,060` |
| same | vault dome | whole / low / close | 2.654 / 2.847 / 4.504 | 2.655 / 2.847 / 4.331 | 3.057 / 3.002 / 3.874 | 2.653 / 2.847 / 4.330 | → `25,280` / `25,280` / `10,584` |
| same | demo vault | any | 0.320–0.587 | 0.328–0.589 | 0.750–1.277 | 0.321–0.588 | not culled |

`Arctic` moves the same amounts: the close timber floor drops from `0.522` to `0.369 ms` per frame on the RTX 4080 and from `8.51` to `4.69 ms` on the Intel iGPU. The cull, scan and compaction cost about `0.015–0.03 ms` on the RTX 4080 and the ink pyramid about `0.03–0.045 ms` more; on the Intel iGPU the pyramid costs about `0.4–0.7 ms`, which is why it waits for `32,768` items in view. Two cases do not pay and are not hidden by the thresholds: the whole timber floor on the RTX 4080, where the pyramid removes `19%` of the strokes but costs `0.04 ms` more than it saves, and the close vault dome, where frustum culling keeps `42%` and costs `0.01 ms` on the RTX 4080; the pyramid would have cut that view to `980` items, a saving only on the Intel iGPU. Thin strokes and wide chunks bound what the pyramid can hide: a chunk's rectangle tests against a coarse mip, and any background or nearer-edge gap under it keeps the chunk.

Compare both ways with `SceneGpu::overlay.enabled = false` (no culling) or `overlay.occlusion = false` (frustum only); `overlay.min_items` and `overlay.hzb_min_items` hold the thresholds. Reproduce with `LAIKA_BENCH_ADAPTER=nvidia LAIKA_BENCH_PB=path/to/dome.pb cargo xtest -p laika-viewer-engine -- bench_overlay_culling --ignored --nocapture`. Cloud points on the compute path (`points_box.wgsl` `box_occluded()`) are not yet tested against the pyramid.

## Realistic display style

`Realistic` ([Tutorial 4](journey/tutorial-four-render.md)) adds three costs to `Shaded`: a one-off image-based-lighting bake (`43` small passes on the first `Realistic` frame, never repeated), a heavier `fs_pbr` fragment (`9` comparison taps plus three filtered texture reads per pixel), and the GTAO pass it shares with `Arctic`. The `2048²` key-light shadow map is cached: it is redrawn only when the placement revision (a row moved or changed visibility), geometry revision, scene bounds, anchor, light direction or clip planes change, so orbiting, panning, zooming, selecting, hovering and recolouring draw no shadow casters at all. Its light frustum is fitted to the scene box, not the camera, so a cached map never shimmers.

Frame GPU time on a local RTX 4080 Laptop GPU (Vulkan, `1920×1080`, timestamp queries around `FrameComposer::encode_cad_frame`, median of 50 orbit frames; ranges span three runs while the GPU clock moved):

| Scene | `Shaded` | `Arctic` | `Realistic`, orbit | `Realistic`, edit every frame |
| --- | ---: | ---: | ---: | ---: |
| `250,000` box rows (`3.0M` triangles) | 0.75–1.00 ms | 0.97–1.31 ms | 1.08–1.43 ms | 1.64–1.99 ms |
| `40,000` bricks, running bond, `40` courses (`0.48M` triangles) | 0.21–0.29 ms | 0.39–0.55 ms | 0.88–1.24 ms | 1.44–1.96 ms |
| `400` Stanford bunnies (`2.0M` triangles) | 0.44–0.57 ms | 0.66–0.85 ms | 0.71–0.89 ms | 0.99–1.25 ms |

The "edit every frame" column bumps the packet revision each frame, which forces the shadow pass: it draws every opaque triangle once more into a depth-only target, `0.3–0.6 ms` here. The shadow pass does not reuse the camera's culled chunks, because a caster outside the view can still throw a shadow into it; a light-space cull would change `cull.rs` and is not done. On the CPU the scene bounds follow the changed rows only (see [Dirty instance rows](#dirty-instance-rows)); `Arctic` still recomputes its floor footprint over every visible row after a move. The brick wall costs the most per pixel because it covers much of the screen with lit, shadowed faces; scenes with fewer covered pixels stay close to `Arctic`.

## Compute point rasterization

`PointRaster` ([Tutorial 4](journey/tutorial-four-render.md)) draws cloud points with compute shaders (Schütz, Kerbl & Wimmer 2021): each point performs one `atomicMax` on a `(depth << 32) | index` key per covered pixel, and a full-screen pass resolves the winners into colour and depth. Browsers without 64-bit atomics run the same key as a `u32` depth pass followed by an id pass. GPU LOD selects octree nodes by projected spacing (`1 px`) within a `12M`-point budget. A compaction pass then keeps the visible `128`-point batches, so the raster dispatch skips the culled ones.

Whole-frame GPU time on a synthetic `200 m` terrain quadtree (`16,384`-point Morton-shuffled nodes) seen whole from `260 m`. Measured at `1920×1080`, `Shaded`, EDL `0.25`, with timestamp queries around `encode_cad_frame`; each value is the median of 20 frames (NVIDIA) or 10 frames (Intel). About `99.5%` of the points lie in the view. Size `1 px` is `point_size = 0.25` (one pixel per point); the default `point_size = 1.0` covers a `5`-pixel cross.

| Adapter | Points | Size | Splats | Compute `u32` | Compute `u64` | `u32` + LOD | `u64` + LOD |
| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: |
| RTX 4080 Laptop (Vulkan) | `10M` | `1 px` | 7.3 ms | 1.0 ms | 0.62 ms | 0.40 ms | 0.33 ms |
| same | `10M` | default | 5.6 ms | 1.3 ms | 0.78 ms | 0.54 ms | 0.38 ms |
| same | `50M` | `1 px` | 28.3 ms | 4.2 ms | 2.4 ms | 0.58 ms | 0.48 ms |
| same | `50M` | default | 32.2 ms | 5.6 ms | 3.1 ms | 0.71 ms | 0.52 ms |
| same | `100M` | `1 px` | 65.8 ms | 7.9 ms | 4.3 ms | 0.79 ms | 0.64 ms |
| same | `100M` | default | 92.9 ms | 10.9 ms | 5.8 ms | 0.91 ms | 0.68 ms |
| Intel RPL-S iGPU (Vulkan, no `u64` atomics) | `10M` | `1 px` | 83.6 ms | 27.8 ms | — | 10.3 ms | — |
| same | `10M` | default | 100.7 ms | 53.3 ms | — | 19.0 ms | — |
| same | `50M` | `1 px` | 402.6 ms | 125.0 ms | — | 12.1 ms | — |
| same | `50M` | default | 518.1 ms | 230.4 ms | — | 20.4 ms | — |

With LOD on, `2.75M` points (`168` nodes) are selected in this view at every cloud size, so frame time stops growing with the cloud. The `u64` path runs at about half the `u32` cost, because the fallback projects every point twice. Without LOD, the RTX 4080 runs `7–16×` faster than splats on the `u64` path and `4–9×` faster on the `u32` path. The Intel iGPU's `u32` path runs `2–3×` faster than splats. On the Intel adapter the `100M` run was killed by its `10 GiB` memory cap: the integrated GPU's buffers live in system memory, so this row was not measured. Reproduce with `LAIKA_BENCH_POINTS=10,50,100 cargo xtest -p laika-viewer-render -- points_benchmark --ignored --nocapture` (`LAIKA_BENCH_ADAPTER=intel` selects the iGPU). `PointRaster::mode` or `LAIKA_POINT_RASTER=splat|compute64|compute32` forces a path. The compute path keeps a packed `12 B` position copy per point in addition to the `32 B` marker (`1.2 GB` extra for `100M` points), and a `w × h × 8 B` pixel buffer (`16.6 MB` at `1920×1080`).

## Dirty instance rows

A drag, a click or a layer toggle changes a few of the scene's instance rows, yet each of them used to rewrite every `112 B` `InstanceRow` and `16 B` translation on the CPU and upload all of them (`12.2 MiB` per frame at `100,000` rows). Edits now mark the rows they change ([Tutorial 6](journey/tutorial-six-document.md), `dirty.rs`): `place_xforms` and `place_node_xform` mark a moved row together with every row below it in the session tree and keep the cached world rows exact; `touch_rows` and `touch_entities` mark hidden and recoloured rows; selection, hover and layer lamps are compared with the state the packet last showed, so a click needs only `touch_flags()`. `refresh_packet_instances` (`refresh.rs`) rewrites only the marked rows and hands their coalesced `[start, end)` ranges to `SceneGpu::upload`, which writes those byte ranges of the instance and translation buffers ([Tutorial 4](journey/tutorial-four-render.md), `dirty_rows.rs`): up to `4` ranges with one `write_buffer` each, more through one staging write and one GPU copy per range.

Everything else refreshes the whole packet as before: undo and redo, `Session` edits made outside the tracked calls, structure and geometry changes, `bump_instance_revision()`, a packet that did not come from the previous refresh, and more dirty rows than `max(rows / 8, 64)`. That cap is measured: a scattered dirty row costs about `0.5 µs` (`1,000` rows in `0.52 ms`) against `70 ns` per row of the whole pass, so the whole pass wins beyond about one row in eight. On the GPU a range costs about as much as `64` rows (`~1.6 µs` against `~19 ns`), so ranges closer than `64` rows are joined and the whole buffer is written once the ranges' rows plus `64` per range reach the row count. A translucent row that changes visibility still rebuilds the packet, because the translucent index range is sorted.

The solid scene box and `solid_min_z_mm` live in a binary tree of `8`-row boxes (`SolidBlocks`): a changed row re-reduces its leaf and `log₂` of the leaf count parents, and the root equals one pass over every row, also when a moved row shrinks the box. `ScenePacket::placement_revision` advances only when a row moved or changed visibility; the `Realistic` scene bounds, the shadow-map key and the `Arctic` footprint are keyed by it, so selection, hover and colour edits keep the cached shadow map. GPU occlusion history still resets only on a geometry upload.

Median of 30 frames on a local RTX 4080 Laptop GPU (Vulkan, Linux, one-triangle instance rows in groups and layers of `10,000`, `CARGO_PROFILE_DEV_OPT_LEVEL=2`). CPU is the edit plus `refresh_packet_instances`; upload is `SceneGpu::upload` until the queue is idle; bytes are the instance and translation bytes written (before: every row on every change); a drag frame is edit, refresh, upload and `encode_cad_frame` at `1920×1080`, submitted and waited for:

| Rows | Edit | CPU before | CPU after | Upload before | Upload after | Bytes before | Bytes after |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `100,000` | drag one object | 7.08 ms | 0.002 ms | 2.02 ms | 0.04 ms | 12.2 MiB | 128 B |
| same | drag a selection of `1,000` | 7.63 ms | 0.81 ms | 2.08 ms | 1.58 ms | 12.2 MiB | 125 KiB |
| same | select / deselect one | 7.73 ms | 0.002 ms | 2.02 ms | 0.04 ms | 12.2 MiB | 128 B |
| same | hide / show a `10,000`-row layer | 5.99 ms | 1.19 ms | 2.01 ms | 0.49 ms | 12.2 MiB | 1.2 MiB |
| same | move a group of `10,000` children | 122.9 ms | 4.47 ms | 4.23 ms | 0.58 ms | 12.2 MiB | 1.2 MiB |
| same | drag frame, `Shaded` / `Realistic` | 19.9 / 31.6 ms | 1.01 / 5.83 ms | | | | |
| `1,000,000` | drag one object | 66.9 ms | 0.03 ms | 37.1 ms | 0.29 ms | 122 MiB | 128 B |
| same | drag a selection of `1,000` | 61.0 ms | 1.32 ms | 37.0 ms | 2.74 ms | 122 MiB | 125 KiB |
| same | select / deselect one | 76.5 ms | 0.01 ms | 37.9 ms | 0.11 ms | 122 MiB | 128 B |
| same | hide / show a `10,000`-row layer | 71.9 ms | 9.05 ms | 73.9 ms | 1.90 ms | 122 MiB | 1.2 MiB |
| same | move a group of `10,000` children | 1,639 ms | 6.85 ms | 81.6 ms | 1.90 ms | 122 MiB | 1.2 MiB |
| same | drag frame, `Shaded` / `Realistic` | 191 / 299 ms | 5.73 / 79.3 ms | | | | |

"Before" is `origin/main` at `ac241d00` running the same benchmark with `bump_instance_revision()` in place of the new marking calls (its group move sets the group transform with `Session::set_xform`, which made the next refresh recompute every world row). The `Realistic` drag frame at `1,000,000` rows is the shadow map: a moved row must redraw it, and the depth-only pass draws every opaque row. Hiding a layer scanned every record for the layer's rows; the layer row index below removes that scan. Reproduce with `CARGO_PROFILE_DEV_OPT_LEVEL=2 LAIKA_BENCH_ROWS=100,1000 cargo xtest -p laika-viewer-doc -- rows_benchmark --ignored --nocapture`.

## Instance arrays

An instance array is one record and one session object drawn at `N` copy transforms ([Tutorial 6](journey/tutorial-six-document.md), `array.rs`). Its copies still take one packet row each, after every record row, so each copy keeps its own transform, colour, visibility, highlight and pick slot; they share the record's cached batch, so a copy costs the same packet vertices as a plain copy today. What an array saves is the per-object document state: no record, guid, session object or session-tree node per copy, only `128 B` of transform (colour, hidden and name columns stay empty until a copy sets one).

Median of 30 edits, local laptop (Linux, `CARGO_PROFILE_DEV_OPT_LEVEL=2`), one-triangle copies on a grid. Plain copies are session instances of one definition loaded with `load_session`, the cheapest plain form; the array is `add_instance_array_from`. Load is building the document; packet is `build_scene_packet`; memory is the resident-set growth during each step, measured in a fresh process per kind; select and move are the edit plus `refresh_packet_instances`:

| Copies | Kind | Load | Packet | Document memory | Packet memory | Select one copy | Move one copy |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `100,000` | plain records | 631 ms | 386 ms | 223 MiB | 117 MiB | 0.001 ms | 0.001 ms |
| same | one array | 16 ms | 151 ms | 14 MiB | 49 MiB | 0.001 ms | 0.001 ms |
| `1,000,000` | plain records | 8,457 ms | 4,122 ms | 2,253 MiB | 891 MiB | 0.001 ms | 0.001 ms |
| same | one array | 140 ms | 1,497 ms | 122 MiB | 457 MiB | 0.001 ms | 0.001 ms |

Selecting or moving one copy marks one row in both forms, so both stay at the dirty-row floor. The packet saving comes from the per-row work an array skips (no session lookup, colour resolution or world-row walk per copy), not from fewer vertices.

**Layer row index.** A layer toggle used to scan every record for the layer's rows. `LayerRows` (`layer_rows.rs`) keeps each layer's record rows as coalesced ranges plus its arrays, appended by `register_object` as objects arrive and rebuilt once after other structure changes. Hiding and showing a `10,000`-row layer in the `1,000,000`-row dirty-row scene (edit plus refresh, median of 30):

| Rows | Record scan (before) | Layer index (after) |
| ---: | ---: | ---: |
| `1,000,000` | 7.66 ms | 1.46 ms |

The remaining `1.46 ms` is rewriting the layer's `10,000` rows. Reproduce each table in its own process: `CARGO_PROFILE_DEV_OPT_LEVEL=2 LAIKA_BENCH_COPIES=100,1000 cargo xtest -p laika-viewer-doc --lib -- --ignored --nocapture --exact array_bench::plain_copies_benchmark` (then `array_bench::array_copies_benchmark`), and `LAIKA_BENCH_ROWS=1000 … --exact array_bench::layer_toggle_benchmark`.

## GPU scene v2: pooled meshes and cluster culling

GPU scene v2 ([Tutorial 4](journey/tutorial-four-render.md), [Tutorial 6](journey/tutorial-six-document.md)) stores each tessellation once in a `MeshPool` of Morton-ordered clusters (`≤ 128` triangles, `≤ 255` vertices), gives every row a `32 B` `InstanceCull` beside its `112 B` `InstanceRow`, culls rows and then `(row, cluster)` pairs on the GPU (frustum or two-phase Hi-Z), and draws the survivors with vertex pulling. v1 keeps one copy of the mesh per row and culls `3072`-index chunks.

`bench_gpu_scene_v2` (`crates/engine/src/bench_scene2.rs`, `--ignored`) at `1920×1080`, release build (`opt-level = "z"`), medians of `30` frames timed with GPU timestamps, `ShadedEdges` and `Shaded`, culling and occlusion on. Bricks are `20` running-bond walls of `200 × 60` `215 × 102.5 × 65 mm` boxes (`240,000` session instances of one definition); `10⁶` rows are one-triangle instances of one definition; the floor is `assets/scenes/view_floor.pb` (`654` rows, `421` distinct meshes). "One moved object" is the bytes a one-row move uploads.

| Scene | Packet | Build (CPU) | Upload (CPU) | Full upload | Resident mesh + cull scratch | One moved object |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| `240k` bricks | v1 | 1003 ms | 207 ms | 194.1 MiB | 320.0 + 64.0 MiB | 128 B |
| | v2 | 872 ms | 69 ms | 36.6 MiB | 8.0 + 64.0 MiB | 160 B |
| `10⁶` rows | v1 | 4051 ms | 199 ms | 202.2 MiB | 144.0 + 0.0 MiB | 128 B |
| | v2 | 3576 ms | 236 ms | 152.6 MiB | 32.0 + 32.0 MiB | 160 B |
| timber floor | v1 | 6 ms | 6 ms | 5.1 MiB | 6.0 + 2.0 MiB | 128 B |
| | v2 | 20 ms | 2 ms | 3.5 MiB | 5.2 + 2.0 MiB | 160 B |

CPU columns are from the RTX 4080 Laptop run (Intel run within `±10 %`). v1's "cull scratch" for the bricks is `CullPass`'s chunk buffers; `10⁶` rows sit under its occlusion threshold.

| Scene, view | Style | RTX 4080 Laptop v1 | v2 | Intel RPL-S iGPU v1 | v2 |
| --- | --- | ---: | ---: | ---: | ---: |
| `240k` bricks, oblique | Shaded | 2.800 ms | **2.676 ms** | 58.469 ms | **56.793 ms** |
| | ShadedEdges | 3.462 ms | **3.317 ms** | 109.548 ms | **107.540 ms** |
| `240k` bricks, front | Shaded | 1.303 ms | **1.179 ms** | 28.714 ms | **27.515 ms** |
| | ShadedEdges | 1.931 ms | **1.808 ms** | 56.408 ms | **55.185 ms** |
| `10⁶` rows, fitted | Shaded | 5.499 ms | 5.250 ms | **83.728 ms** | 84.677 ms |
| | ShadedEdges | 5.839 ms | 5.695 ms | **184.112 ms** | 184.882 ms |
| timber floor, fitted | Shaded | 1.794 ms | 1.675 ms | **4.529 ms** | 4.568 ms |
| | ShadedEdges | 1.743 ms | 1.666 ms | **7.973 ms** | 8.010 ms |

- **Where v2 wins:** the bricks, on both GPUs: `−2 %` to `−10 %` frame time, `40×` less resident mesh, `5×` less to upload and `3×` faster upload. Cluster occlusion also hides more than chunk occlusion: behind the test wall of `scene2_gpu_tests.rs` it draws `238,704` triangles where v1 draws `325,088` (`259,870` against `311,552` with frustum culling only).
- **Where it loses:** the Intel iGPU draws the `10⁶` one-triangle rows and the floor about `1 %` slower (vertex pulling reads the draw list, the cluster and the vertex where v1 fetches one `24 B` vertex; neither scene can use per-frame culling), and the floor's pooled build costs `+14 ms` of CPU. RTX 4080 frame times under `2 ms` vary by `±15 %` between runs.
- **Default:** `SceneV2::Auto` pools a packet only when per-frame GPU culling pays (`chain_pays`: `≥ 2²⁰` indices and `≥ 32` indices per `(row, cluster)` pair). It picks v2 for the bricks and v1 for the floor and the `10⁶` rows, so the default wins or ties in every row above; Auto records the opaque rows during the v1 build and pools them only when culling can pay, so its packet build costs what v1's does (floor `6 ms`, bricks `1025 ms` against v1's `1012 ms` and forced v2's `887 ms`, `10⁶` rows `3762 ms`). `LAIKA_SCENE_V2=1` forces v2 (for the memory saving), `0` forces v1.
- **Moves:** one moved object uploads its `112 B` row, `16 B` translation and `32 B` `InstanceCull` (`160 B`) and never vertices; the pool is uploaded only on geometry changes.

Reproduce: `LAIKA_BENCH_ADAPTER=nvidia cargo test --release -p laika-viewer-engine --target x86_64-unknown-linux-gnu --lib bench_gpu_scene_v2 -- --ignored --nocapture` (`intel` for the iGPU; `LAIKA_BENCH_FRAMES` sets the frame count).

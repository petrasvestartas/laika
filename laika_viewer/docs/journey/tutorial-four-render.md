# Tutorial 4 · WebGPU Reverse-Z studio passes, analytical edge anti-aliasing, Potree EDL splats, CPlane grid and Arctic GTAO

## Goal

Build the `36` core modules and `29` WGSL shader files of `laika-viewer-render` (`66` files) orchestrated by `FrameComposer` for GPU frustum- and Hi-Z occlusion-culled, camera-rebased Reverse-Z solids whose instance rows upload only the byte ranges an edit changed, GPU scene v2 instanced meshes stored once and culled per row and per cluster with vertex pulling, the image-based-lit `Realistic` style with a cached key-light shadow map, compute-shader point rasterization with GPU octree LOD, vertex-shader NURBS surfaces and curves, `128 MiB`-paged `TriangleStrip` Potree EDL splats, analytical pixel-square edge ribbons culled against the frustum and an ink pyramid of the final depth, multi-plane `R16Float` section caps, the `123`-line `CPlane` grid, `Arctic` GTAO, and the `4×` MSAA Gumball.

![McNeel Rhino3D-style Arctic GTAO crease and floor contact shadows over a bicubic NURBS wave canopy, revolved NURBS vessel, cylindrical BRep columns, and finite CPlane grid](../screenshots/tutorials/t04.png)

> **Preview note:** [Tutorial 5](tutorial-five-picking.md) adds offscreen `RGBA8` PNG readback (`target/tutorial-05-pick.png`) and cropped `19×19` `Rg32Uint` GPU picking; [Tutorial 8](tutorial-eight-commands.md) and [Tutorial 9](tutorial-nine-ui.md) drive these passes interactively.

## How it works

`RenderDevice` clamps buffer limits to `256 MiB` for native and browser WebGPU parity, `write_or_grow_buf` and `sync_vbo_chunks` update fitting GPU buffers in place (`≤ 128 MiB` per VBO chunk), and `FrameComposer::encode_cad_frame` records a compute cull stage and a 6-stage Reverse-Z frame graph over one color target and one `Depth32Float` attachment cleared to `0.0` (`CompareFunction::GreaterEqual`, `z_ndc = 1.0` near, `0.0` far):

- **Stage 0 (`CullPass::encode`, compute):** Tests every `≤ 3072`-index triangle chunk against the camera frustum and scans the visible counts per `256`-chunk block (`cull.wgsl` `cs_cull`), scans the block sums and chooses between compacted and full-buffer `DrawIndexedIndirect` pairs (`cs_scan`), and compacts the surviving indices in draw order (`cs_compact`). On large opaque scenes `SceneGpu::encode_cull` first draws last frame's visible opaque chunks depth-only, reduces that depth to a farthest-depth pyramid (`hzb.wgsl`), and keeps only the frustum survivors the pyramid cannot hide (`occlusion.wgsl`). A pooled packet (GPU scene v2) adds a second chain for its opaque rows: rows, then `(row, cluster)` items, are culled and scanned, and `cs_expand` writes the surviving triangles as indices that `vs_pull` resolves through the shared `MeshPool` (`scene2*.wgsl`, `pull.wgsl`).
- **Stage 1 (`SceneGpu::draw_base_pass` + `NurbsGpuPass::draw_surfaces`):** Clears color and `Depth32Float` (`0.0`), draws the `123`-instance `CPlane` grid (`grid.wgsl`, `depth_write = false`), draws the compacted `mesh.wgsl` opaque then translucent triangles with `draw_indexed_indirect`, and evaluates rational NURBS surfaces directly in `nurbs_surf.wgsl` (`draw(0..6, 0..opaque_q)` then `opaque_q..total_q`).
- **Stage 2 (`SectionPass::encode_caps`):** Accumulates `-1/+1` closed-solid ray crossings per active clip plane (`0..6`) into offscreen `R16Float` `counts_tex` (`clip.wgsl` `vs_count`/`fs_count`), then resolves hatched caps (`fs_cap`) with `@builtin(frag_depth) = z_ndc` into `Depth32Float` before ambient occlusion runs.
- **Stage 3 (`SsaoPass::encode`):** Detaches hardware depth so `ssao.wgsl` reads `Depth32Float` at `@group(0) @binding(0)`, evaluating DPR-scaled `R8Unorm` Jimenez GTAO (`z > 0`), `24`-tap (`8×3`) 3D floor contact shadows (`z ≤ 0`), bilateral `ping` → `pong` filtering, sky `discard`, and exterior (`zc ≤ 0`) silhouettes, shrinking `ping`/`pong` to `16×16` (`512 B`) via `release_if_idle` when inactive.
- **Stage 4 (`EdlPass::encode` via `SectionPass::encode_points_edl`):** Draws `4`-vertex `TriangleStrip` (`0..4`) `MarkerDot` chunks directly into the main pass when Eye-Dome Lighting is off (`edl ≤ 10⁻⁴` or `!has_point_cloud()`, shrinking `cloud_*_tex` to `4×4`), or into isolated `cloud_color_tex` + `cloud_depth_tex` followed by scale-invariant logarithmic `fs_edl`. Cloud points of `≤ 1 px` instead take the compute path (`PointRaster::encode`): GPU LOD selects octree nodes, `cs_compact` keeps visible `128`-point batches, the raster keeps the nearest point per pixel with `atomicMax`, and `fs_resolve` writes colour and `frag_depth` where the splats would have.
- **Stage 5 (`SceneGpu::encode_overlay_pass` + `NurbsGpuPass::draw_curves`):** Detaches hardware depth and reuses a cached `depth_bg` bind group (`scene_depth`), drawing paged `9`-vertex `ribbon.wgsl` strokes and shader-evaluated `nurbs_curve.wgsl` curves against 2-tap screen-affine plane depth (`plane_z`). On scenes with `≥ 8,192` overlay items, `SceneGpu::encode_overlay_cull` first culls `≤ 64`-item stroke, marker and curve chunks against the frustum and an ink pyramid of the final depth (markers before Stage 4, strokes and curves after it), and the draws pull the kept ids with `draw_indirect`.
- **Stage 6 (`SceneGpu::draw_gizmo_pass`):** Renders the 13-handle 3D Gumball (`gizmo.wgsl`) into a tightly cropped, `64 px`-aligned `4× MSAA` sub-tile (`2×`-supersampled where it fits) with private `Depth32Float` (`Clear(0.0)`), then composites the resolved tile over the viewport.

`DisplayStyle::Realistic` keeps the same graph: `RealisticPass::prepare` bakes the studio IBL once and redraws the `2048²` key-light shadow map only when its `ShadowKey` changes, both after Stage 0, and Stage 1 draws the shadow catcher and `pbr.wgsl` solids in place of `mesh.wgsl`.

![6-stage WebGPU frame attachment and Reverse-Z Depth32Float evolution](../screenshots/tutorials/explain-04-render.png)

## Prerequisites and owned files

Requires [Tutorial 2](tutorial-two-geometry.md) (`OrbitCamera`, `CPlane`, `Gizmo`) and [Tutorial 3](tutorial-three-mesh.md) (`GpuVertex`, `InstanceRow`, `StrokeSegment`, `MarkerDot`, `NurbsGpuTable`, `AnchorRebase`). This chapter owns **67 files** in `crates/render/`:

1. `crates/render/Cargo.toml`
2. `crates/render/src/device.rs`
3. `crates/render/src/shaders/common.wgsl`
4. `crates/render/src/shaders/ribbon_aa.wgsl`
5. `crates/render/src/shaders/mesh.wgsl`
6. `crates/render/src/shaders/nurbs_surf.wgsl`
7. `crates/render/src/shaders/nurbs_curve.wgsl`
8. `crates/render/src/shaders/ribbon.wgsl`
9. `crates/render/src/shaders/point.wgsl`
10. `crates/render/src/shaders/grid.wgsl`
11. `crates/render/src/shaders/clip.wgsl`
12. `crates/render/src/shaders/ssao.wgsl`
13. `crates/render/src/shaders/gizmo.wgsl`
14. `crates/render/src/shaders/cull.wgsl`
15. `crates/render/src/shaders/hzb.wgsl`
16. `crates/render/src/shaders/occlusion.wgsl`
17. `crates/render/src/shaders.rs`
18. `crates/render/src/pipelines.rs`
19. `crates/render/src/pass_util.rs`
20. `crates/render/src/nurbs_pass.rs`
21. `crates/render/src/widget_mesh.rs`
22. `crates/render/src/packet.rs`
23. `crates/render/src/gizmo_gpu.rs`
24. `crates/render/src/cull.rs`
25. `crates/render/src/hzb.rs`
26. `crates/render/src/occlusion_mode.rs`
27. `crates/render/src/occlusion.rs`
28. `crates/render/src/scene_gpu.rs`
29. `crates/render/src/scene_draw.rs`
30. `crates/render/src/edl.rs`
31. `crates/render/src/clip.rs`
32. `crates/render/src/ssao.rs`
33. `crates/render/src/composer.rs`
34. `crates/render/src/shaders/ibl.wgsl`
35. `crates/render/src/shaders/shadow.wgsl`
36. `crates/render/src/shaders/pbr.wgsl`
37. `crates/render/src/env_map.rs`
38. `crates/render/src/shadow_map.rs`
39. `crates/render/src/realistic.rs`
40. `crates/render/src/shaders/points_box.wgsl`
41. `crates/render/src/shaders/points_raster.wgsl`
42. `crates/render/src/shaders/points_cs64.wgsl`
43. `crates/render/src/shaders/points_cs32.wgsl`
44. `crates/render/src/shaders/points_lod.wgsl`
45. `crates/render/src/shaders/points_compact.wgsl`
46. `crates/render/src/shaders/points_resolve.wgsl`
47. `crates/render/src/points_cs_data.rs`
48. `crates/render/src/points_cs_pipes.rs`
49. `crates/render/src/points_cs_gpu.rs`
50. `crates/render/src/points_cs.rs`
51. `crates/render/src/dirty_rows.rs`
52. `crates/render/src/shaders/overlay_cull.wgsl`
53. `crates/render/src/overlay_chunks.rs`
54. `crates/render/src/overlay_draw.rs`
55. `crates/render/src/overlay_cull.rs`
56. `crates/render/src/overlay_sync.rs`
57. `crates/render/src/shaders/pull.wgsl`
58. `crates/render/src/shaders/scene2.wgsl`
59. `crates/render/src/shaders/scene2_cull.wgsl`
60. `crates/render/src/shaders/scene2_occl.wgsl`
61. `crates/render/src/packet_pool.rs`
62. `crates/render/src/scene2_pipes.rs`
63. `crates/render/src/scene2.rs`
64. `crates/render/src/scene2_upload.rs`
65. `crates/render/src/scene2_cull.rs`
66. `crates/render/src/realistic_pipes.rs`
67. `crates/render/src/gpu_path.rs`

### Append-only checkpoint slice (`Stage 04`)

Append `crates/render` and its workspace dependencies to root `Cargo.toml`, write the 37-module interim Stage 04 `crates/render/src/lib.rs` stub ([Tutorial 5](tutorial-five-picking.md) expands it to all `57` modules), and re-export `render` from `src/lib.rs`:

```toml
# Append to [workspace].members in root Cargo.toml:
    "crates/render",
# Append to [workspace.dependencies]:
laika-viewer-render = { path = "crates/render" }
wgpu = "29.0"
pollster = "0.4"
png = "0.17"
ab_glyph = "0.2"
# Append to [dependencies] in root Cargo.toml:
laika-viewer-render.workspace = true
```

```rust
// Interim crates/render/src/lib.rs for Stage 04 (expanded to all 57 modules in Tutorial 5 Step 22):
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
pub mod clip;
pub mod composer;
pub mod cull;
pub mod device;
pub mod dirty_rows;
pub mod edl;
pub mod env_map;
pub mod gizmo_gpu;
pub mod gpu_path;
pub mod hzb;
pub mod nurbs_pass;
pub mod occlusion;
pub mod occlusion_mode;
pub mod overlay_chunks;
pub mod overlay_cull;
pub mod overlay_draw;
pub mod overlay_sync;
pub mod packet;
pub mod packet_pool;
pub(crate) mod pass_util;
pub mod pipelines;
pub mod points_cs;
pub(crate) mod points_cs_data;
pub(crate) mod points_cs_gpu;
pub mod points_cs_pipes;
pub mod realistic;
pub(crate) mod realistic_pipes;
pub mod scene2;
pub mod scene2_cull;
pub(crate) mod scene2_pipes;
pub(crate) mod scene2_upload;
pub mod scene_draw;
pub mod scene_gpu;
pub mod shaders;
pub mod shadow_map;
pub mod ssao;
pub mod widget_mesh;
```

```rust
// Append to root src/lib.rs (not crates/*/src/lib.rs):
pub use laika_viewer_render as render;
```

## Core code walkthrough

Each code block below is a read-only excerpt that explains an idea. Type the full files in **Build**.

### `304 B` `FrameUniform`, `RowSpan` slicing, `FrameComposer` & `write_or_grow_buf` (`crates/render/src/device.rs:113:221`, `crates/render/src/packet.rs:13:43`, `crates/render/src/pass_util.rs:72:98`, `crates/render/src/composer.rs:15:169`)

Interactive CAD viewports redraw at `60–120 Hz` during camera orbits and Gumball drags while headless CLI snapshots render the exact same passes once. `FrameComposer` unifies `SceneGpu`, `SectionPass`, and `SsaoPass` behind a single `encode_cad_frame` entry point, while `write_or_grow_buf` and cached `BindGroup`s avoid per-frame GPU buffer or descriptor allocations whenever existing capacity suffices.

![304 B FrameUniform, RowSpan slicing, FrameComposer pass graph, and write_or_grow_buf capacity reuse](../screenshots/tutorials/explain-04-frame-composer.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 113–221 of `crates/render/src/device.rs`. Type the full file in [Step 2 · `device.rs`](#step-2-cratesrendersrcdevicers).

```rust
--8<-- "laika_viewer/crates/render/src/device.rs:113:221"
```

- **`FrameUniform` (`19 × 16 B = 304 B`, `@group(0) @binding(0)`):** Packs `(eye_mm - anc, style.code())` in `eye_rel`, `([0.3369, -0.4211, 0.8422], opacity)` in `light_dir`, `(vw, vh, grid_step_mm, major_every)` in `viewport_px`, `[lighting, backfaces, ±dpr, point_size]` in `view_flags` (negative `-dpr` hides surface edges while preserving `abs(dpr)`), and rebases up to `MAX_CLIP_PLANES = 6` half-spaces in `f64` via `dr = d + u · anc`.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 13–43 of `crates/render/src/packet.rs`. Type the full file in [Step 22 · `packet.rs`](#step-22-cratesrendersrcpacketrs).

```rust
--8<-- "laika_viewer/crates/render/src/packet.rs:13:43"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 72–98 of `crates/render/src/pass_util.rs`. Type the full file in [Step 19 · `pass_util.rs`](#step-19-cratesrendersrcpass_utilrs).

```rust
--8<-- "laika_viewer/crates/render/src/pass_util.rs:72:98"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 15–169 of `crates/render/src/composer.rs`. Type the full file in [Step 33 · `composer.rs`](#step-33-cratesrendersrccomposerrs).

```rust
--8<-- "laika_viewer/crates/render/src/composer.rs:15:169"
```

- **`RowSpan` & Arvo `O(1)` bounds (`packet.rs`):** `RowSpan` records per-instance `[start, end)` ranges across `vertices`, `indices`, `strokes`, `markers`, `nurbs_crv`, and `nurbs_srf` for `O(hit)` CPU marquee, lasso, and ray queries, while `row_world_bounds` transforms `local_bounds[row]` in `18` multiplications and `ambient_and_footprint` computes `[r_ao, r_gnd, floor]` plus the XY `footprint` circle in one `O(instances)` pass.
- **Capacity reuse & cached `BindGroup`s:** `write_or_grow_buf` writes into `buf` via `queue.write_buffer` when `buf.size() >= needed` and grows to the next power of two (clamped at `256 MiB`) only on overflow. `SceneGpu`, `NurbsGpuPass`, `SectionPass`, `EdlPass`, and `SsaoPass` rebuild their `BindGroup`s only when an underlying buffer grows or an attachment `TextureView` changes.

### Dirty-row uploads: changed byte ranges & `SolidBlocks` (`crates/render/src/scene_gpu.rs:175:206`, `crates/render/src/dirty_rows.rs:125:197`, `51:112`)

A drag, a click or a layer toggle changes a few rows of `instance_buf` (`112 B` each) and `translation_buf` (`16 B` each). `refresh_packet_instances` ([Tutorial 6](tutorial-six-document.md)) leaves the changed rows as coalesced `[start, end)` ranges in `pkt.dirty_rows` together with `pkt.dirty_base`, the packet revision they start from, and `SceneGpu::upload` writes only those ranges.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 175–206 of `crates/render/src/scene_gpu.rs`. Type the full file in [Step 28 · `scene_gpu.rs`](#step-28-cratesrendersrcscene_gpurs).

```rust
--8<-- "laika_viewer/crates/render/src/scene_gpu.rs:175:206"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 125–197 of `crates/render/src/dirty_rows.rs`. Type the full file in [Step 51 · `dirty_rows.rs`](#step-51-cratesrendersrcdirty_rowsrs).

```rust
--8<-- "laika_viewer/crates/render/src/dirty_rows.rs:125:197"
```

- **When ranges apply:** only when `dirty_base` equals the revision already on the GPU, for the same document, geometry revision and camera anchor (`rows_only`). Otherwise, or once the ranges' rows plus `RANGE_COST_ROWS = 64` per range reach the row count, the whole buffers are written as before. Ranges closer than `64` rows are joined, because one more range costs about as much as `64` more rows.
- **Direct writes or one staging copy:** up to `DIRECT_RANGES = 4` ranges each take one `queue.write_buffer` per buffer; more ranges pack their rows into one staging write and one `copy_buffer_to_buffer` per range, since each `write_buffer` call costs about `2 µs` on the CPU. `row_upload_bytes` reports what the last upload wrote.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 51–112 of `crates/render/src/dirty_rows.rs`. Type the full file in [Step 51 · `dirty_rows.rs`](#step-51-cratesrendersrcdirty_rowsrs).

```rust
--8<-- "laika_viewer/crates/render/src/dirty_rows.rs:51:112"
```

- **`SolidBlocks`:** the visible solid world box (`solid_bounds`, `solid_min_z_mm`) is kept in a binary tree over `8`-row leaves. A changed row re-reduces its leaf and its ancestors, and the root is the same min and max as one pass over every row, also when a moved row shrinks the box.
- **`placement_revision`:** a packet advances it only when a row moved or changed visibility. `RealisticPass` keys its scene bounds and `ShadowKey` by `ScenePacket::placement_key()`, and the `Arctic` footprint follows it too, so selection, hover and colour edits keep the cached shadow map while a move redraws it.

### Shared `common.wgsl` header, `3×3` cofactor normals & `mesh.wgsl` (`crates/render/src/shaders/common.wgsl:3:82`, `crates/render/src/shaders/mesh.wgsl:40:130`)

Every geometry, clipping, and picking shader reads the same `@group(0)` bindings (`frame`, `instances`, `translations`), instance bitflags, `3×3` cofactor normal transform, and 6-plane `clip_planes_ok` predicate. Factoring those definitions into `common.wgsl` and composing shader sources with `concat!(include_str!(...))` in `shaders.rs` keeps WGSL structs synchronized across passes.

![3×3 cofactor normal transform under non-uniform scale and camera-rebased half-space clipping](../screenshots/tutorials/explain-04-cofactor-clip.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 3–82 of `crates/render/src/shaders/common.wgsl`. Type the full file in [Step 3 · `common.wgsl`](#step-3-cratesrendersrcshaderscommonwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/common.wgsl:3:82"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 40–130 of `crates/render/src/shaders/mesh.wgsl`. Type the full file in [Step 5 · `mesh.wgsl`](#step-5-cratesrendersrcshadersmeshwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/mesh.wgsl:40:130"
```

- **Default shading (`soft_light`):** `brightness = 0.55 + 0.45 · |n · L|`. `n` is the surface normal and `L` is one light fixed to the world. `|n · L|` is `1` when the face points at the light and `0` when it is edge-on, so a box shows three calm tones and nothing is darker than `55%` of its colour. The absolute value lights both sides alike.
- **Cofactor normal & mirrored winding:** Under non-uniform scaling or reflection, surface normals transform by the cofactor matrix `(c1 × c2) · nx + (c2 × c0) · ny + (c0 × c1) · nz` without matrix inversion. `eff_front = front != (in.mirrored != 0u)` (`det < 0`) restores outward orientation under mirror transforms and tints cut open-shell backfaces `55%` toward terracotta `vec3(0.76, 0.34, 0.28)`.

### GPU frustum culling: `chunk_visible`, two-level scan, full-buffer fallback & order-preserving compaction (`crates/render/src/cull.rs:29:73`, `crates/render/src/shaders/cull.wgsl:54:79`, `89:202`)

Without culling, every triangle of every instance runs the vertex shader each frame, so frame cost grows with the whole model even when the camera sees one corner of it. A CPU loop over instances would grow the same way and re-upload indices on every orbit frame; `CullPass` instead tests chunks on the GPU, reading the current `model` matrix and rebased translation so Gumball drags need no chunk rebuild.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 29–73 of `crates/render/src/cull.rs`. Type the full file in [Step 24 · `cull.rs`](#step-24-cratesrendersrccullrs).

```rust
--8<-- "laika_viewer/crates/render/src/cull.rs:29:73"
```

- **Chunks (`build_chunks`):** Splits each `RowSpan` index range into `CHUNK_INDICES = 3072` (`1024` whole triangles) with local-space bounds, sorted by `first`. It returns `None`, and the base pass draws the full index buffer directly, when spans do not tile `indices`, a chunk would straddle the opaque/translucent split, or chunks average under `32` indices (testing a chunk reads about `180 B`, more than drawing a few triangles costs).

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 54–79 of `crates/render/src/shaders/cull.wgsl`. Type the full file in [Step 14 · `cull.wgsl`](#step-14-cratesrendersrcshaderscullwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/cull.wgsl:54:79"
```

- **Arvo box vs clip half-spaces (`chunk_visible`):** Transforms the box centre and half-extent `|M| · e` in `O(1)`, then rejects the chunk when it lies wholly outside one of the six planes read off the `view_proj` rows (`-w ≤ x, y ≤ w`, `0 ≤ z ≤ w`); the relative `10⁻⁴` slack keeps boxes touching a plane.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 89–202 of `crates/render/src/shaders/cull.wgsl`. Type the full file in [Step 14 · `cull.wgsl`](#step-14-cratesrendersrcshaderscullwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/cull.wgsl:89:202"
```

- **Two-level scan (`cs_cull`, `cs_scan`):** Each `256`-chunk workgroup scans its visible counts in workgroup memory (Hillis–Steele) and writes one block sum; a single workgroup then scans the `⌈n / 256⌉` block sums, so `10⁶` chunks cost each thread `16` serial sums instead of `3,907`. Visible chunk ids go to an unordered list with one global atomic per workgroup.
- **Compact or draw everything (`cs_scan`):** Compaction pays only while its cost (about `42` drawn indices per visible chunk plus a third per copied index) stays below the indices it culls. Thread `0` writes counts into exactly one `DrawIndexedIndirect` pair: the compacted buffer (bytes `0`/`20`) or the original buffer with the same opaque/translucent ranges (bytes `40`/`60`), plus the compaction dispatch size (zero in the full-buffer case). The base pass issues both pairs; the zero pair draws nothing.
- **Order-preserving compaction (`cs_compact`):** Each `256`-invocation workgroup copies `8` visible chunks to their scanned offsets, spreading their indices over all lanes, so surviving triangles keep their original order: translucent rows still blend after all opaque ones in the same sequence, and the culled picture is byte-identical to the unculled one.
- **Limits:** Frustum culling alone still draws boxes hidden behind nearer geometry; the occlusion pass below removes them on large opaque scenes. Every chunk's bounds and instance are read each frame, so a fully visible scene of about `10⁶` rows whose data exceeds the GPU's L2 cache pays roughly `0.5 ms` that only hierarchical culling avoids. Picking and section caps keep the full index buffer, and devices below the required compute limits, or index buffers above `max_storage_buffer_binding_size`, fall back to direct draws.

### Two-phase Hi-Z occlusion culling: depth-only phase 1, farthest-depth pyramid & ordered color pass (`crates/render/src/occlusion.rs:152:239`, `crates/render/src/shaders/hzb.wgsl:42:62`, `crates/render/src/shaders/occlusion.wgsl:33:77`, `79:139`, `141:167`)

Frustum culling still draws every chunk inside the view, so a dense brick assembly seen from outside sends millions of hidden triangles through the vertex shader. `OcclusionPass` removes chunks that nearer opaque geometry hides, and keeps the picture byte-identical: culled chunks are ones whose every fragment would have failed the depth test.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 152–239 of `crates/render/src/occlusion.rs`. Type the full file in [Step 27 · `occlusion.rs`](#step-27-cratesrendersrcocclusionrs).

```rust
--8<-- "laika_viewer/crates/render/src/occlusion.rs:152:239"
```

- **Phase 1 (`cs_gate`, `cs_cull_p1`, `cs_scan_p1`):** One bit per opaque chunk, stored after the scan offsets, records whether the chunk was visible last frame. Frustum survivors with the bit set are compacted with `CullPass`'s scan and drawn depth-only into the frame's own `Depth32Float` through `mesh.wgsl` `vs_main` + `fs_main` with no color target, so clip-plane discards match the color pass.
- **Ordered color pass:** Phase 2 feeds the existing `cs_scan`/`cs_compact`, and the base pass clears depth and draws the survivors in their original order. A culled chunk lies strictly behind the phase-1 depth, which never exceeds the final depth, so under `GreaterEqual` it could not have won a pixel; drawing visible chunks in a second color pass instead would change which coplanar triangle wins a depth tie.
- **When it pays:** `cs_scan_p1` keeps phase 1 only while `2 p + f / 16 < f` (`p` phase-1 and `f` frustum indices). Otherwise the persistent `ON` word turns off, `OcclusionMode` reads it back through a `4 B` `MAP_READ` copy, and later frames record frustum culling only, plus every eighth frame a learning step (`encode_learn`) that rebuilds the pyramid from the base pass's depth and decides again.
- **History resets:** Geometry uploads, camera cuts (a move over a quarter of the orbit distance, a turn over about `25°`, or a projection switch) and frames without occlusion clear the history; such a frame draws every frustum survivor and learns from its own depth.
- **Exclusions:** `XRay`, opacity below `0.999`, scenes under `2²⁰` indices and depth targets that cannot be sampled use frustum culling only. Translucent rows never enter phase 1 or the bits, picking keeps the full index buffer, and section caps, SSAO, EDL and overlays run after the base pass on the same final depth. Each `FrameComposer` (one per viewport) keeps its own history.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 42–62 of `crates/render/src/shaders/hzb.wgsl`. Type the full file in [Step 15 · `hzb.wgsl`](#step-15-cratesrendersrcshadershzbwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/hzb.wgsl:42:62"
```

- **Farthest-depth pyramid (`HzbPass`, `hzb.wgsl`):** Reverse-Z puts far at `0`, so each texel keeps the minimum of the `2×2` texels below it. Mip `0` is `⌈W/2⌉ × ⌈H/2⌉`, padded to a power of two; texels beyond a mip's valid size read `2.0`, so odd sizes never let a missing texel lower a minimum. One `8×8` workgroup writes four mips through workgroup memory (WebGPU allows `4` storage textures per stage), so a `1920×1080` target needs `3` dispatches. Depth textures cannot be storage textures, so the first dispatch reads `texture_depth_2d` with `textureLoad`.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 33–77 of `crates/render/src/shaders/occlusion.wgsl`. Type the full file in [Step 16 · `occlusion.wgsl`](#step-16-cratesrendersrcshadersocclusionwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/occlusion.wgsl:33:77"
```

- **Box test (`hzb_visible`):** Projects the eight corners of the chunk's world box, slightly enlarged to cover rounding. Any corner with `w ≤ 0` or in front of the near plane makes the chunk visible. Otherwise it grows the pixel rectangle by one pixel, clamps it to the screen, picks the finest level where it spans at most `2×2` texels, and keeps the chunk while its nearest depth is at least the farthest of those four texels; an equal depth counts as visible and the background (`0`) never hides anything.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 79–139 of `crates/render/src/shaders/occlusion.wgsl`. Type the full file in [Step 16 · `occlusion.wgsl`](#step-16-cratesrendersrcshadersocclusionwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/occlusion.wgsl:79:139"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 141–167 of `crates/render/src/shaders/occlusion.wgsl`. Type the full file in [Step 16 · `occlusion.wgsl`](#step-16-cratesrendersrcshadersocclusionwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/occlusion.wgsl:141:167"
```

- **Indirect gating:** `cs_gate` writes the phase-1 dispatch sizes, which are copied into `CullPass`'s dispatch buffer, so an occlusion-off frame on the GPU dispatches zero workgroups without a CPU round trip; `cs_cull_p2` tests the pyramid only while `ON` is set and writes next frame's bits.
- **Limits:** One box per `≤ 3072`-index chunk; a large chunk projects to a large rectangle and tests against a coarse mip, so thin occluders with gaps (a grid of small far boxes, grazing views) rarely hide anything and occlusion stays off. The pays-or-not decision reaches the CPU a few frames late, and each learning frame costs up to about `0.17 ms` at `1920×1080`.

### GPU scene v2: a shared mesh pool, row and cluster culling & vertex pulling (`crates/render/src/scene2_cull.rs:85:124`, `158:218`, `crates/render/src/shaders/scene2_cull.wgsl:34:58`, `92:141`, `crates/render/src/shaders/scene2_occl.wgsl:94:158`, `crates/render/src/shaders/pull.wgsl:42:66`)

v1 draws from one vertex and index buffer in which every row carries its own copy of its mesh, and `CullPass` tests `3072`-index chunks of that buffer. `240,000` instanced bricks therefore upload `194 MiB` and keep `320 MiB` of identical vertices and indices resident, and a chunk spans many bricks. A pooled packet ([Tutorial 3](tutorial-three-mesh.md) `MeshPool`, [Tutorial 6](tutorial-six-document.md) `PoolSync`) keeps one copy of each mesh; each row adds a `32 B` `InstanceCull` (world box, mesh id, first visibility word) next to its `112 B` `InstanceRow`, and the GPU builds the draw list every frame.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 85–124 of `crates/render/src/scene2_cull.rs`. Type the full file in [Step 65 · `scene2_cull.rs`](#step-65-cratesrendersrcscene2_cullrs).

```rust
--8<-- "laika_viewer/crates/render/src/scene2_cull.rs:85:124"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 34–58 of `crates/render/src/shaders/scene2_cull.wgsl`. Type the full file in [Step 59 · `scene2_cull.wgsl`](#step-59-cratesrendersrcshadersscene2_cullwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/scene2_cull.wgsl:34:58"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 92–141 of `crates/render/src/shaders/scene2_cull.wgsl`. Type the full file in [Step 59 · `scene2_cull.wgsl`](#step-59-cratesrendersrcshadersscene2_cullwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/scene2_cull.wgsl:92:141"
```

- **Rows, then clusters (`encode_chain`):** `cs_rows` keeps every drawable row (in `FRUSTUM` mode, every one whose box meets the view) and writes its cluster count; hidden, wireframe-only and clip-plane rows carry no mesh in their `InstanceCull`; `cs_row_scan` prefix-sums those counts into item offsets and an indirect dispatch. `cs_items` gives each `(row, cluster)` item one invocation, writes the pair into the draw list, and in `FRUSTUM` mode tests the cluster's own box (the row's transform applied to the cluster's local box with Arvo's method) for meshes of more than one cluster; `cs_item_scan` prefix-sums the triangle counts and writes the `DrawIndexedIndirect` arguments. Every step is sized on the GPU, so the CPU never reads a count back.
- **Expansion (`cs_expand`):** One workgroup takes `256` items and spreads their triangles over all `256` invocations with a workgroup prefix sum, so a `128`-triangle cluster and a one-triangle row cost the same per triangle. Each triangle becomes three indices `item << 8 | local vertex`; the order is row by row and, inside a row, cluster by cluster, which is the v1 triangle order, so frames stay byte-identical even where coplanar triangles tie or translucent rows blend.
- **When it runs:** The chain runs every frame only when it pays (`chain_pays`: `≥ 2²⁰` indices and `≥ 32` indices per pair, like `CullPass` chunks). Otherwise it runs once in `ALL` mode after a row or geometry change and later frames redraw that list, so a small floor or `10⁶` one-triangle rows pay no per-frame compute.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 42–66 of `crates/render/src/shaders/pull.wgsl`. Type the full file in [Step 57 · `pull.wgsl`](#step-57-cratesrendersrcshaderspullwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pull.wgsl:42:66"
```

- **Vertex pulling (`pull.wgsl`):** The pulled pipelines bind no vertex buffer. `pulled(index)` splits the index into the draw-list item and the cluster-local vertex, reads the row and cluster from the list, the `16 B` `PulledVertex` from the pool and the colour from the cluster (or its per-vertex colour words), and hands `mesh_vertex`, `count_vertex`, `caster_vertex` or `mesh_pick` the same inputs a `GpuVertex` gave them. Indices repeat across a cluster's triangles, so the post-transform vertex cache works as it does for v1.
- **Every consumer:** The base pass, `Realistic` (`realistic_pipes.rs`), the key-light shadow map (an `ALL` chain, so off-screen casters still shadow), section-cap crossing counts (a `FRUSTUM` chain) and picking draw the same list. The pick chain (`PICK` mode) writes one entry `item << 7 | triangle` per triangle and draws `3 ×` that many vertices without an index buffer, so `pulled_tri` knows the mesh-local triangle (`GpuCluster::mesh_tri + triangle`) and the pick `sub_id` matches v1.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 158–218 of `crates/render/src/scene2_cull.rs`. Type the full file in [Step 65 · `scene2_cull.rs`](#step-65-cratesrendersrcscene2_cullrs).

```rust
--8<-- "laika_viewer/crates/render/src/scene2_cull.rs:158:218"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 94–158 of `crates/render/src/shaders/scene2_occl.wgsl`. Type the full file in [Step 60 · `scene2_occl.wgsl`](#step-60-cratesrendersrcshadersscene2_occlwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/scene2_occl.wgsl:94:158"
```

- **Two-phase Hi-Z per cluster (`encode_cull2`, `scene2_occl.wgsl`):** The occlusion state machine is `OcclusionPass`'s (camera cuts, `OcclusionMode` read-back, learning every eighth frame, `2 p + f / 16 < f`), but the history is one word per `(row, cluster)` pair instead of one bit per chunk. Phase 1 (`P1`) draws last frame's visible pairs depth-only with the pulled depth pipeline, `HzbPass` reduces that depth, and phase 2 (`P2`) keeps the frustum survivors whose box the pyramid cannot hide and records them for the next frame. Small boxes test against fine mips, so cluster occlusion hides more than chunk occlusion: behind the test wall it draws `238,704` triangles where chunks draw `325,088`.
- **Uploads and fallbacks:** A geometry change uploads the pool and every `InstanceCull` (`scene2_upload.rs`); a moved row writes its `112 B` row, `16 B` translation and `32 B` `InstanceCull` (`160 B`) and never vertices. Translucent rows stay in the v1 index buffer with v1 culling, and a packet whose pool or scratch would pass one `128 MiB` storage binding stays v1 (`pool_fits`). Scratch is `4 (rows + 4 pairs + 3 triangles)` bytes plus block sums.

### Overlay culling: row-bounded chunks, the ink pyramid & pulled indirect draws (`crates/render/src/overlay_chunks.rs:76:106`, `crates/render/src/shaders/hzb.wgsl:88:116`, `crates/render/src/shaders/overlay_cull.wgsl:77:137`, `165:191`, `crates/render/src/overlay_cull.rs:208:279`, `crates/render/src/overlay_sync.rs:235:274`, `crates/render/src/overlay_draw.rs:137:169`)

Creases, edges, markers and NURBS curves are drawn after depth is final, and every hidden or off-screen one still costs its vertices and fragments: `171,000` floor edges take `7.6 ms` on an Intel iGPU even when most face away or lie behind boards. Overlay culling removes chunks whose every fragment would be discarded, so the picture stays byte-identical with culling off, frustum only, or frustum plus pyramid.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 76–106 of `crates/render/src/overlay_chunks.rs`. Type the full file in [Step 53 · `overlay_chunks.rs`](#step-53-cratesrendersrcoverlay_chunksrs).

```rust
--8<-- "laika_viewer/crates/render/src/overlay_chunks.rs:76:106"
```

- **Row-bounded chunks (`runs`):** A chunk is at most `64` consecutive items of one row: strokes and markers in packet order, curve segments per span, whose box is its rational control points' box (valid while the weights are positive and the span's parameters stay inside its knot window; otherwise the chunk is marked `ALWAYS`). The box is row-local; `overlay_visible` moves it with the row's live transform, so drags never rebuild chunks. Each chunk stores its widest pen (or marker radius) and whether it holds arrowheads or cloud splats.
- **Slots and paging:** Each `128 MiB` stroke or marker page and the curve table get a slot with a `256 B`-aligned region of the visible-id buffer, so one bind group per slot binds the page at `@binding(7)` and its ids at `@binding(8)`; at most `13` slots fit the `512 B` argument buffer.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 88–116 of `crates/render/src/shaders/hzb.wgsl`. Type the full file in [Step 15 · `hzb.wgsl`](#step-15-cratesrendersrcshadershzbwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/hzb.wgsl:88:116"
```

- **Why an ink floor (`ink_floor`, `cs_from_ink`):** Ribbons do not test against the depth under them but against `plane_z`, a tangent-plane extrapolation from the two depth samples straddling the line, which can fall up to `1.28` pixels of one neighbour difference per axis below the pixel's depth. Mip `0` of the overlay pyramid therefore keeps, per pixel, depth minus `1.3 ×` the largest neighbour differences `plane_z` may use (those below its `jump`), and the pyramid's minimum over a rectangle bounds every depth a ribbon fragment can meet there.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 77–137 of `crates/render/src/shaders/overlay_cull.wgsl`. Type the full file in [Step 52 · `overlay_cull.wgsl`](#step-52-cratesrendersrcshadersoverlay_cullwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/overlay_cull.wgsl:77:137"
```

- **Padded rectangle (`reach_px`):** The screen rectangle grows by the farthest a fragment reaches from the item's line or centre, in device pixels: half the pen plus the coverage filter and the two-pixel neighbourhood `plane_z` samples for ribbons, about `16` pens for arrowheads, the clamped disc radius plus `2 px` for markers and at least `10 px` for cloud splats. The frustum planes widen by the same pixels.
- **Exact depth test:** A chunk is hidden only when its nearest projected depth, raised by the ribbon and marker depth biases (`× 1.0001 + 4·10⁻⁵`), lies below the ink floor everywhere under that rectangle. Strokes lying on their own faces sit at the face's depth, so the `≥` test keeps them.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 165–191 of `crates/render/src/shaders/overlay_cull.wgsl`. Type the full file in [Step 52 · `overlay_cull.wgsl`](#step-52-cratesrendersrcshadersoverlay_cullwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/overlay_cull.wgsl:165:191"
```

- **Culled or full draw per slot:** Each slot writes two `DrawIndirect` commands (`first_instance = 0`): the kept ids, or, once `7/8` of its items survive, its whole page through the existing vertex-buffer pipeline. Exactly one has instances, the draws keep packet order, and the compaction dispatch covers every chunk but returns at once when no slot culls. The scan leaves the kept count in `args[22]` and zeroes the counter, so no `clear_buffer` or indirect dispatch is needed.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 208–279 of `crates/render/src/overlay_cull.rs`. Type the full file in [Step 55 · `overlay_cull.rs`](#step-55-cratesrendersrcoverlay_cullrs).

```rust
--8<-- "laika_viewer/crates/render/src/overlay_cull.rs:208:279"
```

- **Two calls a frame:** Markers are culled after the base pass and section caps, before Stage 4 draws them; strokes and curves after Stage 4, so the pyramid includes the depth the markers and compute points wrote. Each call has its own `256 B` parameter block because queue writes land before the frame runs.
- **What is culled when:** Scenes under `8,192` overlay items are not culled. `Wireframe`, `XRay` and opacity below `0.999` draw overlays through or without solids, so they cull against the frustum only, as do markers drawn into the Eye-Dome Lighting target; markers are not culled at all while cloud points take the compute path. Picking keeps its full draws.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 235–274 of `crates/render/src/overlay_sync.rs`. Type the full file in [Step 56 · `overlay_sync.rs`](#step-56-cratesrendersrcoverlay_syncrs).

```rust
--8<-- "laika_viewer/crates/render/src/overlay_sync.rs:235:274"
```

- **CPU frustum estimate (`frustum_work`):** Each frame `sync_overlays` moves every row's overlay box to world space (`O(rows)`, up to `32,768` rows), and `frustum_work` counts the items whose row box meets the view. When every row lies inside and no pyramid is wanted the cull is skipped, and the pyramid is built only for `≥ 32,768` such items.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 137–169 of `crates/render/src/overlay_draw.rs`. Type the full file in [Step 54 · `overlay_draw.rs`](#step-54-cratesrendersrcoverlay_drawrs).

```rust
--8<-- "laika_viewer/crates/render/src/overlay_draw.rs:137:169"
```

- **Pulled draws:** `vs_pull` in `ribbon.wgsl`, `point.wgsl` and `nurbs_curve.wgsl` reads `items[visible[instance_index]]` (curves read the segment index) and calls the same vertex function as `vs_main`, so culled and full draws produce the same fragments.

### WGSL vertex-shader NURBS evaluation & `128 MiB`-paged VBO chunks (`crates/render/src/pass_util.rs:76:110`, `crates/render/src/nurbs_pass.rs:117:216`, `crates/render/src/shaders/nurbs_surf.wgsl:95:166`)

Large point clouds and dense line drawings can exceed WebGPU's `256 MiB` per-buffer binding limit, while smooth CAD surfaces evaluate most compactly from their control nets. `sync_vbo_chunks` pages large `VERTEX` arrays into `≤ 128 MiB` chunks, and `NurbsGpuPass` evaluates `NurbsGpuTable` span buffers directly in `nurbs_surf.wgsl` and `nurbs_curve.wgsl`.

![GPU rational 4×4 NURBS surface and curve evaluation and 128 MiB paged VBO chunking](../screenshots/tutorials/explain-04-gpu-nurbs-eval.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 124–157 of `crates/render/src/pass_util.rs`. Type the full file in [Step 19 · `pass_util.rs`](#step-19-cratesrendersrcpass_utilrs).

```rust
--8<-- "laika_viewer/crates/render/src/pass_util.rs:124:157"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 117–216 of `crates/render/src/nurbs_pass.rs`. Type the full file in [Step 20 · `nurbs_pass.rs`](#step-20-cratesrendersrcnurbs_passrs).

```rust
--8<-- "laika_viewer/crates/render/src/nurbs_pass.rs:117:216"
```

- **`128 MiB` VBO paging (`MAX_VBO_CHUNK_BYTES`):** `sync_vbo_chunks` splits `StrokeSegment` (`48 B`) and `MarkerDot` (`32 B`) slices into `≤ 128 MiB` (`2.79M`-stroke / `4.19M`-splat) `VERTEX` buffers, reusing existing chunk buffers via `write_or_grow_buf` so `12M+` point clouds upload cleanly within `256 MiB` WebGPU limits.
- **Trailing `0xFF` span sentinel (`sync_span_buf`):** When `NurbsGpuPass::upload` reuses a larger span buffer, `sync_span_buf` fills trailing bytes with `0xFF` (`u32::MAX`) so the WGSL `arrayLength` binary search over `prefix_segs` / `prefix_quads` stays exact.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 95–166 of `crates/render/src/shaders/nurbs_surf.wgsl`. Type the full file in [Step 6 · `nurbs_surf.wgsl`](#step-6-cratesrendersrcshadersnurbs_surfwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/nurbs_surf.wgsl:95:166"
```

- **Analytical `Su × Sv` surface quads (`nurbs_surf.wgsl`):** `vs_main` binary-searches `prefix_quads` (`find_surface_span`), maps `(quad_idx, corner ∈ 0..6)` to `(u, v) ∈ [u0, u1] × [v0, v1]`, evaluates rational `cox_de_boor` (`order ≤ 8`) and quotient-rule partials `du`, `dv`, steps `10⁻³` inward at degenerate poles (`|du × dv| ≤ 10⁻⁸`), and shades fragments with the same 6-plane `clip_planes_ok` discard and display styles as `mesh.wgsl`.

### Shared `ribbon_aa.wgsl` analytical `band_area`, `plane_z` seams & `ribbon.wgsl` (`crates/render/src/shaders/ribbon_aa.wgsl:13:73`, `crates/render/src/shaders/ribbon.wgsl:210:256`)

Both polygonal `StrokeSegment` wires (`ribbon.wgsl`) and shader-evaluated NURBS curves (`nurbs_curve.wgsl`) render `9`-vertex screen-space capsules (`0..6` shaft, `6..9` optional arrowhead) that straddle solid faces without polygon depth-bias artifacts. Sharing `ribbon_aa.wgsl` gives both pipelines identical analytical coverage and tangent-plane depth visibility.

![Analytical pixel-square band_area coverage, 2-tap Reverse-Z plane_z board seams, and 9-vertex SDF arrowhead](../screenshots/tutorials/explain-04-ribbon-aa.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 13–73 of `crates/render/src/shaders/ribbon_aa.wgsl`. Type the full file in [Step 4 · `ribbon_aa.wgsl`](#step-4-cratesrendersrcshadersribbon_aawgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon_aa.wgsl:13:73"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 210–256 of `crates/render/src/shaders/ribbon.wgsl`. Type the full file in [Step 8 · `ribbon.wgsl`](#step-8-cratesrendersrcshadersribbonwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl:210:256"
```

- **No dashes behind an outline (`covered_beside`):** An edge just behind the outline of a nearer beam is covered on one side only, so pixel steps used to let it show as short dashes. The function hides it when the covering shape is clearly nearer and the edge's own face is not visible on the other side.
- **Unit-pixel-square `box_cdf` & 2-tap `plane_z`:** `band_area(d, hw, g)` integrates the exact overlap of pixel square `[-0.5, +0.5]²` with a stroke of half-width `hw` along normal `g` (`FILTER_REACH = 0.70711`). `vs_main` culls solid creases whose `oct16×2` adjacent normals both face away (`dot < -0.035`), and `plane_z` extrapolates cliff-guarded depth slopes from `centre ± nrm · reach` so coplanar board seams stay crisp without pushing solid triangles backward.

### `4`-vertex `TriangleStrip` Potree splats & `EdlPass` Eye-Dome Lighting (`crates/render/src/shaders/point.wgsl:60:188`, `crates/render/src/edl.rs:187:227`, `crates/render/src/shaders/clip.wgsl:178:211`)

Unlit LiDAR and photogrammetry scans read as flat colour washes unless depth discontinuities between neighboring splat layers are shaded. `point.wgsl` expands each `MarkerDot` as a 4-corner `TriangleStrip` quad, and `EdlPass` (`edl.rs`) isolates point-cloud depth in `cloud_depth_tex` so logarithmic Eye-Dome Lighting never darkens CAD backgrounds or silhouettes.

![Integer pixel-snapped Potree splat discs and scale-invariant Reverse-Z Eye-Dome Lighting](../screenshots/tutorials/explain-04-potree-edl.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 60–188 of `crates/render/src/shaders/point.wgsl`. Type the full file in [Step 9 · `point.wgsl`](#step-9-cratesrendersrcshaderspointwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/point.wgsl:60:188"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 187–227 of `crates/render/src/edl.rs`. Type the full file in [Step 30 · `edl.rs`](#step-30-cratesrendersrcedlrs).

```rust
--8<-- "laika_viewer/crates/render/src/edl.rs:187:227"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 178–211 of `crates/render/src/shaders/clip.wgsl`. Type the full file in [Step 11 · `clip.wgsl`](#step-11-cratesrendersrcshadersclipwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/clip.wgsl:178:211"
```

- **4-corner `TriangleStrip` splats (`point.wgsl`):** `point_pipe` draws `0..4` per point with bit tests `(corner & 1u)` and `(corner & 2u)`, snapping negative world-spacing splats (`d.radius_px < 0`) to integer `[px_i - ir, px_i + ir + 1]` boxes (`alpha = 1.0`) and tagging smooth-ringed CAD `Point` markers with `alpha = 0.5`.
- **`EdlPass` idle release & logarithmic `fs_edl`:** When `edl ≤ 10⁻⁴` or `!gpu.has_point_cloud()`, `EdlPass::encode` shrinks `cloud_color_tex` and `cloud_depth_tex` to `4×4` via `release_if_idle` and draws directly into the main pass; otherwise `fs_edl` accumulates 4-neighbor Reverse-Z `log2` depth steps (`rgb *= max(exp(-sum * 75.0 * edl), 0.25)`).

### Compute point rasterization: `atomicMax` depth + id, `u32` fallback, batch compaction & GPU octree LOD (`crates/render/src/shaders/points_cs64.wgsl:7:29`, `crates/render/src/shaders/points_cs32.wgsl:7:49`, `crates/render/src/shaders/points_compact.wgsl:28:60`, `crates/render/src/shaders/points_lod.wgsl:33:90`, `crates/render/src/shaders/points_resolve.wgsl:50:61`, `crates/render/src/points_cs.rs:134:210`)

A `1 px` splat still costs a `4`-vertex strip, triangle setup and a fragment per point, so tens of millions of points saturate the fixed-function rasterizer. Following Schütz, Kerbl & Wimmer (*Rendering Point Clouds with Compute Shaders and Vertex Order Optimization*, 2021), `PointRaster` projects each cloud point in a compute shader and keeps the nearest one per pixel in a storage buffer with one atomic; a full-screen resolve then writes colour and depth into the same targets the splats would have used.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 7–29 of `crates/render/src/shaders/points_cs64.wgsl`. Type the full file in [Step 42 · `points_cs64.wgsl`](#step-42-cratesrendersrcshaderspoints_cs64wgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/points_cs64.wgsl:7:29"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 7–49 of `crates/render/src/shaders/points_cs32.wgsl`. Type the full file in [Step 43 · `points_cs32.wgsl`](#step-43-cratesrendersrcshaderspoints_cs32wgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/points_cs32.wgsl:7:49"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 28–60 of `crates/render/src/shaders/points_compact.wgsl`. Type the full file in [Step 45 · `points_compact.wgsl`](#step-45-cratesrendersrcshaderspoints_compactwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/points_compact.wgsl:28:60"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 33–90 of `crates/render/src/shaders/points_lod.wgsl`. Type the full file in [Step 44 · `points_lod.wgsl`](#step-44-cratesrendersrcshaderspoints_lodwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/points_lod.wgsl:33:90"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 50–61 of `crates/render/src/shaders/points_resolve.wgsl`. Type the full file in [Step 46 · `points_resolve.wgsl`](#step-46-cratesrendersrcshaderspoints_resolvewgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/points_resolve.wgsl:50:61"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 134–210 of `crates/render/src/points_cs.rs`. Type the full file in [Step 50 · `points_cs.rs`](#step-50-cratesrendersrcpoints_csrs).

```rust
--8<-- "laika_viewer/crates/render/src/points_cs.rs:134:210"
```

- **Depth-then-id `u64` key (`points_cs64.wgsl`):** Reverse-Z makes the larger depth the nearer one, and positive `f32` bit patterns order like the floats, so `atomicMax((bitcast<u32>(z) << 32) | gid)` keeps the nearest point and, at equal depth, the larger marker index: the same point a `GreaterEqual` splat draw keeps, because the later-drawn splat wins a tie. `cloud_splat` and `dot_clip` are shared with `point.wgsl`, so both paths cover identical integer pixel discs, and a plain `atomicLoad` skips the atomic when a nearer point already won.
- **`u32` WebGPU fallback (`points_cs32.wgsl`):** WebGPU has no 64-bit atomics. Each pixel keeps two words; `cs_depth32` takes the nearest depth with `atomicMax`, and `cs_id32` projects again so only points at exactly that depth offer their index. The result equals the `u64` key bit for bit at the cost of a second projection. `PointRaster` picks the `u64` path only when the device has `SHADER_INT64 | SHADER_INT64_ATOMIC_MIN_MAX` (`POINT_RASTER_FEATURES`, requested only when the adapter offers both).
- **Scene depth and EDL:** Without EDL the raster reads the main `Depth32Float` (`textureLoad`) and drops points behind solids, like `GreaterEqual`; with EDL the points land in the cleared `cloud_*_tex` targets, so `fs_edl` shades the resolved depth exactly as it shades splat depth.
- **Batch compaction (`points_compact.wgsl`):** One thread per `128`-point Morton batch rejects batches whose node the LOD skipped, hidden rows, boxes outside the frustum (inflated by `SPLAT_MARGIN_PX = 9` pixels of splat radius) and the `box_occluded` Hi-Z hook (`false` until a depth pyramid exists), appends the survivors, and `cs_args` writes the indirect `(x, y, 1)` raster size, so culled batches cost no raster workgroup.
- **GPU octree LOD (`points_lod.wgsl`):** Nodes are uploaded sorted by level. One `256`-thread workgroup walks the levels; a node is a candidate when its parent refined, its row is shown and its box is in view, and it refines while its projected point spacing (`spacing_px`, from the nearest box corner) exceeds `PointLod::spacing_px`. An inclusive prefix sum over each block's candidate counts admits nodes in `(level, index)` order until `PointLod::budget`, so the selection never depends on thread timing; root nodes always draw.
- **Resolve (`points_resolve.wgsl`):** A full-screen triangle reads the winning `(id, depth)`, fetches the `MarkerDot` from one of `4` bound marker chunks, colours it with `dot_color` (tint, Lambert, selection and hover) and writes `frag_depth`, so EDL, section caps and ribbons see splat-identical depth. CAD `Point` markers (positive radius) keep their splats and are drawn after the resolve.
- **When `Auto` keeps splats:** Above `AUTO_MAX_POINT_SIZE = 1.0` (`RenderOptions::point_size`) each point covers a large disc that fixed-function rasterization fills faster than a per-point loop; buffers that would exceed `max_storage_buffer_binding_size` (positions, batches, nodes, or the `w × h × 8 B` pixel buffer) also fall back to splats. Splats and GPU picking draw every uploaded point; LOD thins only the compute path.

### `R16Float` ray-crossing section caps & `123`-line `CPlane` grid (`crates/render/src/shaders/clip.wgsl:62:74`, `95:177`, `crates/render/src/shaders/grid.wgsl:27:130`)

Clipping a closed `BRep` or manifold `Mesh` exposes hollow interiors unless the cut plane itself is capped. Counting signed front/back ray crossings in an offscreen `R16Float` attachment reconstructs exact solid cross-sections across up to `6` simultaneous clipping planes.

![R16Float ray-crossing parity section caps and 123-instance AA CPlane grid](../screenshots/tutorials/explain-04-section-caps.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 62–74 of `crates/render/src/shaders/clip.wgsl`. Type the full file in [Step 11 · `clip.wgsl`](#step-11-cratesrendersrcshadersclipwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/clip.wgsl:62:74"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 95–176 of `crates/render/src/shaders/clip.wgsl`. Type the full file in [Step 11 · `clip.wgsl`](#step-11-cratesrendersrcshadersclipwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/clip.wgsl:95:176"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 27–130 of `crates/render/src/shaders/grid.wgsl`. Type the full file in [Step 10 · `grid.wgsl`](#step-10-cratesrendersrcshadersgridwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/grid.wgsl:27:130"
```

- **Additive `R16Float` parity & procedural `CPlane` grid:** `count_pipe` adds `-w` on front faces and `+w` on back faces of `FLAG_CLOSED_SOLID` meshes (`w = 64` when selected, shrinking `counts_tex` to `4×4` when unclipped), `fs_cap` shades `45°`-hatched caps at `@builtin(frag_depth) = z_ndc` clipped against all other active planes, and `grid.wgsl` generates `123` homogeneous-clipped minor, major, border, and RGB axis lines directly from `instance_index`.

### Jimenez GTAO, `24`-tap floor shadows & `4× MSAA` Gumball (`crates/render/src/shaders/ssao.wgsl:76:192`, `194:277`, `crates/render/src/ssao.rs:179:245`, `crates/render/src/widget_mesh.rs:194:277`, `crates/render/src/shaders/gizmo.wgsl:44:94`)

`Arctic` mode combines crease horizon occlusion on solids (`z > 0`), soft contact shadows on the ground plane (`z ≤ 0`), and crisp exterior silhouettes in a single depth-driven post-pass, followed by a `4× MSAA` sub-tile overlay for the 3D Gumball.

![Jimenez GTAO cosine horizon integration, 3D floor contact shadow rays, and exterior silhouettes](../screenshots/tutorials/explain-04-arctic-gtao.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 76–192 of `crates/render/src/shaders/ssao.wgsl`. Type the full file in [Step 12 · `ssao.wgsl`](#step-12-cratesrendersrcshadersssaowgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ssao.wgsl:76:192"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 194–277 of `crates/render/src/shaders/ssao.wgsl`. Type the full file in [Step 12 · `ssao.wgsl`](#step-12-cratesrendersrcshadersssaowgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ssao.wgsl:194:277"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 179–245 of `crates/render/src/ssao.rs`. Type the full file in [Step 32 · `ssao.rs`](#step-32-cratesrendersrcssaors).

```rust
--8<-- "laika_viewer/crates/render/src/ssao.rs:179:245"
```

- **GTAO (`z > 0`), `24`-tap floor shadow (`z ≤ 0`) & `release_if_idle`:** `fs_ao` integrates `3` IGN-jittered cosine sectors (`gtao_arc`) on solids and marches `8` directions × `3` quadratic taps (`24` taps) inside the XY `footprint` circle on the floor (`0 < delta.z < 6 * r_gnd`); `fs_composite_y` `discard`s unoccluded sky and interior pixels (`alpha ≤ 0.002`), and `SsaoPass::release_if_idle` shrinks `ping_tex` / `pong_tex` to `16×16` (`512 B`) outside `Arctic`.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 194–277 of `crates/render/src/widget_mesh.rs`. Type the full file in [Step 21 · `widget_mesh.rs`](#step-21-cratesrendersrcwidget_meshrs).

```rust
--8<-- "laika_viewer/crates/render/src/widget_mesh.rs:194:277"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 44–94 of `crates/render/src/shaders/gizmo.wgsl`. Type the full file in [Step 13 · `gizmo.wgsl`](#step-13-cratesrendersrcshadersgizmowgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/gizmo.wgsl:44:94"
```

- **`64 px`-aligned `4× MSAA` Gumball sub-tile:** `compute_gizmo_placement` bounds the 13-handle widget by the projections of its arms and rings (`outline_points`), inside a `64 px`-quantized tile grown monotonically in `GizmoOverlayGpu`. The tile holds exactly two pixels per screen pixel, or one when two do not fit, because any other ratio looks jagged. `fs_composite` returns the resolved pixel unchanged: its colour is already multiplied by alpha, as `PREMULTIPLIED_ALPHA_BLENDING` expects. Dividing by alpha first would draw a bright rim.

### `Realistic`: split-sum studio IBL, cached reverse-Z key shadow & shadow catcher (`crates/render/src/shaders/ibl.wgsl:40:62`, `crates/render/src/shaders/pbr.wgsl:46:68`, `crates/render/src/shaders/shadow.wgsl:19:41`, `105:119`, `crates/render/src/shadow_map.rs:27:80`, `159:204`, `crates/render/src/realistic.rs:136:194`)

`Realistic` shades every solid as a rough (`0.5`) dielectric (`F0 = 0.04`) whose albedo is the per-object colour decoded from sRGB, lit by one shadow-casting key light plus diffuse and specular image-based light from a procedural studio, then mapped through Khronos PBR Neutral and re-encoded to sRGB because every viewport target is `Rgba8Unorm`. Surface edges are hidden, the GTAO pass from `Arctic` adds crease and contact occlusion, and a ground-plane catcher darkens only where the key light is blocked.

![Realistic timber vaulted floor: GGX key light, studio IBL, cached 2048² reverse-Z shadow map on the alpha-blended catcher](../screenshots/realistic/realistic-floor.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 40–62 of `crates/render/src/shaders/ibl.wgsl`. Type the full file in [Step 34 · `ibl.wgsl`](#step-34-cratesrendersrcshadersiblwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ibl.wgsl:40:62"
```

- **Studio bake once (`ibl.wgsl`, `env_map.rs`):** `studio_radiance` is a cool sky gradient over a darker warm floor with a key softbox placed exactly behind `KEY_LIGHT_DIR` and a dimmer fill opposite it; `EnvMap::encode_bake_once` renders it into a `128²` `Rgba16Float` cube with `6` GGX-prefiltered mips (`512` importance samples, roughness `= mip / 5`), a `16²` cosine-convolved irradiance cube (`1024` samples) and a `64²` `Rg16Float` split-sum BRDF LUT, `43` fullscreen passes whose face and mip travel in `instance_index`, so the bake needs no uniforms and its pipelines are dropped after the first frame.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 46–68 of `crates/render/src/shaders/pbr.wgsl`. Type the full file in [Step 36 · `pbr.wgsl`](#step-36-cratesrendersrcshaderspbrwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pbr.wgsl:46:68"
```

- **GGX + Smith + Schlick and split-sum IBL (`pbr.wgsl`):** the key term multiplies the GGX distribution, height-correlated Smith visibility and Schlick Fresnel by `key_visibility`; the ambient term reads irradiance along `n`, the prefiltered cube along `reflect(-v, n)` at `roughness × 5` mips and scales `F0` by the LUT's `(A, B)`, with the roughness-aware Fresnel removing the diffuse share that the specular lobe reflects.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 19–41 of `crates/render/src/shaders/shadow.wgsl`. Type the full file in [Step 35 · `shadow.wgsl`](#step-35-cratesrendersrcshadersshadowwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/shadow.wgsl:19:41"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 105–119 of `crates/render/src/shaders/shadow.wgsl`. Type the full file in [Step 35 · `shadow.wgsl`](#step-35-cratesrendersrcshadersshadowwgsl).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/shadow.wgsl:105:119"
```

- **Explicit reverse-Z shadow convention (`shadow.wgsl`):** the map stores `1` at the light-side near plane, is cleared to `0.0` and compared `GreaterEqual` like the main view, so `textureSampleCompareLevel` returns `1` for a receiver at or nearer the light than the caster; a normal offset of `2` texels × `(1.5 − n·l)` and a negative slope-scaled raster bias (`-2`, `-1.5`) on the casters keep `mm`-scale CAD faces free of acne, and the catcher outputs black at `0.4 ×` the lost key fraction, fading over the outer `45 %` of its radius and `discard`ing wherever the ground is lit.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 27–80 of `crates/render/src/shadow_map.rs`. Type the full file in [Step 38 · `shadow_map.rs`](#step-38-cratesrendersrcshadow_maprs).

```rust
--8<-- "laika_viewer/crates/render/src/shadow_map.rs:27:80"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 159–204 of `crates/render/src/shadow_map.rs`. Type the full file in [Step 38 · `shadow_map.rs`](#step-38-cratesrendersrcshadow_maprs).

```rust
--8<-- "laika_viewer/crates/render/src/shadow_map.rs:159:204"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 136–194 of `crates/render/src/realistic.rs`. Type the full file in [Step 39 · `realistic.rs`](#step-39-cratesrendersrcrealisticrs).

```rust
--8<-- "laika_viewer/crates/render/src/realistic.rs:136:194"
```

- **Scene-fitted, cached key shadow (`shadow_map.rs`, `realistic.rs`):** `fit_light_frustum` builds an orthographic light basis and sizes it with Arvo's box reach, so the texel grid depends only on the scene AABB and never shimmers while orbiting; `ShadowMap::update` redraws only when the `ShadowKey` (`doc_id`, placement revision, `geom_revision`, anchor, bounds, light direction, clip planes) changes, so an idle orbit, a selection or a hover records zero shadow passes. The pass is depth-only (positions + `object_row`, no fragment stage) unless clip planes need `fs_caster`'s discard, skips hidden, wireframe-only, clip-plane and see-through rows in `vs_caster`, and draws the whole opaque index range rather than the camera-culled chunks, so off-screen casters still shadow the view.

## Build

### Step 1 · `crates/render/Cargo.toml`

Declares `L1` `laika-viewer-render` dependencies without UI crates, gating `pollster` off `wasm32` and validating WGSL shaders offline with `naga`.

```toml
--8<-- "laika_viewer/crates/render/Cargo.toml"
```

### Step 2 · `crates/render/src/device.rs`

Defines `DisplayStyle`, `RenderOptions`, the 16-byte-aligned `304 B` `FrameUniform` with camera-rebased clip planes, and the `256 MiB`-clamped `RenderDevice`.

```rust
--8<-- "laika_viewer/crates/render/src/device.rs"
```

### Step 3 · `crates/render/src/shaders/common.wgsl`

Defines the shared `@group(0)` `FrameUniform`, `InstanceRow`, `FLAG_*` bitmasks, `unpack_rgba8`, `cofactor_normal`, and 6-plane `clip_planes_ok` helpers.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/common.wgsl"
```

### Step 4 · `crates/render/src/shaders/ribbon_aa.wgsl`

Implements shared unit-pixel-square `box_cdf` / `band_area` coverage, Reverse-Z `biased_ndc_z`, 2-tap `plane_z` seam visibility, and `tri_dist_px` arrowheads.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon_aa.wgsl"
```

### Step 5 · `crates/render/src/shaders/mesh.wgsl`

Shades instanced `GpuVertex` triangles with `oct32_decode`, cofactor normals, mirrored winding parity, 6-plane `clip_planes_ok` discard, and five CAD display styles.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/mesh.wgsl"
```

### Step 6 · `crates/render/src/shaders/nurbs_surf.wgsl`

Evaluates rational Cox-de Boor `GpuSurfaceSpan` quads (`order ≤ 8`) in the vertex shader with exact quotient-rule `Su × Sv` normals and 6-plane section clipping.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/nurbs_surf.wgsl"
```

### Step 7 · `crates/render/src/shaders/nurbs_curve.wgsl`

Evaluates rational `GpuCurveSpan` segments (`order ≤ 8`) in the vertex shader and extrudes `band_area` AA ribbons and SDF arrowheads against Reverse-Z `plane_z`.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/nurbs_curve.wgsl"
```

### Step 8 · `crates/render/src/shaders/ribbon.wgsl`

Extrudes `9`-vertex `StrokeSegment` capsules and arrowheads with `oct16×2` back-crease culling, `band_area` coverage, and 2-tap `plane_z` seam visibility.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ribbon.wgsl"
```

### Step 9 · `crates/render/src/shaders/point.wgsl`

Renders `4`-vertex `TriangleStrip` integer-snapped Potree splats at unbiased `ndc.z` alongside smooth-ringed CAD `Point` markers tagged with `alpha = 0.5`; `dot_clip`, `cloud_splat` and `dot_color` are shared with the compute point rasterizer.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/point.wgsl"
```

### Step 10 · `crates/render/src/shaders/grid.wgsl`

Generates `123` procedural `CPlane` minor, major, border, and RGB axis lines clipped in homogeneous Reverse-Z clip space.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/grid.wgsl"
```

### Step 11 · `crates/render/src/shaders/clip.wgsl`

Implements `R16Float` ray-crossing parity accumulation (`vs_count`, `fs_count`), multi-plane hatched section caps (`fs_cap`), and logarithmic Eye-Dome Lighting (`fs_edl`).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/clip.wgsl"
```

### Step 12 · `crates/render/src/shaders/ssao.wgsl`

Computes 4-tap `Depth32Float` normals, 3-slice Jimenez GTAO, `24`-tap (`8×3`) 3D floor contact rays, bilateral upsampling, sky `discard`, and exterior silhouettes.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ssao.wgsl"
```

### Step 13 · `crates/render/src/shaders/gizmo.wgsl`

Projects CSS-pixel Gumball handles into the cropped `4× MSAA` sub-tile and composites un-premultiplied resolved texels onto the viewport.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/gizmo.wgsl"
```

### Step 14 · `crates/render/src/shaders/cull.wgsl`

Tests chunk boxes against the frustum, runs a two-level scan of visible counts, and compacts survivors in draw order unless drawing the full buffer is cheaper.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/cull.wgsl"
```

### Step 15 · `crates/render/src/shaders/hzb.wgsl`

Reduces `Depth32Float` to an `R32Float` farthest-depth pyramid, four mips per `8×8`-workgroup dispatch, with texels past odd edges never hiding anything.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/hzb.wgsl"
```

### Step 16 · `crates/render/src/shaders/occlusion.wgsl`

Extends the cull program with the phase-1 gate, cull and scan kernels, the conservative `hzb_visible` box test, phase 2, and the learning kernels.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/occlusion.wgsl"
```

### Step 17 · `crates/render/src/shaders.rs`

Composes all eighteen studio WGSL programs from `common.wgsl`, `ribbon_aa.wgsl`, and pass shaders via `concat!(include_str!(...))` and validates them under `naga` (`points_cs64.wgsl` with the `SHADER_INT64` capabilities).

```rust
--8<-- "laika_viewer/crates/render/src/shaders.rs"
```

### Step 18 · `crates/render/src/pipelines.rs`

Builds vertex buffer layouts, dummy-safe GPU buffers, `GreaterEqual` Reverse-Z pipelines (`TriangleStrip` on `"point"`), `4× MSAA` gizmo pipelines, and `begin_cad_pass`.

```rust
--8<-- "laika_viewer/crates/render/src/pipelines.rs"
```

### Step 19 · `crates/render/src/pass_util.rs`

Provides 2D texture constructors, capacity-reusing `write_or_grow_buf` and `128 MiB` `sync_vbo_chunks` helpers, depth-detached color passes, and pipeline builders.

```rust
--8<-- "laika_viewer/crates/render/src/pass_util.rs"
```

### Step 20 · `crates/render/src/nurbs_pass.rs`

Implements `NurbsGpuPass` (`@group(1)` SSBOs and pipelines for GPU NURBS surfaces and curves) with `write_or_grow_buf` capacity reuse and `0xFF` trailing span fill.

```rust
--8<-- "laika_viewer/crates/render/src/nurbs_pass.rs"
```

### Step 21 · `crates/render/src/widget_mesh.rs`

Lathes the `19,116`-vertex 13-handle Gumball mesh, computes `64 px`-aligned `2×` sub-tile bounds, and tests finiteness and handle coverage.

```rust
--8<-- "laika_viewer/crates/render/src/widget_mesh.rs"
```

### Step 22 · `crates/render/src/packet.rs`

Defines `RowSpan`, `ScenePacket`, Arvo `O(1)` `row_world_bounds`, single-pass `ambient_and_footprint`, and `GizmoDrawState`.

```rust
--8<-- "laika_viewer/crates/render/src/packet.rs"
```

### Step 23 · `crates/render/src/gizmo_gpu.rs`

Manages monotonically grown `4× MSAA` Gumball tile textures (`GizmoOverlayGpu`) and records the sub-tile render and alpha-composite passes.

```rust
--8<-- "laika_viewer/crates/render/src/gizmo_gpu.rs"
```

### Step 24 · `crates/render/src/cull.rs`

Builds `≤ 3072`-index `CullChunk`s and `CullPass`, which dispatches the cull and scan kernels and the indirect compaction before the base pass; its `occlusion` switch keeps frustum culling only.

```rust
--8<-- "laika_viewer/crates/render/src/cull.rs"
```

### Step 25 · `crates/render/src/hzb.rs`

Owns `HzbPass`: the padded power-of-two pyramid, one bind group per four-mip dispatch over the frame's depth texture, and the all-mip test bind group.

```rust
--8<-- "laika_viewer/crates/render/src/hzb.rs"
```

### Step 26 · `crates/render/src/occlusion_mode.rs`

Detects camera cuts and reads the GPU's occlusion decision back a few frames late, so frames where occlusion does not pay skip its passes.

```rust
--8<-- "laika_viewer/crates/render/src/occlusion_mode.rs"
```

### Step 27 · `crates/render/src/occlusion.rs`

Records phase 1, the pyramid and phase 2 before the base pass, the learning step after it, and exposes the frame's pyramid through `SceneGpu::hzb`.

```rust
--8<-- "laika_viewer/crates/render/src/occlusion.rs"
```

### Step 28 · `crates/render/src/scene_gpu.rs`

Owns `SceneGpu` buffers, paged stroke/marker chunks, `NurbsGpuPass`, `CullPass`, `OcclusionPass`, and cached bind groups, syncing geometry vs instance revisions via `write_or_grow_buf` or, for changed rows only, `write_dirty_rows`.

```rust
--8<-- "laika_viewer/crates/render/src/scene_gpu.rs"
```

### Step 29 · `crates/render/src/scene_draw.rs`

Implements `SceneGpu` frame-uniform preparation and the Reverse-Z base (indirect when culled), opaque-triangle, `0..4` point-strip, `depth_bg`-cached `0..9` ribbon overlay, and gizmo draw methods.

```rust
--8<-- "laika_viewer/crates/render/src/scene_draw.rs"
```

### Step 30 · `crates/render/src/edl.rs`

Defines the `80 B` `CapUniform` and `EdlPass` with cached `cloud_color_view` / `cloud_depth_view` bind groups and `release_if_idle` (`4×4`) bypass when EDL is inactive, drawing cloud points through `PointRaster` (compute) or splats.

```rust
--8<-- "laika_viewer/crates/render/src/edl.rs"
```

### Step 31 · `crates/render/src/clip.rs`

Implements `SectionPass` with six per-plane `CapUniform` slots, cached `count_bgs` / `cap_bgs` bind groups, lazy `R16Float` targets, and `EdlPass` delegation.

```rust
--8<-- "laika_viewer/crates/render/src/clip.rs"
```

### Step 32 · `crates/render/src/ssao.rs`

Implements the `144 B` `SsaoUniform` and `SsaoPass` (`release_if_idle`), driving DPR-scaled `R8Unorm` ping-pong targets and cached bind groups across `fs_ao`, `fs_blur_x`, and `fs_composite_y`.

```rust
--8<-- "laika_viewer/crates/render/src/ssao.rs"
```

### Step 33 · `crates/render/src/composer.rs`

Defines `FrameComposer` uniting `SceneGpu`, `SectionPass`, `SsaoPass`, and the lazily built `RealisticPass` to encode the cull and occlusion dispatches and orchestrate all six Reverse-Z studio passes with revision-cached `ambient_and_footprint`.

```rust
--8<-- "laika_viewer/crates/render/src/composer.rs"
```

### Step 34 · `crates/render/src/shaders/ibl.wgsl`

Bakes the procedural Z-up studio (sky gradient, darker floor, key and fill softboxes) into the GGX-prefiltered specular cube, the cosine irradiance cube and the split-sum BRDF LUT from `instance_index`-addressed fullscreen passes.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/ibl.wgsl"
```

### Step 35 · `crates/render/src/shaders/shadow.wgsl`

Declares the `128 B` `Realistic` uniform and `@group(1)` IBL + comparison-sampler bindings, `key_visibility` reverse-Z `3×3` PCF, the depth-only `vs_caster` / clip-discarding `fs_caster`, and the rim-faded shadow-catcher quad.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/shadow.wgsl"
```

### Step 36 · `crates/render/src/shaders/pbr.wgsl`

Shades `fs_pbr` solids with GGX, height-correlated Smith and Schlick Fresnel under the key light plus split-sum IBL, then applies Khronos PBR Neutral and sRGB encoding while keeping `mesh.wgsl`'s clipping, cut-tint and selection rules.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pbr.wgsl"
```

### Step 37 · `crates/render/src/env_map.rs`

Owns `EnvMap`, the `Rgba16Float` specular (`128²`, `6` mips) and irradiance (`16²`) cubes, the `Rg16Float` BRDF LUT, and the one-shot `encode_bake_once` that drops its pipelines after recording `43` passes.

```rust
--8<-- "laika_viewer/crates/render/src/env_map.rs"
```

### Step 38 · `crates/render/src/shadow_map.rs`

Defines `KEY_LIGHT_DIR`, the AABB-fitted reverse-Z `fit_light_frustum`, `ShadowKey` and the cached `2048²` `ShadowMap` whose `update` redraws the depth-only caster pass only when the key changes.

```rust
--8<-- "laika_viewer/crates/render/src/shadow_map.rs"
```

### Step 39 · `crates/render/src/realistic.rs`

Implements `RealisticPass`: the `128 B` `RealisticUniform`, revision-cached scene bounds, catcher placement under the lowest point, and the `fs_pbr` opaque, translucent and catcher pipelines that `FrameComposer` binds at `@group(1)`.

```rust
--8<-- "laika_viewer/crates/render/src/realistic.rs"

### Step 40 · `crates/render/src/shaders/points_box.wgsl`

Declares the `PointBatch` and `CloudNode` records, the per-chunk `RasterParams`, row-transformed node boxes, the inflated frustum test, the `box_occluded` Hi-Z hook and projected node spacing.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/points_box.wgsl"
```

### Step 41 · `crates/render/src/shaders/points_raster.wgsl`

Projects one point of a kept batch per thread with the shared `dot_clip` and `cloud_splat`, and maps footprint offsets to pixel indices behind the disc, viewport and scene-depth tests.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/points_raster.wgsl"
```

### Step 42 · `crates/render/src/shaders/points_cs64.wgsl`

Keeps the nearest point per pixel with one `atomicMax` on the `u64` depth-then-id key.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/points_cs64.wgsl"
```

### Step 43 · `crates/render/src/shaders/points_cs32.wgsl`

Splits the key into a `u32` depth pass and an id pass for browsers without 64-bit atomics.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/points_cs32.wgsl"
```

### Step 44 · `crates/render/src/shaders/points_lod.wgsl`

Selects octree nodes level by level by projected spacing, frustum and point budget in one workgroup.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/points_lod.wgsl"
```

### Step 45 · `crates/render/src/shaders/points_compact.wgsl`

Keeps visible batches of selected nodes and writes the indirect raster dispatch size.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/points_compact.wgsl"
```

### Step 46 · `crates/render/src/shaders/points_resolve.wgsl`

Turns each pixel's winning marker index into colour and `frag_depth` in a full-screen pass.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/points_resolve.wgsl"
```

### Step 47 · `crates/render/src/points_cs_data.rs`

Builds level-ordered node tables, implicit nodes for clouds without an octree, splat runs for CAD points, and chunk-split `128`-point batches.

```rust
--8<-- "laika_viewer/crates/render/src/points_cs_data.rs"
```

### Step 48 · `crates/render/src/points_cs_pipes.rs`

Creates the bind-group layouts and the LOD, compaction, raster and resolve pipelines, building the `u64` raster only on devices with `POINT_RASTER_FEATURES`.

```rust
--8<-- "laika_viewer/crates/render/src/points_cs_pipes.rs"
```

### Step 49 · `crates/render/src/points_cs_gpu.rs`

Uploads per-chunk positions and batches, sizes the per-pixel buffer within the storage-binding limit, and caches bind groups by buffer identity.

```rust
--8<-- "laika_viewer/crates/render/src/points_cs_gpu.rs"
```

### Step 50 · `crates/render/src/points_cs.rs`

Chooses splats, `u64` or `u32` per frame, rebuilds tables per geometry revision, and records the LOD, compaction, raster and resolve work.

```rust
--8<-- "laika_viewer/crates/render/src/points_cs.rs"
```

### Step 51 · `crates/render/src/dirty_rows.rs`

Coalesces changed rows into byte ranges (`row_ranges`), keeps the visible solid box in the `SolidBlocks` tree, and writes only the changed instance and translation rows in `SceneGpu::write_dirty_rows` and `write_instance_rows`.

```rust
--8<-- "laika_viewer/crates/render/src/dirty_rows.rs"
```

### Step 52 · `crates/render/src/shaders/overlay_cull.wgsl`

Culls `≤ 64`-item overlay chunks against the pixel-padded frustum and the ink pyramid (`cs_overlay_cull`), writes each slot's culled or full `DrawIndirect` pair (`cs_overlay_scan`), and copies kept item ids into each slot's region in draw order (`cs_overlay_compact`); composed after `common.wgsl` and `cull.wgsl`.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/overlay_cull.wgsl"
```

### Step 53 · `crates/render/src/overlay_chunks.rs`

Splits strokes, markers and NURBS curve segments into chunks that never cross a row, records each chunk's local box, pixel size and flags, and groups them into slots (one per kind and `128 MiB` page) with `256 B`-aligned id regions.

```rust
--8<-- "laika_viewer/crates/render/src/overlay_chunks.rs"
```

### Step 54 · `crates/render/src/overlay_draw.rs`

Builds the `vs_pull` ribbon, marker and curve pipelines, one bind group per slot (its page and its id region), and `draw_culled`, which issues each slot's culled and full indirect draws.

```rust
--8<-- "laika_viewer/crates/render/src/overlay_draw.rs"
```

### Step 55 · `crates/render/src/overlay_cull.rs`

Owns the overlay cull buffers, the ink pyramid (`HzbPass::from_source("cs_from_ink")`) and `encode_overlay_cull`, which decides per call whether culling and the pyramid can pay and records cull, scan and compaction in one compute pass.

```rust
--8<-- "laika_viewer/crates/render/src/overlay_cull.rs"
```

### Step 56 · `crates/render/src/overlay_sync.rs`

Rebuilds chunks per geometry revision, rebinds after buffer changes, and keeps each row's overlay box in world space for the CPU frustum estimate (`frustum_work`).

```rust
--8<-- "laika_viewer/crates/render/src/overlay_sync.rs"
```

### Step 57 · `crates/render/src/shaders/pull.wgsl`

GPU scene v2 vertex pulling, composed after `common.wgsl` into `mesh.wgsl`, `clip.wgsl`, the `Realistic` shaders and `pick.wgsl`: binds the pool and the draw list at `@group(2)` and turns an index (`pulled`) or a pick vertex (`pulled_tri`) into a vertex with its row, colour and mesh-local triangle.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/pull.wgsl"
```

### Step 58 · `crates/render/src/shaders/scene2.wgsl`

The GPU scene v2 culling records (`InstanceCull`, `Mesh`, `Cluster`, `Scene2Params`), the `work` and `args` layouts, workgroup block scans, the row search over item offsets, Arvo row and cluster boxes and the frustum test; composed after `common.wgsl`.

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/scene2.wgsl"
```

### Step 59 · `crates/render/src/shaders/scene2_cull.wgsl`

Culls rows (`cs_rows`, `cs_row_scan`) and `(row, cluster)` items (`cs_items`, `cs_item_scan`), writes the indexed and pick draw arguments, and expands the kept items into indices or pick entries (`cs_expand`).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/scene2_cull.wgsl"
```

### Step 60 · `crates/render/src/shaders/scene2_occl.wgsl`

Two-phase Hi-Z occlusion for the pool: the pyramid box test, phase-1 items seen last frame, phase-2 items the pyramid cannot hide with their history for the next frame, and the learning pass and decision (`cs_decide`).

```wgsl
--8<-- "laika_viewer/crates/render/src/shaders/scene2_occl.wgsl"
```

### Step 61 · `crates/render/src/packet_pool.rs`

Converts between packet layouts (`pooled`, `unpool`), counts pairs and triangles, decides whether per-frame GPU culling pays (`chain_pays`) and whether every v2 buffer fits one `128 MiB` storage binding (`pool_fits`).

```rust
--8<-- "laika_viewer/crates/render/src/packet_pool.rs"
```

### Step 62 · `crates/render/src/scene2_pipes.rs`

Builds the pull and compute bind group layouts (`4` and `6` storage buffers plus a uniform, within WebGPU's `8` storage buffers per stage), the eight culling pipelines and the pulled opaque, translucent, `XRay` and depth-only mesh pipelines.

```rust
--8<-- "laika_viewer/crates/render/src/scene2_pipes.rs"
```

### Step 63 · `crates/render/src/scene2.rs`

Defines the `32 B` `InstanceCull`, computes it from an `InstanceRow` and the mesh box (`instance_cull`), and owns the GPU scene v2 buffers, bind groups, pipelines and the stale flag of the static draw list.

```rust
--8<-- "laika_viewer/crates/render/src/scene2.rs"
```

### Step 64 · `crates/render/src/scene2_upload.rs`

Uploads the pool and every `InstanceCull` after a geometry change, writes only the dirty rows' `InstanceCull`s after a move (`write_rows`), and rebinds the compute and pull bind groups.

```rust
--8<-- "laika_viewer/crates/render/src/scene2_upload.rs"
```

### Step 65 · `crates/render/src/scene2_cull.rs`

Syncs GPU scene v2 with the packet, records the culling chain per mode (`encode_chain`), draws the pulled list indexed or as pick triangles, and runs frustum or two-phase occlusion culling for the pool (`encode_cull2`, `encode_learn2`).

```rust
--8<-- "laika_viewer/crates/render/src/scene2_cull.rs"
```

### Step 66 · `crates/render/src/realistic_pipes.rs`

Builds the `Realistic` PBR opaque, translucent and shadow-catcher pipelines and the two pulled PBR pipelines.

```rust
--8<-- "laika_viewer/crates/render/src/realistic_pipes.rs"
```

### Step 67 · `crates/render/src/gpu_path.rs`

Lets a phone draw every shape directly: `GpuPath::Plain` switches off the compute steps that sort out hidden shapes and limits the picture to `1.6` million pixels. The picture stays the same; only the work differs.

```rust
--8<-- "laika_viewer/crates/render/src/gpu_path.rs"
```

## Run and observe

Check Clippy lints, run offline `naga` shader and Gumball mesh unit tests, and verify `wasm32` compilation:

```sh
cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings
cargo xtest -p laika-viewer-render
cargo check -p laika-viewer-render --target wasm32-unknown-unknown
```

The four Stage 04 tests (`all_studio_wgsl_shaders_parse_cleanly_under_naga`, `gizmo_mesh_is_finite_bounded_and_covers_all_13_handles`, `ranges_join_short_gaps_and_keep_long_ones` and `plain_path_limits_the_picture_of_a_large_phone`) run headlessly without a display server.

## Predict and try

Predict how `sync_vbo_chunks` and `grid_pipe` behave on large clouds and `Arctic` floor shadows, then run each test filter:

1. **`10M`-point `MarkerDot` upload (`pass_util.rs:119`):** How many `VERTEX` buffers does `sync_vbo_chunks` allocate for `10,000,000` `MarkerDot` records (`320,000,000 B`), and how many vertex shader invocations run per frame with `PrimitiveTopology::TriangleStrip`?
2. **Grid `depth_write` vs floor shadows (`scene_gpu.rs:152`):** What happens in `ssao.wgsl` (`fs_ao` and `fs_blur_x`) if `grid_pipe` sets `depth_write = true`?

```sh
cargo xtest -p laika-viewer-render -- all_studio_wgsl_shaders_parse_cleanly_under_naga --nocapture
cargo xtest -p laika-viewer-render -- gizmo_mesh_is_finite_bounded_and_covers_all_13_handles --nocapture
```

- **`128 MiB` VBO chunks & `TriangleStrip`:** `MAX_VBO_CHUNK_BYTES / 32 = 4,194,304` points per chunk splits `10M` points into `3` buffers (`4.19M + 4.19M + 1.61M`, each `≤ 128 MiB < 256 MiB`) and invokes `40,000,000` vertices (`0..4` per splat).
- **Floor depth invariant:** `ssao.wgsl` classifies `z > 0.0` as solid GTAO and `z ≤ 0.0` as ground plane; writing `z > 0.0` on grid lines would reject bilateral taps across `(zq > 0.0) != is_solid` and carve bright grid tracks through floor shadows.

## Question and answer

**Why evaluate standalone `NurbsSurface` and `NurbsCurve` spans inside `nurbs_surf.wgsl` and `nurbs_curve.wgsl` instead of caching CPU-tessellated `GpuVertex` and `StrokeSegment` arrays?**

??? tip "Answer"
    A `100`-surface CAD model subdivided to `64×64` quads requires `1.64M` `GpuVertex` structs (`39.3 MB`) plus CPU Cox-de Boor evaluation latency, whereas `NurbsGpuTable` uploads compact `4×4` homogeneous control points and `64 B` `GpuSurfaceSpan` descriptors (`< 40 KB`) and evaluates exact `Su × Sv` quotient-rule normals per vertex in parallel on the GPU.

## Validation

Confirm zero warnings from `cargo clippy -p laika-viewer-render --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, passing `naga`, Gumball and row-range tests from `cargo xtest -p laika-viewer-render`, clean `wasm32-unknown-unknown` compilation, and isolated `Stage 04` verification via `laika-viewer-cli verify-stages`.

# Tutorial 13 · Zero-JS WebAssembly viewer, Trunk bundle and Chrome WebGPU

## Goal

Complete the root `laika_viewer` WebAssembly crate (`Cargo.toml`, `src/lib.rs`, `Trunk.toml`, `index.html`, `src/scene.rs`, `src/live.rs`, `src/url_params.rs`, `src/text_overlay.rs`, `src/stage_fetch.rs`, and `src/stage_host.rs`, plus workspace attribution and boundary documents) so the entire `L0`–`L6` CAD, Potree 2.0 point-cloud, and Stage presentation workspace compiles into a standalone zero-JavaScript WebAssembly bundle via `trunk build` and runs over browser WebGPU.

![Two-bay continuous colonnade with perforated BRep plinths, double-curved NURBS bay vaults, and perimeter ellipse running identically on native desktop and browser WebGPU](../screenshots/tutorials/t12.png)

## How it works

When Trunk's generated WebAssembly loader instantiates `laika_viewer_bg.wasm`, `#[wasm_bindgen(start)] pub fn run_web()` boots the application directly on `<canvas id="canvas">` without handwritten `.js` or `.ts` glue files:

- **Firewall scene routing, `#session=` hash bridge, and Potree sibling prefetch (`src/scene.rs`):** `start_on_canvas` checks `window.location.hash` first so Python notebooks and scripts can pass inline `#session=<base64>` protobuf scenes (`decode_hash`) with zero server uploads. Otherwise `route_with_path` resolves `?scene=`, clean single-page URL paths (`/laika/view_lines` served via static `404.html` fallback), `?live=1`, or the bundled `scenes/view_floor.yaml` (`654`-object timber floor assembly, falling back to `doc.demo_scene` when offline without assets). Both `safe_scene` and `path_scene` reject `..`, `//`, `:`, leading `/`, `.html`, and dotfiles before issuing any `fetch`, and `scene::load` automatically prefetches sibling `hierarchy.bin` and `octree.bin` buffers via `potree2_sibling_paths` whenever a manifest references a Potree 2.0 `metadata.json`.
- **Pre-fit URL parameters and race-free conditional live polling (`src/url_params.rs`, `src/live.rs`, `src/lib.rs`):** `apply_url_params` runs *before* `doc.camera.fit_bounds` so `?ortho=1` switches `OrbitCamera` to orthographic projection prior to computing initial `distance_m`. When `?live=1` is active, `live.rs` polls with `RequestCache::NoCache` and conditional `GET` headers (`If-None-Match` and `If-Modified-Since` → `304 Not Modified`), falling back to 64-bit `fnv1a_64` content hashing on static servers that omit validators. Both `?live=1` and `reload_scene` (guarded against out-of-order network completions by monotonic `RELOAD_GEN`) swap geometry through `hot_swap_scene`, preserving `(camera, display, cplane, active_layer)` in place.
- **3D camera-rebased `$TeX$` overlays and 6-step `StageHost` lockstep (`src/text_overlay.rs`, `src/stage_fetch.rs`, `src/stage_host.rs`):** Attaching `StageHost` via `LaikaWorkbench::with_stage` connects `CadTextPainter`—rendering cached `NewCM` OpenType `MATH` equations and `View Names` over 3D CAD anchors—and drives interactive `?stage=<deck>` presentations in per-frame lockstep between WebGPU `Scene3` on the left and `Presentation::paint_mode` on the right.

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md) through [Tutorial 12](tutorial-thirteen-stage.md). Owns **12 root files** (`214` workspace files total across Stages `01..=13`):

1. `Cargo.toml`
2. `src/lib.rs`
3. `Trunk.toml`
4. `index.html`
5. `AGENTS.md`
6. `ATTRIBUTION.md`
7. `src/scene.rs`
8. `src/live.rs`
9. `src/url_params.rs`
10. `src/text_overlay.rs`
11. `src/stage_fetch.rs`
12. `src/stage_host.rs`

### Final workspace completion (`Stage 13`)

Replace the incremental root `Cargo.toml` with the complete workspace manifest in Step 1 (adding `log = "0.4"` and `[target.'cfg(target_arch = "wasm32")'.dependencies]`) and replace `src/lib.rs` with the full WebAssembly + `StageHost` entry point in Step 2.

## Core code walkthrough

### Pre-fit `?ortho=1` startup, DPR coordinate mapping, and `RELOAD_GEN` `hot_swap_scene` (`src/lib.rs:129:205`)

![Browser #canvas CSS, WebGPU backing buffer, and egui logical DPR coordinate mapping plus 3D rebased TeX overlays](../screenshots/tutorials/explain-12-web.png)

```rust
--8<-- "laika_viewer/src/lib.rs:129:205"
```

Notice the startup ordering in `start_on_canvas`: `apply_url_params(&mut doc, &search)` executes on line `132` *before* `doc.camera.fit_bounds(&bounds, window_aspect(&window))` on lines `133`–`136`. If a link specifies `?ortho=1` alongside `?lit=1`, `?arctic=1`, or `?edl=0.35`, `doc.camera.orthographic` is already `true` when `fit_bounds` computes the target distance, preventing half-angle perspective vs orthographic framing mismatches on the first rendered frame. Once `WebRunner::start` mounts `LaikaWorkbench`, `#canvas` receives `data-laika-ready="1"` and `data-laika-objects="<N>"` (or `data-laika-error` if WebGPU initialization fails).

During live scene updates, `reload_scene` increments the thread-local generation counter `RELOAD_GEN` (`my_gen`) before spawning its async fetch and applies the result only if `RELOAD_GEN == my_gen`, preventing a slower earlier request from overwriting a newer scene. Inside `hot_swap_scene`, `(cam, disp, cp, layer)` are cloned prior to `app.doc.load_session(scene.session, layer)` and restored immediately afterward—updating all 3D geometry and `#canvas[data-laika-objects]` without jarring the user's camera angle, `CPlane`, or shading mode.

### Path-escape firewall, `404.html` SPA routing, and conditional `NoCache` + `fnv1a_64` live polling (`src/scene.rs:38:95`, `src/live.rs:200:236`)

```rust
--8<-- "laika_viewer/src/scene.rs:38:95"
```

```rust
--8<-- "laika_viewer/src/live.rs:200:236"
```

Static hosts such as GitHub Pages serve unknown subpaths by returning `404.html` (`cp dist/index.html dist/404.html` in CI) while preserving `window.location.pathname` (for example `/laika/view_lines`). `path_scene` extracts that trailing slug into `scenes/view_lines.yaml` while rejecting mount roots (`""`, `"laika"`), `.html` pages, dots/dotfiles, colons, double slashes `//`, and `..` parent traversals; `safe_scene` applies the same traversal firewall to `?scene=` query values.

For `?live=1` polling (`default 5.0 s`, configurable via `?poll=<sec>` clamped to `[1, 3600]`), `fetch_checked` configures `web_sys::RequestCache::NoCache` so the browser always revalidates with the origin server, attaching `If-None-Match` (`ETag`) and `If-Modified-Since` (`Last-Modified`) headers from `Revisions`. When nothing has changed, standards-compliant servers reply with `304 Not Modified` (`Some(None)`) and transfer zero payload bytes; when a `200 OK` body arrives (including from minimal local file servers that omit validator headers), `Revisions::record_changed` hashes the payload with 64-bit FNV-1a (`fnv1a_64`, `0xcbf2_9ce4_8422_2325` offset basis) and triggers `hot_swap_scene` strictly when bytes actually differ.

### `CadTextPainter` 3D `$TeX$` overlays and 6-step `StageHost` lockstep (`src/stage_host.rs:217:230`)

```rust
--8<-- "laika_viewer/src/stage_host.rs:217:230"
```

`StageHost` implements `StageIntegration` for both standard CAD scenes and full-window `?stage=` presentations:

- **`CadTextPainter` (`src/text_overlay.rs`):** Caches up to `MAX_EXPR_CACHE = 256` laid-out `Expr` blocks (`typeset` for pure `$...$` math strings such as `$F_{ji} = q_{ij}\ell_{ij}$` and `prose` for mixed text). On each frame, `paint` resolves 3D entity anchors (`entity_label_anchor_mm`), projects them into logical `egui` points with camera-anchored `f64` rebasing (`project_mm_to_rect`), and stamps Euclidean-haloed `swash` glyph quads via `paint_expr_at` (or dark rounded `paint_nameplate_pill` badges on single-selected objects)—re-projecting smoothly at `60 fps` with zero per-frame TeX re-parsing.
- **6-step `StageHost::show_stage` lockstep (`src/stage_host.rs`):** Every rendered presentation frame executes six ordered steps: **(1)** `scene3.sync_camera` updates the orthographic `Document` camera from `pres.stage` + user orbit/zoom deltas and returns the exact affine `Lens`, **(2)** `pres.stage.lens = Some(lens)` binds that `Lens` into `Stage`, **(3)** `pres.stage.frame(now_ms)` evaluates 3D `objects3` and places collision-avoiding 3D compass labels through `Lens`, **(4)** `scene3.sync_objects` populates trimmed millimetre `laika_rs` `Point`/`Line`/`Polyline` entities when dirty, **(5)** `vp.draw_passive_rect` renders the left WebGPU viewport into `rect_3d`, and **(6)** `pres.paint_mode(..., true)` composites 4-layer spatial halos, `24.0 × 14.4 px` arrowheads, open-ring nodes, and right-pane equations and matrices on top.

## Build

### Step 1 · `Cargo.toml`

Complete the `13`-member (`"."` + `12` crate/app subdirectories) workspace manifest with `[workspace.lints]` (`unsafe_code = "deny"`, `unwrap_used = "deny"`, `expect_used = "deny"`), `wasm32`-scoped browser dependencies, `[profile.dev.package."*"] opt-level = 2`, and `lto = "thin"` release optimization.

```toml
--8<-- "laika_viewer/Cargo.toml"
```

### Step 2 · `src/lib.rs`

Re-export all `10` `L0`–`L6` library crates and wire `#[cfg(target_arch = "wasm32")] mod web_app` (`run_web`, `start_on_canvas`, `hot_swap_scene`, `RELOAD_GEN`-guarded `reload_scene`, `execute_command_json`, and `ui_state_json`).

```rust
--8<-- "laika_viewer/src/lib.rs"
```

### Step 3 · `Trunk.toml`

Configure standalone zero-hook Trunk `0.21.14` bundling (`public_url = "./"`, `no_sri = true`, port `8770` with `Cache-Control = "no-store"` in dev serve) so `dist/` works at both `/` and subpath deployments.

```toml
--8<-- "laika_viewer/Trunk.toml"
```

### Step 4 · `index.html`

Mount full-viewport `<canvas id="canvas">` (`100vw × 100dvh`, `touch-action: none`) with Trunk `data-trunk rel="rust"` and `copy-dir` links for `assets/scenes` and `examples/stage` (`decks`), plus the bottom-right `#viewer-docs` link to `docs/`.

```html
--8<-- "laika_viewer/index.html"
```

### Step 5 · `AGENTS.md`

Record the workspace's layer boundaries (`L0`–`L6`), panic-free lint policy, SI-metre / millimetre unit boundary rules, and naming conventions alongside the source tree.

```markdown
--8<-- "laika_viewer/AGENTS.md"
```

### Step 6 · `ATTRIBUTION.md`

Document the permissive licenses covering bundled `Noto Sans` (SIL OFL 1.1), `New Computer Modern 8.1.1` (GUST Font License 1.0), and institutional Stage deck marks.

```markdown
--8<-- "laika_viewer/ATTRIBUTION.md"
```

### Step 7 · `src/scene.rs`

Implement `data_base`, traversal-safe `safe_scene` and `path_scene`, `route_with_path`, `#session=<base64>` `decode_hash`, and `wasm32` `load` (automatically prefetching Potree 2.0 `hierarchy.bin` and `octree.bin` siblings via `potree2_sibling_paths`), together with routing and hash-session unit tests.

```rust
--8<-- "laika_viewer/src/scene.rs"
```

### Step 8 · `src/live.rs`

Implement `fnv1a_64`, `LiveConfig::parse`, `Revisions`, and `spawn_poller` / `fetch_checked` using `RequestCache::NoCache` conditional `GET` requests (`If-None-Match` / `If-Modified-Since` → `304 Not Modified`) plus 64-bit FNV-1a byte-hash change detection.

```rust
--8<-- "laika_viewer/src/live.rs"
```

### Step 9 · `src/url_params.rs`

Apply URL query parameters (`?style=`, `?arctic=`, `?shadows=`, `?lit=`/`?lighting=`, `?outlines=`, `?outline=`, `?ortho=`, `?opacity=`, `?edl=`, `?point_size=`/`?cloud=`, `?nogrid`, `?chrome=0`, `?ground=0`, and semicolon-separated `?cmd=...`) and install the origin-validated (`same_origin || from_parent`) `postMessage` reload listener.

```rust
--8<-- "laika_viewer/src/url_params.rs"
```

### Step 10 · `src/text_overlay.rs`

`CadTextPainter` caches up to `256` `NewCM` `Expr` layouts and renders haloed 3D `$TeX$` / prose `Text` annotations and `View Names` (plus single-selection `paint_nameplate_pill` badges) at camera-anchored 3D entity coordinates.

```rust
--8<-- "laika_viewer/src/text_overlay.rs"
```

### Step 11 · `src/stage_fetch.rs`

Map short `?stage=` aliases (`01`/`tna` → `thrust-network_analysis_one_node`, `fd` → `force-density`, `matrices` → `force-density-matrices`, `interaction` → `tutorials-interaction`, ...) and fetch `index.yaml`, chapter `.yaml` files, and referenced PNGs from local `decks/<slug>/` or `{data_base}stage/<slug>/`.

```rust
--8<-- "laika_viewer/src/stage_fetch.rs"
```

### Step 12 · `src/stage_host.rs`

`StageHost` implements `StageIntegration`—loading decks locally or asynchronously, handling 3D left-pane orbit/zoom drags and 2D right-pane click-advance, executing the 6-step `Scene3` ↔ `Stage` per-frame lockstep, and delegating `paint_cad_text` to `CadTextPainter`.

```rust
--8<-- "laika_viewer/src/stage_host.rs"
```

## Run and observe

Verify all `13` stages end-to-end (including the isolated standalone `trunk build` inside `target/stage-verify/13-web-stage-complete`), regenerate the `26` tutorial figures, and build or serve the release WebAssembly bundle:

```sh
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- verify-stages
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- render-tutorials
trunk build --release
```

Run `trunk serve --port 8770` and open `http://127.0.0.1:8770/?data=off` in a WebGPU-enabled browser to orbit the `654`-object timber floor assembly, press `A` for Arctic GTAO + floor contact shadows, drag-and-drop a Potree 2.0 trio (`metadata.json` + `hierarchy.bin` + `octree.bin`) onto `#canvas`, or open `?stage=thrust-network_analysis_one_node&data=off` to step through interactive 3D-Left / 2D-Right structural derivations.

### Web and Desktop Workflow Reference

| Workflow | Browser WebGPU (`trunk serve` / static host) | Standalone Desktop (`cargo run -p laika-viewer`) |
| --- | --- | --- |
| **Default unlit CAD view** | `http://127.0.0.1:8770/?data=off` | `cargo run -p laika-viewer -- assets/scenes/view_floor.yaml` |
| **Directional Lighting / Arctic GTAO** | `?lit=1`, `?arctic=1`, press `A`, or `view.lighting` / `view.arctic` | `--lit`, `--arctic`, press `A`, or `view.lighting` / `view.arctic` |
| **Potree 2.0 (`metadata.json` + `hierarchy.bin` + `octree.bin`)** | `?scene=...`, `open <url>/metadata.json`, or drag-and-drop / multi-select all 3 files | `cargo run -p laika-viewer -- path/to/potree_dir --edl 0.35 --point-size 5`, or drag folder |
| **`.ply` / `.xyz` / `.pb` / `.obj` / `.laika`** | `?scene=`, `open` / `import` picker, `#session=<base64>`, or drag-and-drop | Positional CLI paths, `open <path>` / `import <path>`, or drag-and-drop |
| **Point-cloud splat size & EDL** | `?point_size=5&edl=0.35` or `view.point_size 5` / `view.edl 0.35` | `--point-size 5 --edl 0.35` or `view.point_size 5` / `view.edl 0.35` |
| **Export `.laika` / `.obj` / PNG** | `save`, `export`, `view.screenshot` (browser Blob downloads) | `save scene.laika`, `export mesh.obj`, `view.screenshot vp.png`, or `--capture vp.png` |

## Predict and try

1. **Path firewall, `#session=` hash bridge, and `fnv1a_64` live validators:** Run the `2` root crate unit tests:

```sh
cargo xtest -p laika_viewer -- --nocapture
```

`short_path_routing_and_hash_session_bridge_obey_safety_invariants` confirms `/laika/view_lines` routes to `scenes/view_lines.yaml` while `/laika/index.html`, `/laika/..`, `/a//b`, and `/.env` return `None`, and `live_config_and_fnv1a_validators_detect_republished_bytes` confirms `Revisions::record_changed` returns `false` when an updated `ETag` serves identical `"abc"` bytes and `true` as soon as `"def"` is published.

2. **DOM readiness attributes:** Open `http://127.0.0.1:8770/?data=off&ortho=1&cmd=solid.block_with_hole+0,0,920+220+220+60+65` and predict `#canvas`'s attributes after `start_on_canvas` completes: `view_floor.yaml` loads `654` objects, `?ortho=1` sets orthographic projection before `fit_bounds`, and `?cmd=` adds `1` perforated block—setting `data-laika-ready="1"` and `data-laika-objects="655"`.

## Question and answer

**How does a single Rust workspace produce a native desktop GUI, a headless CLI and MCP server, and a zero-JS WebAssembly browser app without code duplication?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Trace which crates depend on `wgpu` vs `egui`/`eframe` vs OS windowing across `L0` (`model`), `L1` (`geometry`, `mesh`, `render`), `L3` (`doc`), `L4` (`io`), `L5` (`engine`), and `L6` (`ui-egui`, `stage`, `mcp`).

    **The answer:** Keeping `L0`–`L5` and `mcp` free of UI and windowing toolkits lets `laika-viewer-cli` run batch modeling, MCP stdio serving, and offscreen `wgpu` rendering on headless servers, while `L6` (`ui-egui` + `stage`) targets `eframe` and `egui_wgpu` abstractly—so native desktop (`eframe::run_native`) and browser WebGPU (`eframe::WebRunner`) compile the exact same `LaikaWorkbench` state machine.

## Validation

Run `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtest -p laika_viewer`, `laika-viewer-cli verify-stages`, and `trunk build --release` to verify all `214` workspace files across Stages `01..=13`.

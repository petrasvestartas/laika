# Tutorial 13 · Zero-JS WebAssembly viewer, Trunk bundle and Chrome WebGPU

## Goal

Complete the root `laika_viewer` WebAssembly crate (`Cargo.toml`, `src/lib.rs`, `Trunk.toml`, `index.html`, `src/scene.rs`, `src/live.rs`, `src/url_params.rs`, `src/text_overlay.rs`, `src/stage_fetch.rs`, and `src/stage_host.rs`, plus workspace attribution and boundary documents) so the entire `L0`–`L6` CAD, Potree 2.0 point-cloud, and Stage presentation workspace compiles into a standalone zero-JavaScript WebAssembly bundle via `trunk build` and runs over browser WebGPU.

![Two-bay continuous colonnade with perforated BRep plinths, double-curved NURBS bay vaults, and perimeter ellipse running identically on native desktop and browser WebGPU](../screenshots/tutorials/t12.png)

## How it works

When Trunk's generated WebAssembly loader instantiates `laika_viewer_bg.wasm`, `#[wasm_bindgen(start)] pub fn run_web()` boots the application directly on `<canvas id="canvas">` without handwritten `.js` or `.ts` glue files:

- **Instant WebGPU shell, parallel `<link rel="preload">` scene stream, and `-48.3%` gzip `.wasm` diet (`Cargo.toml`, `index.html`, `src/lib.rs`, `src/scene.rs`):** `<head>` preloads `scenes/view_floor.yaml` and `scenes/view_floor.pb` (`as="fetch" crossorigin`) at `t = 0 ms` alongside `laika_viewer_bg.wasm`. Inside `start_on_canvas`, `boot_slot` launches `scene::load` *before* awaiting `WebRunner::start`, so `LaikaWorkbench` mounts its interactive WebGPU viewport, `CPlane` grid, Command Dock, and `ThemeTokens` `"Loading scene..."` badge immediately (`data-laika-shell-ready="1"`) without blocking on `view_floor.pb`. Dropping `eframe`'s `default_fonts` (`0.76 MB`), moving the four `NewCM` OpenType `MATH` faces (`1.14 MB` / `1.08 MiB`) to on-demand `fonts/NewCM*.otf` assets, and compiling with `opt-level = "z"` + `wasm-opt -Oz` cuts the shipped `.wasm` from `13.88 MB` (`5.23 MB` gzip) to `7.40 MB` (`2.70 MB` gzip).
- **Firewall scene routing, `#session=` hash bridge, and concurrent Potree sibling prefetch (`src/scene.rs`):** `start_on_canvas` checks `window.location.hash` first so Python notebooks and scripts can pass inline `#session=<base64>` protobuf scenes (`decode_hash`) with zero server uploads. Otherwise `route_with_path` resolves `?scene=`, clean single-page URL paths (`/laika/view_lines` served via static `404.html` fallback), `?live=1`, or the bundled `scenes/view_floor.yaml` (`654`-object timber floor assembly, falling back to `doc.demo_scene` when offline without assets). `safe_scene` rejects empty strings, leading `/`, `//`, `:`, and `..` on `?scene=` values while `path_scene` extracts `/laika/<slug>` paths rejecting `""`, `"laika"`, `//`, `..`, `:`, and any `.` (`.html` pages and dotfiles) before issuing any `fetch`, and `scene::load` fires all manifest payloads and sibling Potree 2.0 `hierarchy.bin` / `octree.bin` buffers concurrently via `fetch_all`.
- **Two-phase URL parameters and race-free conditional live polling (`src/url_params.rs`, `src/live.rs`, `src/lib.rs`):** `apply_url_options(&mut doc, &search, false)` applies display, projection (`?ortho=1`), and chrome flags onto the immediate shell before `WebRunner::start`, and `apply_boot_scene` runs `apply_url_options(..., true)` (including `;`-separated `?cmd=...` edits) *before* `doc.camera.fit_bounds` once the scene arrives (`data-laika-ready="1"`). When `?live=1` is active, `live.rs` polls with `RequestCache::NoCache` and conditional `GET` headers (`If-None-Match` and `If-Modified-Since` → `304 Not Modified`), falling back to 64-bit `fnv1a_64` content hashing on static servers that omit validators. Both `?live=1` and `reload_scene` (guarded against out-of-order network completions by monotonic `RELOAD_GEN`) swap geometry through `hot_swap_scene`, preserving `(camera, display, cplane, active_layer)` in place.
- **On-demand `NewCM` `$TeX$` overlays and 6-step `StageHost` lockstep (`src/text_overlay.rs`, `src/stage_fetch.rs`, `src/stage_host.rs`):** Single-selected CAD objects render dark `Noto Sans` nameplate pills (`paint_selection_pill`) immediately with zero `NewCM` font downloads; when a scene displays `$TeX$` `Text` entities or `View Names` (or opens `?stage=<deck>`), `ensure_web_fonts` streams all four `fonts/NewCM*.otf` faces concurrently via `fetch_all`, caches them in `Fonts::install_web_fonts`, and upgrades `StageHost` to `CadTextPainter` and 6-step `Scene3` ↔ `Presentation::paint_mode` lockstep.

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

Replace the incremental root `Cargo.toml` with the complete workspace manifest in Step 1 (adding `eframe.workspace = true`, `egui.workspace = true`, `laika_rs.workspace = true`, `log = "0.4"`, and `[target.'cfg(target_arch = "wasm32")'.dependencies]`) and replace `src/lib.rs` with the full WebAssembly + `StageHost` entry point in Step 2.

## Core code walkthrough

### Concurrent `boot_slot` WebGPU shell startup, DPR coordinate mapping, and `RELOAD_GEN` `hot_swap_scene` (`src/lib.rs:63:259`)

![Byte-proportional WebAssembly payload diet (-48.3% gzip) and parallel preload + immediate WebGPU UI shell timeline](../screenshots/tutorials/explain-12-cold-startup.png)

![Browser #canvas CSS, WebGPU backing buffer, and egui logical DPR coordinate mapping plus 3D rebased TeX overlays](../screenshots/tutorials/explain-12-web.png)

```rust
--8<-- "laika_viewer/src/lib.rs:63:259"
```

Notice how `start_on_canvas` eliminates cold-load stalls across both slow mobile cellular links and warm local caches via the shared two-state `boot_slot = Rc::new(RefCell::new((false, None)))`:

1. **Immediate shell before scene completion:** `apply_url_options(&mut doc, &search, false)` applies `?style=`, `?arctic=`, `?lit=`, `?ortho=`, and `?chrome=0` before `WebRunner::start` without executing `?cmd=` prematurely on an empty document. For streamed scenes (`Ok(None)`), `spawn_local` launches `crate::scene::load(&m, &b)` (joining the `<link rel="preload">` stream started by `index.html`) *before* `runner.start(...).await` initializes the WebGPU adapter and pipelines.
2. **Order-independent join (`boot_slot`):** If `WebRunner::start` finishes while `view_floor.pb` (`1.2 MB`) is still streaming, `LaikaWorkbench` immediately renders the live interactive viewport + `"Loading scene..."` badge (`data-laika-shell-ready="1"`), sets `boot_slot.0 = true`, and lets the in-flight `spawn_local` call `finish_boot` on arrival; if `scene::load` finishes *before* `WebRunner::start` completes, it parks `Some(res)` in `boot_slot.1`, which lines `172`–`179` drain immediately on mount.
3. **3-space `#canvas` DPR lock & camera-rebased overlays:** Once mounted on `#canvas`, `LaikaWorkbench::raw_input_hook` computes `dpr = (canvas.width() / get_bounding_client_rect().width()).clamp(0.5, 8.0)` so CSS pointer events, `egui` logical points, and physical WebGPU backing pixels stay locked `1:1` across desktop HiDPI and mobile touch viewports, while `project_mm_to_rect` rebases 3D `$TeX$` label anchors in `f64` around `camera.anchor_mm()` before projecting into `#canvas` points.
4. **Pre-fit `?ortho=1` + `?cmd=` and zero-jolt live reloads:** Inside `apply_boot_scene` (`src/url_params.rs`), `apply_url_options(&mut doc, search, true)` runs *after* `load_session` and *before* `doc.camera.fit_bounds(&bounds, window_aspect(window))`, ensuring `?ortho=1` and `;`-separated `?cmd=...` objects are active when initial framing is computed (`data-laika-ready="1"` and `data-laika-objects="<N>"`). Later `reload_scene` calls increment `RELOAD_GEN` (`my_gen`) so stale responses cannot overwrite newer reloads (or `finish_boot`), and `hot_swap_scene` clones and restores `(cam, disp, cp, layer)` around `load_session` for zero-jolt updates.

### Path-escape firewall, `404.html` SPA routing, and conditional `NoCache` + `fnv1a_64` live polling (`src/scene.rs:38:95`, `src/live.rs:200:236`)

```rust
--8<-- "laika_viewer/src/scene.rs:38:95"
```

```rust
--8<-- "laika_viewer/src/live.rs:200:236"
```

Static hosts such as GitHub Pages serve unknown subpaths by returning `404.html` (`cp dist/index.html dist/404.html` in CI) while preserving `window.location.pathname` (for example `/laika/view_lines`). `path_scene` extracts that trailing slug into `scenes/view_lines.yaml` while rejecting mount roots (`""`, `"laika"`), `.html` pages, any `.` / dotfiles, colons, double slashes `//`, and `..` parent traversals; `safe_scene` guards `?scene=` query values against empty strings, leading `/`, `//`, `:`, and `..` traversals while allowing explicit `.yaml`/`.pb` filenames.

For `?live=1` polling (`default 5.0 s`, configurable via `?poll=<sec>` clamped to `[1, 3600]`), `fetch_checked` configures `web_sys::RequestCache::NoCache` so the browser always revalidates with the origin server, attaching `If-None-Match` (`ETag`) and `If-Modified-Since` (`Last-Modified`) headers from `Revisions`. When nothing has changed, standards-compliant servers reply with `304 Not Modified` (`Some(None)`) and transfer zero payload bytes; when a `200 OK` body arrives (including from minimal local file servers that omit validator headers), `Revisions::record_changed` hashes the payload with 64-bit FNV-1a (`fnv1a_64`, `0xcbf2_9ce4_8422_2325` offset basis) and triggers `hot_swap_scene` strictly when bytes actually differ.

### On-demand `CadTextPainter` 3D `$TeX$` overlays and 6-step `StageHost` lockstep (`src/stage_host.rs:224:236`, `239:262`)

```rust
--8<-- "laika_viewer/src/stage_host.rs:224:236"
```

```rust
--8<-- "laika_viewer/src/stage_host.rs:239:262"
```

`StageHost` implements `StageIntegration` for both standard CAD scenes and full-window `?stage=` presentations:

- **Zero-cost cold CAD path + `CadTextPainter` upgrade (`src/text_overlay.rs`, `src/stage_host.rs`):** On `wasm32`, `paint_cad_text` draws single-selection nameplate pills via `paint_selection_pill` (`Noto Sans`) and returns immediately when no entity carries a `text` annotation and `view_names` is off—transferring `0 B` of `NewCM` fonts on cold CAD startup. As soon as `$TeX$` `Text` or `View Names` is enabled, `paint_fallback_cad_text` renders immediate `Noto Sans` labels on Frame 1 while `spawn_font_warmup` fetches all four `fonts/NewCM*.otf` faces concurrently (`fetch_all`), populating `CadTextPainter` (`MAX_EXPR_CACHE = 256` laid-out `Expr` blocks, camera-rebased `project_mm_to_rect`, and Euclidean-haloed `swash` glyph quads) on repaint.
- **6-step `StageHost::show_stage` lockstep (`src/stage_host.rs`):** Every rendered presentation frame executes six ordered steps: **(1)** `scene3.sync_camera` updates the orthographic `Document` camera from `pres.stage` + user orbit/zoom deltas and returns the exact affine `Lens`, **(2)** `pres.stage.lens = Some(lens)` binds that `Lens` into `Stage`, **(3)** `pres.stage.frame(now_ms)` evaluates 3D `objects3` and places collision-avoiding 3D compass labels through `Lens`, **(4)** `scene3.sync_objects` populates trimmed millimetre `laika_rs` `Point`/`Line`/`Polyline` entities when dirty, **(5)** `vp.draw_passive_rect` renders the left WebGPU viewport into `rect_3d`, and **(6)** `pres.paint_mode(..., true)` composites 4-layer spatial halos, `24.0 × 14.4 px` arrowheads, open-ring nodes, and right-pane equations and matrices on top.

## Build

### Step 1 · `Cargo.toml`

Complete the `13`-member (`"."` + `12` crate/app subdirectories) workspace manifest with `[workspace.lints]` (`unsafe_code = "deny"`, `unwrap_used = "deny"`, `expect_used = "deny"`), `eframe` with `default_fonts` omitted (`features = ["wgpu"]`), `wasm32`-scoped browser dependencies, `[profile.dev.package."*"] opt-level = 2`, and `[profile.release]` `opt-level = "z"` + `lto = "thin"`.

```toml
--8<-- "laika_viewer/Cargo.toml"
```

### Step 2 · `src/lib.rs`

Re-export all `10` `L0`–`L6` library crates and wire `#[cfg(target_arch = "wasm32")] mod web_app` (`run_web`, concurrent `boot_slot` `start_on_canvas` + `finish_boot`, `hot_swap_scene`, `RELOAD_GEN`-guarded `reload_scene`, `execute_command_json`, and `ui_state_json`).

```rust
--8<-- "laika_viewer/src/lib.rs"
```

### Step 3 · `Trunk.toml`

Configure standalone zero-hook Trunk `0.21.14` bundling (`public_url = "./"`, `no_sri = true`, port `8770` with `Cache-Control = "no-store"` in dev serve) so `dist/` works at both `/` and subpath deployments.

```toml
--8<-- "laika_viewer/Trunk.toml"
```

### Step 4 · `index.html`

Preload `scenes/view_floor.yaml` and `scenes/view_floor.pb` (`as="fetch" crossorigin`) in `<head>`, mount `<canvas id="canvas">` (`100vw × 100dvh`, `touch-action: none`) with `data-wasm-opt="z"` (`wasm-opt -Oz`), and copy `assets/scenes`, `assets/stage` (`fonts`), and `examples/stage` (`decks`) alongside `#viewer-docs`.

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

Implement `data_base`, traversal-safe `safe_scene` and `path_scene`, `route_with_path`, `#session=<base64>` `decode_hash`, concurrent `fetch_all`, and `wasm32` `load` (firing all manifest items and Potree 2.0 `hierarchy.bin` / `octree.bin` siblings in parallel), together with routing and hash-session unit tests.

```rust
--8<-- "laika_viewer/src/scene.rs"
```

### Step 8 · `src/live.rs`

Implement `fnv1a_64`, `LiveConfig::parse`, `Revisions`, and `spawn_poller` / `fetch_checked` using `RequestCache::NoCache` conditional `GET` requests (`If-None-Match` / `If-Modified-Since` → `304 Not Modified`) plus 64-bit FNV-1a byte-hash change detection.

```rust
--8<-- "laika_viewer/src/live.rs"
```

### Step 9 · `src/url_params.rs`

Apply two-phase URL query parameters (`apply_url_options`, `apply_boot_scene`, `fetch_reload_scene`, and `set_canvas_attrs`) and install the origin-validated (`same_origin || from_parent`) `postMessage` reload listener.

```rust
--8<-- "laika_viewer/src/url_params.rs"
```

### Step 10 · `src/text_overlay.rs`

`CadTextPainter` caches up to `256` `NewCM` `Expr` layouts for haloed 3D `$TeX$` / prose `Text` annotations and `View Names`, while `paint_selection_pill` draws dark single-selection `Noto Sans` nameplates without requiring `NewCM` font downloads.

```rust
--8<-- "laika_viewer/src/text_overlay.rs"
```

### Step 11 · `src/stage_fetch.rs`

Map short `?stage=` aliases (`01`/`tna` → `thrust-network_analysis_one_node`, `fd` → `force-density`, `matrices` → `force-density-matrices`, `interaction` → `tutorials-interaction`, ...), lazy-fetch the four `fonts/NewCM*.otf` faces concurrently (`ensure_web_fonts` / `spawn_font_warmup`), and stream `index.yaml`, chapter `.yaml` files, and referenced PNGs from `decks/<slug>/` or `{data_base}stage/<slug>/`.

```rust
--8<-- "laika_viewer/src/stage_fetch.rs"
```

### Step 12 · `src/stage_host.rs`

`StageHost` implements `StageIntegration`—loading decks locally or asynchronously, handling 3D left-pane orbit/zoom drags and 2D right-pane click-advance, executing the 6-step `Scene3` ↔ `Stage` per-frame lockstep, and upgrading `paint_cad_text` from immediate `Noto Sans` fallback to `CadTextPainter` on demand.

```rust
--8<-- "laika_viewer/src/stage_host.rs"
```

## Run and observe

Verify all `13` stages end-to-end (including the isolated standalone `trunk build` inside `target/stage-verify/13-web-stage-complete`), render the `26` headless `wgpu` + `TechnicalSheet` previews into `target/tutorials`, and build or serve the release WebAssembly bundle:

```sh
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- verify-stages
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- render-tutorials target/tutorials
trunk build --release
```

Run `trunk serve --port 8770` and open `http://127.0.0.1:8770/?data=off` in a WebGPU-enabled browser to orbit the `654`-object timber floor assembly, press `A` for Arctic GTAO + floor contact shadows, drag-and-drop a Potree 2.0 trio (`metadata.json` + `hierarchy.bin` + `octree.bin`) onto `#canvas`, or open `?stage=thrust-network_analysis_one_node&data=off` to step through interactive 3D-Left / 2D-Right structural derivations.

### Web and Desktop Workflow Reference

| Workflow | Browser WebGPU (`trunk serve` / static host) | Standalone Desktop (`cargo run -p laika-viewer`) |
| --- | --- | --- |
| **Default unlit CAD view** | `http://127.0.0.1:8770/?data=off` | `cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- assets/scenes/view_floor.yaml` |
| **Directional Lighting / Arctic GTAO** | `?lit=1`, `?arctic=1`, press `A`, or `view.lighting` / `view.arctic` | `--lit`, `--arctic`, press `A`, or `view.lighting` / `view.arctic` |
| **Potree 2.0 (`metadata.json` + `hierarchy.bin` + `octree.bin`)** | `?scene=...`, `open <url>/metadata.json`, or drag-and-drop / multi-select all 3 files | `cargo run -p laika-viewer --target x86_64-unknown-linux-gnu -- path/to/potree_dir --edl 0.35 --point-size 5`, or drag folder |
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

Run `cargo clippy --workspace --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, `cargo xtest -p laika_viewer`, `laika-viewer-cli verify-stages`, and `trunk build --release` to verify all `214` workspace files across Stages `01..=13`.

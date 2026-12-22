# Tutorial 13 · Rust Viewer API, Modular Cargo Features, WebAssembly Bundle and Chrome WebGPU

## Goal

Build the root `laika_viewer` library and WebAssembly crate (`20` files, completing all `343` workspace files) exposing the end-user Rust `Viewer` API (`laika_viewer::prelude::*`), modular Cargo `[features]`, `#[wasm_bindgen]` embedding hooks (`src/web_api.rs`), and the Trunk browser WebGPU bundle.

![Two-bay continuous colonnade with perforated BRep plinths, double-curved NURBS bay vaults, and perimeter ellipse running identically on native desktop and browser WebGPU](../screenshots/tutorials/t12.png)

## How it works

Root `laika_viewer` compiles as both an `rlib` for Rust applications and a `cdylib` (`laika_viewer_bg.wasm`) mounted by Trunk on `<canvas id="canvas">`:

- **End-user Rust `Viewer` API and modular `[features]` (`Cargo.toml`, `src/lib.rs`, `src/prelude.rs`, `src/viewer.rs`, `src/viewer_ops.rs`):** `Viewer` wraps `Document`, revision-keyed `ScenePacket` caching, and lazy headless `RenderDevice` + `FrameComposer` snapshots and `Rg32Uint` picking behind `headless`, `ui`, `stage`, `mcp`, `potree`, `arctic`, and `nurbs-gpu` feature flags.
- **Concurrent shell startup and WebAssembly embedding API (`index.html`, `src/web_app.rs`, `src/web_api.rs`):** `<head>` preloads `view_floor.yaml` and `view_floor.pb`, `start_on_canvas` starts `scene::load` alongside `WebRunner::start` via `BootState`, and `src/web_api.rs` exports `execute_command_json`, `load_scene_bytes`, `export_scene_laika`, `scene_summary_json`, `pick_viewport_json`, `ui_state_json`, and `reload_scene` on `window.wasmBindings`.
- **Firewall routing, `#session=` bridge, and conditional live polling (`src/scene.rs`, `src/url_params.rs`, `src/live.rs`):** `decode_hash` loads inline `#session=<base64>` protobufs, `safe_scene` and `path_scene` block path traversal on `?scene=` and `/laika/<slug>`, `apply_url_options` runs `?cmd=` before `fit_bounds`, and `live.rs` combines conditional `If-None-Match` / `If-Modified-Since` `GET` headers with `fnv1a_64` byte hashing.
- **On-demand `NewCM` math overlays and `StageHost` lockstep (`src/text_overlay.rs`, `src/stage_fetch.rs`, `src/stage_input.rs`, `src/stage_host.rs`):** `paint_selection_pill` draws square `Noto Sans` single-selection nameplates via `O(1)` `ScenePacket` label anchors, `spawn_font_warmup` streams `fonts/NewCM*.otf` on demand for `CadTextPainter`, and `StageHost` unites `try_stage_command`, `STAGE_EXTRA_VERBS`, `Scene3`, and `Presentation::paint_prepared`.

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md) through [Tutorial 12](tutorial-thirteen-stage.md). Owns **20 root files** (`343` workspace files total across Stages `01..=13`):

1. `Cargo.toml`
2. `src/lib.rs`
3. `src/prelude.rs`
4. `src/viewer.rs`
5. `src/viewer_ops.rs`
6. `src/web_app.rs`
7. `src/web_api.rs`
8. `Trunk.toml`
9. `index.html`
10. `AGENTS.md`
11. `ATTRIBUTION.md`
12. `src/scene.rs`
13. `src/live.rs`
14. `src/url_params.rs`
15. `src/text_overlay.rs`
16. `src/stage_fetch.rs`
17. `src/stage_input.rs`
18. `src/stage_host.rs`
19. `src/web_loading.rs`
20. `src/web_guard.rs`

### Final workspace completion (`Stage 13`)

Steps 1 and 2 complete the cumulative root `Cargo.toml` and `src/lib.rs` with modular `[features]` (`headless`, `ui`, `stage`, `mcp`, `potree`, `arctic`, `nurbs-gpu`), optional `L6` dependencies, and `Viewer` / `web_api` re-exports, while Steps 3–20 add the `Viewer` facade, browser runtime, Trunk bundle manifests, scene router, live poller, and `StageHost` modules.

## Core code walkthrough

Each code block below is a read-only excerpt that explains an idea. Type the full files in **Build**.

### End-user Rust `Viewer` API (`src/prelude.rs`, `src/viewer.rs`, `src/viewer_ops.rs`), modular Cargo `[features]`, and Web `wasm_bindgen` embedding API (`src/web_api.rs`)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 108–116 of `Cargo.toml`. Type the full file in [Step 1 · `Cargo.toml`](#step-1-cargotoml).

```toml
--8<-- "laika_viewer/Cargo.toml:108:116"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 23–46 of `src/viewer.rs`. Type the full file in [Step 4 · `viewer.rs`](#step-4-srcviewerrs).

```rust
--8<-- "laika_viewer/src/viewer.rs:23:46"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 162–199 of `src/viewer.rs`. Type the full file in [Step 4 · `viewer.rs`](#step-4-srcviewerrs).

```rust
--8<-- "laika_viewer/src/viewer.rs:162:199"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 218–275 of `src/viewer.rs`. Type the full file in [Step 4 · `viewer.rs`](#step-4-srcviewerrs).

```rust
--8<-- "laika_viewer/src/viewer.rs:218:275"
```

- **Modular Cargo `[features]` (`Cargo.toml:108:116`):** Downstream Rust crates can depend on `laika_viewer` with `default-features = false, features = ["headless", "arctic"]` to compile `L0`–`L5` and `Viewer` without `egui`, `eframe`, `laika-viewer-stage`, or `laika-viewer-mcp`, or enable `ui`, `stage`, `potree`, and `nurbs-gpu` selectively.
- **Ergonomic `Viewer` facade (`prelude.rs`, `viewer.rs`, `viewer_ops.rs`):** `use laika_viewer::prelude::*;` exposes `Viewer` builders (`add_box`, `add_sphere`, `add_cylinder`, `add_line`, `add_polyline`, `add_mesh`, `add_brep`, `add_nurbs_curve`, `add_nurbs_surface`, `add_point_cloud`, `add_text`, `add_clip_plane`), `run` / `run_id`, `set_view` (`ViewPreset`), and `fit_view`. `with_packet` reuses the cached `ScenePacket` across `pick_ray` and `pick_screen` (refreshing only `InstanceRow` transforms when `geom_revision` is unchanged), while `with_gpu` lazily opens a headless `RenderDevice` + `FrameComposer` on demand for `pick_gpu`, `render_rgba`, `render_png`, and `save_png`.

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 30–88 of `src/web_api.rs`. Type the full file in [Step 7 · `web_api.rs`](#step-7-srcweb_apirs).

```rust
--8<-- "laika_viewer/src/web_api.rs:30:88"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 90–143 of `src/web_api.rs`. Type the full file in [Step 7 · `web_api.rs`](#step-7-srcweb_apirs).

```rust
--8<-- "laika_viewer/src/web_api.rs:90:143"
```

- **Browser `#[wasm_bindgen]` embedding API (`src/web_api.rs`, `window.wasmBindings`):** Host web pages and Playwright tests can drive a mounted `<canvas id="canvas">` instance without custom JS wrappers by calling `execute_command_json(line)`, `load_scene_bytes(filename, bytes, append)`, `export_scene_laika()`, `scene_summary_json()`, `pick_viewport_json(x_css_px, y_css_px)`, `ui_state_json()`, and `reload_scene(url)`.

### Concurrent `BootState` startup, DPR mapping, and `RELOAD_GEN` `hot_swap_scene` (`src/web_app.rs:24:232`)

![WebAssembly asset layout, parallel scene preload, and immediate WebGPU UI shell timeline](../screenshots/tutorials/explain-12-cold-startup.png)

![Browser #canvas CSS, WebGPU backing buffer, and egui logical DPR coordinate mapping plus 3D rebased TeX overlays](../screenshots/tutorials/explain-12-web.png)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 24–232 of `src/web_app.rs`. Type the full file in [Step 6 · `web_app.rs`](#step-6-srcweb_apprs).

```rust
--8<-- "laika_viewer/src/web_app.rs:24:232"
```

- **Parallel shell and scene preload:** `apply_url_options(&mut doc, &search, false)` applies display and `?ortho=1` flags up front, and `spawn_local` starts `crate::scene::load` before `runner.start(...).await` opens WebGPU.
- **Order-independent `BootState` join:** `BootState { shell_mounted, early_scene }` coordinates whichever async task finishes first—either calling `finish_boot` once `shell_mounted` is `true` or draining `early_scene.take()` right after `WebRunner::start` sets `data-laika-shell-ready="1"`.
- **DPR lock and pre-fit `?cmd=`:** `LaikaWorkbench::raw_input_hook` locks `dpr = (canvas.width() / rect.width()).clamp(0.5, 8.0)`, and `apply_boot_scene` executes `?cmd=` before `fit_bounds` (`data-laika-ready="1"`).
- **No frozen page (`web_loading.rs`):** The browser runs WebAssembly on the same thread that draws the page, so one long calculation freezes it. `show_scene_when_prepared` works for `25 ms`, gives the thread back with `sleep_ms(0)`, and continues; a newer scene stops the older run.
- **No black page (`web_guard.rs`):** The browser can take the graphics chip away at any time. `watch_device` then reloads the page once on the plain GPU path; a second failure, or a scene with edits, shows a message with a Reload button. Touch devices start on the plain path; `?gpu=plain` and `?gpu=full` choose it by hand.
- **Monotonic `RELOAD_GEN` hot-swap:** `reload_scene` increments `RELOAD_GEN` to discard stale responses, and `hot_swap_scene` preserves `(camera, display, cplane, active_layer)` across `doc.load_session`.

### Path firewall, `404.html` routing, and conditional `fnv1a_64` live polling (`src/scene.rs:38:95`, `src/live.rs:192:226`)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 38–95 of `src/scene.rs`. Type the full file in [Step 12 · `scene.rs`](#step-12-srcsceners).

```rust
--8<-- "laika_viewer/src/scene.rs:38:95"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 192–226 of `src/live.rs`. Type the full file in [Step 13 · `live.rs`](#step-13-srclivers).

```rust
--8<-- "laika_viewer/src/live.rs:192:226"
```

Static hosts serve subpath routes such as `/laika/view_lines` via `404.html` while keeping `location.pathname`. `path_scene` maps that slug to `scenes/view_lines.yaml` and rejects `""`, `"laika"`, `.html`, `.`, `:`, `//`, and `..`, while `safe_scene` rejects empty strings, leading `/`, `//`, `:`, and `..` on `?scene=`. For `?live=1`, `fetch_checked` sends `RequestCache::NoCache` with `If-None-Match` and `If-Modified-Since` (`304 Not Modified` transfers `0 B`), and `Revisions::record_changed` hashes `200 OK` bodies with `fnv1a_64` so `hot_swap_scene` runs only when bytes change.

### `O(1)` `CadTextPainter` overlays and 6-step `StageHost` lockstep (`src/text_overlay.rs:36:104`, `src/stage_host.rs:145:241`)

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 36–104 of `src/text_overlay.rs`. Type the full file in [Step 15 · `text_overlay.rs`](#step-15-srctext_overlayrs).

```rust
--8<-- "laika_viewer/src/text_overlay.rs:36:104"
```

!!! danger "DON'T TYPE THIS CODE"
    Read-only excerpt: lines 145–241 of `src/stage_host.rs`. Type the full file in [Step 18 · `stage_host.rs`](#step-18-srcstage_hostrs).

```rust
--8<-- "laika_viewer/src/stage_host.rs:145:241"
```

- **On-demand `NewCM` font warmup and `O(1)` anchors:** `paint_cad_text` forwards `pkt: Option<&ScenePacket>` so `entity_label_anchor_mm` reads cached `row_world_bounds` in `O(1)`, draws the square `Noto Sans` single-selection nameplate via `paint_selection_pill` without loading `NewCM`, and triggers `spawn_font_warmup` (`fonts/NewCM*.otf`) only when `view_names` or an entity `text` annotation is visible.
- **6-step `StageHost::show_stage` lockstep:** Each frame runs `handle_stage_input`, computes `lens = scene3.sync_camera(...)`, binds `pres.stage.lens = Some(lens)`, evaluates `draws = pres.stage.frame(now_ms)` once, updates `scene3.sync_objects`, renders WebGPU `vp.draw_passive_rect` inside `rect_3d`, and composites `pres.paint_prepared(..., true, &draws)` on top while registering `try_stage_command` and `STAGE_EXTRA_VERBS` on `StageIntegration`.

## Build

### Step 1 · `Cargo.toml`

Defines the complete `13`-member workspace manifest with panic-free lints, modular `[features]` (`headless`, `ui`, `stage`, `mcp`, `potree`, `arctic`, `nurbs-gpu`), `wasm32` dependencies, and a release profile that is small (`opt-level = "z"`) except for the three crates that turn solids into triangles (`opt-level = 3`).

```toml
--8<-- "laika_viewer/Cargo.toml"
```

### Step 2 · `src/lib.rs`

Re-exports the `L0`–`L6` crates (gating `ui`, `stage`, and `mcp` by feature), exposes `Viewer` and `ViewPreset`, and exports `run_web` plus the `web_api` functions on `wasm32`.

```rust
--8<-- "laika_viewer/src/lib.rs"
```

### Step 3 · `src/prelude.rs`

Re-exports `Viewer`, `ViewPreset`, `Document`, `CommandOutput`, camera/display types, IDs, errors, and `laika_rs` primitives alongside an end-to-end `Viewer` unit test.

```rust
--8<-- "laika_viewer/src/prelude.rs"
```

### Step 4 · `src/viewer.rs`

Implements `Viewer` wrapping `Document`, incremental `ScenePacket` caching (`with_packet`), CPU ray picking (`pick_ray`, `pick_screen`), and lazy headless GPU `pick_gpu` and `save_png` snapshots.

```rust
--8<-- "laika_viewer/src/viewer.rs"
```

### Step 5 · `src/viewer_ops.rs`

Implements bounded millimetre `Viewer` geometry builders (`add_box`, `add_sphere`, `add_cylinder`, `add_line`, `add_polyline`, `add_mesh`, `add_brep`, `add_nurbs_*`, `add_text`, `add_clip_plane`), transforms, and view/shading setters.

```rust
--8<-- "laika_viewer/src/viewer_ops.rs"
```

### Step 6 · `src/web_app.rs`

Implements `BootState`, `#[wasm_bindgen(start)] pub fn run_web`, `start_on_canvas`, `with_app`, `request_repaint`, `finish_boot`, and `hot_swap_scene`.

```rust
--8<-- "laika_viewer/src/web_app.rs"
```

### Step 7 · `src/web_api.rs`

Exports `#[wasm_bindgen]` browser control hooks (`reload_scene`, `execute_command_json`, `ui_state_json`, `load_scene_bytes`, `export_scene_laika`, `scene_summary_json`, and `pick_viewport_json`).

```rust
--8<-- "laika_viewer/src/web_api.rs"
```

### Step 8 · `Trunk.toml`

Configures Trunk `0.21.14` bundling (`public_url = "./"`, `no_sri = true`, port `8770`, and `Cache-Control = "no-store"`).

```toml
--8<-- "laika_viewer/Trunk.toml"
```

### Step 9 · `index.html`

Turns a loading ring until `data-laika-ready` is set (the browser animates it separately, so it keeps turning while Rust works), preloads `view_floor.yaml` and `view_floor.pb`, mounts `<canvas id="canvas">` with `data-wasm-opt="z"`, and copies `scenes`, `fonts`, and `decks` assets.

```html
--8<-- "laika_viewer/index.html"
```

### Step 10 · `AGENTS.md`

Documents `L0`–`L6` crate layer boundaries, panic-free lint rules, and SI metre / CAD millimetre conventions.

```markdown
--8<-- "laika_viewer/AGENTS.md"
```

### Step 11 · `ATTRIBUTION.md`

Records licenses for bundled `Noto Sans` (SIL OFL 1.1), `New Computer Modern 8.1.1` (GUST 1.0), and Stage deck marks.

```markdown
--8<-- "laika_viewer/ATTRIBUTION.md"
```

### Step 12 · `src/scene.rs`

Implements `data_base`, `safe_scene`, `path_scene`, `route_with_path`, `#session=<base64>` `decode_hash`, and concurrent `fetch_all` manifest and Potree loading.

```rust
--8<-- "laika_viewer/src/scene.rs"
```

### Step 13 · `src/live.rs`

Implements `fnv1a_64`, `LiveConfig::parse`, `Revisions`, and `spawn_poller` conditional HTTP `ETag`/`Last-Modified` and byte-hash polling.

```rust
--8<-- "laika_viewer/src/live.rs"
```

### Step 14 · `src/url_params.rs`

Applies two-phase URL query options (`apply_url_options`, `apply_boot_scene`, `fetch_reload_scene`, `set_canvas_attrs`) and the origin-checked `postMessage` listener.

```rust
--8<-- "laika_viewer/src/url_params.rs"
```

### Step 15 · `src/text_overlay.rs`

Implements `CadTextPainter` (`512`-entry `NewCM` `Expr` cache with `O(1)` `ScenePacket` label anchors and camera-rebased 3D TeX halos) and square `Noto Sans` single-selection nameplates.

```rust
--8<-- "laika_viewer/src/text_overlay.rs"
```

### Step 16 · `src/stage_fetch.rs`

Resolves short `?stage=` aliases, warms `fonts/NewCM*.otf` via `fetch_all`, and streams `index.yaml`, chapter `.yaml` files, and deck PNGs.

```rust
--8<-- "laika_viewer/src/stage_fetch.rs"
```

### Step 17 · `src/stage_input.rs`

Parses `Stage [<deck>] [<chapter>] [<step>] [dark|light|off]` commands (`try_stage_command`), provides `STAGE_EXTRA_VERBS` chips, and routes 3D/2D split-pane gestures in `handle_stage_input`.

```rust
--8<-- "laika_viewer/src/stage_input.rs"
```

### Step 18 · `src/stage_host.rs`

Implements `StageHost` (`StageIntegration`), driving 3D-Left / 2D-Right `Scene3` and `Presentation::paint_prepared` frames plus on-demand `CadTextPainter` upgrades.

```rust
--8<-- "laika_viewer/src/stage_host.rs"
```

### Step 19 · `src/web_loading.rs`

Prepares a newly opened scene in `25 ms` slices while the page turns its loading ring, then shows it and sets `data-laika-ready`.

```rust
--8<-- "laika_viewer/src/web_loading.rs"
```

### Step 20 · `src/web_guard.rs`

Chooses the GPU path, checks that the browser has WebGPU, and shows a message when the graphics chip stops.

```rust
--8<-- "laika_viewer/src/web_guard.rs"
```

## Run and observe

Verify all `13` stages, render the `26` baseline tutorial figures, and build the release WebAssembly bundle:

```sh
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- verify-stages
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- render-tutorials target/tutorials
trunk build --release
```

Serve locally with `trunk serve --port 8770` and open `http://127.0.0.1:8770/?data=off` or `?stage=thrust-network_analysis_one_node&data=off` in a WebGPU browser.

| Workflow | Browser WebGPU (`trunk serve` / `window.wasmBindings`) | Desktop / Rust (`laika-viewer` / `Viewer`) |
| --- | --- | --- |
| **Default CAD view** | `http://127.0.0.1:8770/?data=off` | `-- assets/scenes/view_floor.yaml` or `Viewer::open(...)` |
| **Lighting / Arctic** | `?lit=0`, `?arctic=1`, `A`, or `execute_command_json("view.arctic")` | `--unlit`, `--arctic`, `A`, or `viewer.set_arctic(true)` |
| **Potree 2.0** | `?scene=...`, `open <url>/metadata.json`, or drop 3 files | `-- path/to/potree_dir --edl 0.35 --point-size 5` |
| **CAD / scan files** | `?scene=`, `#session=<base64>`, `load_scene_bytes`, or drop | Positional paths, `open <path>`, `viewer.import(...)`, or drop |
| **Exports & PNG** | `save`, `export`, `view.screenshot`, or `export_scene_laika()` | `save`, `export`, `view.screenshot`, `--capture`, or `viewer.save_png(...)` |

## Predict and try

Run the root crate `Viewer` workflow, `Stage` command parser, routing firewall, `#session=` hash, and `fnv1a_64` live-validator unit tests:

```sh
cargo xtest -p laika_viewer -- --nocapture
```

- **`Viewer` round-trip (`prelude::tests`):** `viewer_workflow_roundtrips_laika_obj_undo_clipping_and_ray_pick` builds a layered `BRep` box, picks it at `(640, 360)` via `pick_screen`, round-trips canonical `.laika` bytes via `Viewer::from_bytes`, tests clipping planes, and verifies `undo`/`redo`.
- **Routing firewall and DOM readiness:** `short_path_routing_and_hash_session_bridge_obey_safety_invariants` confirms `/laika/view_lines` maps to `scenes/view_lines.yaml` while `/laika/index.html`, `/laika/..`, `/a//b`, and `/.env` return `None`; opening `?data=off&ortho=1&cmd=solid.block_with_hole+0,0,920+220+220+60+65` loads `654` floor entities plus `1` perforated block (`data-laika-ready="1"`, `data-laika-objects="655"`).

## Question and answer

**How does one Rust workspace produce an embeddable `Viewer` library, a desktop GUI, a headless CLI/MCP server, and a browser WebAssembly bundle without duplicating state logic?**

??? tip "Answer"
    `L0`–`L5` and `mcp` carry zero UI or windowing dependencies so `Viewer` (`features = ["headless"]`) and `laika-viewer-cli` run headlessly, while `L6` (`ui-egui` and `stage`) targets `eframe` across both `eframe::run_native` and `eframe::WebRunner`.

## Validation

Run `cargo clippy --workspace --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, `cargo xtest -p laika_viewer`, `laika-viewer-cli verify-stages`, and `trunk build --release` to verify all `343` workspace files across Stages `01..=13`.

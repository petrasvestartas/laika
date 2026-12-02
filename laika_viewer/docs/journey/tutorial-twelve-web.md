# Tutorial 13 · Zero-JS WebAssembly viewer, Trunk bundle and Chrome WebGPU

## Goal

Build the root `laika_viewer` WebAssembly crate (`13` files, completing all `233` workspace files) so the `L0`–`L6` CAD, Potree 2.0, and Stage stack compiles via `trunk build` into a zero-JavaScript browser WebGPU bundle.

![Two-bay continuous colonnade with perforated BRep plinths, double-curved NURBS bay vaults, and perimeter ellipse running identically on native desktop and browser WebGPU](../screenshots/tutorials/t12.png)

## How it works

When Trunk instantiates `laika_viewer_bg.wasm`, `#[wasm_bindgen(start)] pub fn run_web()` mounts `LaikaWorkbench` directly on `<canvas id="canvas">` without handwritten JavaScript glue:

- **Concurrent shell startup and `.wasm` size budget (`Cargo.toml`, `index.html`, `src/web_app.rs`):** `<head>` preloads `view_floor.yaml` and `view_floor.pb`, `start_on_canvas` starts `scene::load` alongside `WebRunner::start` via `BootState`, and on-demand `NewCM` font streaming plus `opt-level = "z"` keep cold `.wasm` downloads compact.
- **Firewall routing, `#session=` bridge, and parallel Potree fetch (`src/scene.rs`):** `decode_hash` loads inline `#session=<base64>` protobufs, `safe_scene` and `path_scene` block path traversal on `?scene=` and `/laika/<slug>`, and `scene::load` fetches manifest items and Potree 2.0 siblings concurrently via `fetch_all`.
- **Two-phase URL options and conditional live polling (`src/url_params.rs`, `src/live.rs`, `src/web_app.rs`):** `apply_url_options` configures projection and chrome before mount and runs `?cmd=` before `fit_bounds`, while `live.rs` uses `RequestCache::NoCache` conditional `GET` headers plus `fnv1a_64` hashing to trigger `RELOAD_GEN`-guarded `hot_swap_scene` updates.
- **Lazy `NewCM` math overlays and `StageHost` lockstep (`src/text_overlay.rs`, `src/stage_fetch.rs`, `src/stage_host.rs`):** Cold CAD startup draws square `Noto Sans` single-selection nameplates via `O(1)` `ScenePacket` label anchors, while `spawn_font_warmup` streams `fonts/NewCM*.otf` on demand to activate `CadTextPainter` and 6-step `Scene3` to `Presentation::paint_mode` lockstep.

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md) through [Tutorial 12](tutorial-thirteen-stage.md). Owns **13 root files** (`233` workspace files total across Stages `01..=13`):

1. `Cargo.toml`
2. `src/lib.rs`
3. `src/web_app.rs`
4. `Trunk.toml`
5. `index.html`
6. `AGENTS.md`
7. `ATTRIBUTION.md`
8. `src/scene.rs`
9. `src/live.rs`
10. `src/url_params.rs`
11. `src/text_overlay.rs`
12. `src/stage_fetch.rs`
13. `src/stage_host.rs`

### Final workspace completion (`Stage 13`)

Replace the incremental root `Cargo.toml` and `src/lib.rs` with Steps 1 and 2, and add `src/web_app.rs` plus the Trunk, asset, routing, live-polling, and `StageHost` modules in Steps 3–13.

## Core code walkthrough

### Concurrent `BootState` startup, DPR mapping, and `RELOAD_GEN` `hot_swap_scene` (`src/web_app.rs:23:242`)

![Byte-proportional WebAssembly payload diet (-48.3% gzip) and parallel preload + immediate WebGPU UI shell timeline](../screenshots/tutorials/explain-12-cold-startup.png)

![Browser #canvas CSS, WebGPU backing buffer, and egui logical DPR coordinate mapping plus 3D rebased TeX overlays](../screenshots/tutorials/explain-12-web.png)

```rust
--8<-- "laika_viewer/src/web_app.rs:23:242"
```

- **Parallel shell and scene preload:** `apply_url_options(&mut doc, &search, false)` applies display and `?ortho=1` flags up front, and `spawn_local` starts `crate::scene::load` before `runner.start(...).await` opens WebGPU.
- **Order-independent `BootState` join:** `BootState { shell_mounted, early_scene }` coordinates whichever async task finishes first—either calling `finish_boot` once `shell_mounted` is `true` or draining `early_scene.take()` right after `WebRunner::start` sets `data-laika-shell-ready="1"`.
- **DPR lock and pre-fit `?cmd=`:** `LaikaWorkbench::raw_input_hook` locks `dpr = (canvas.width() / rect.width()).clamp(0.5, 8.0)`, and `apply_boot_scene` executes `?cmd=` before `fit_bounds` (`data-laika-ready="1"`).
- **Monotonic `RELOAD_GEN` hot-swap:** `reload_scene` increments `RELOAD_GEN` to discard stale responses, and `hot_swap_scene` preserves `(camera, display, cplane, active_layer)` across `doc.load_session`.

### Path firewall, `404.html` routing, and conditional `fnv1a_64` live polling (`src/scene.rs:38:95`, `src/live.rs:206:242`)

```rust
--8<-- "laika_viewer/src/scene.rs:38:95"
```

```rust
--8<-- "laika_viewer/src/live.rs:206:242"
```

Static hosts serve subpath routes such as `/laika/view_lines` via `404.html` while keeping `location.pathname`. `path_scene` maps that slug to `scenes/view_lines.yaml` and rejects `""`, `"laika"`, `.html`, `.`, `:`, `//`, and `..`, while `safe_scene` rejects empty strings, leading `/`, `//`, `:`, and `..` on `?scene=`. For `?live=1`, `fetch_checked` sends `RequestCache::NoCache` with `If-None-Match` and `If-Modified-Since` (`304 Not Modified` transfers `0 B`), and `Revisions::record_changed` hashes `200 OK` bodies with `fnv1a_64` so `hot_swap_scene` runs only when bytes change.

### `O(1)` `CadTextPainter` overlays and 6-step `StageHost` lockstep (`src/text_overlay.rs:36:101`, `src/stage_host.rs:225:237`, `src/stage_host.rs:240:269`)

```rust
--8<-- "laika_viewer/src/text_overlay.rs:36:101"
```

```rust
--8<-- "laika_viewer/src/stage_host.rs:225:237"
```

```rust
--8<-- "laika_viewer/src/stage_host.rs:240:269"
```

- **Zero-cost cold CAD path and `O(1)` anchors:** `paint_cad_text` forwards `pkt: Option<&ScenePacket>` so `entity_label_anchor_mm` reads cached `row_world_bounds` in `O(1)`, draws the square `Noto Sans` single-selection nameplate without `NewCM`, and streams `fonts/NewCM*.otf` via `spawn_font_warmup` only when `view_names` or an entity `text` label is active.
- **6-step `StageHost::show_stage` lockstep:** Each frame runs `scene3.sync_camera`, binds `pres.stage.lens = Some(lens)`, evaluates `pres.stage.frame(now_ms)`, updates `scene3.sync_objects`, renders WebGPU `vp.draw_passive_rect` in `rect_3d`, and composites `pres.paint_mode(..., true)` on top.

## Build

### Step 1 · `Cargo.toml`

Defines the complete `13`-member workspace manifest with panic-free lints, `eframe` WebGPU bindings, `wasm32` dependencies, and `opt-level = "z"` release profiles.

```toml
--8<-- "laika_viewer/Cargo.toml"
```

### Step 2 · `src/lib.rs`

Re-exports all `10` `L0`–`L6` crates, declares the root web/stage modules, and exports `run_web`, `reload_scene`, `execute_command_json`, and `ui_state_json` on `wasm32`.

```rust
--8<-- "laika_viewer/src/lib.rs"
```

### Step 3 · `src/web_app.rs`

Implements `BootState`, `#[wasm_bindgen(start)] pub fn run_web`, `start_on_canvas`, `finish_boot`, `hot_swap_scene`, `RELOAD_GEN`-guarded `reload_scene`, and JSON command bridges.

```rust
--8<-- "laika_viewer/src/web_app.rs"
```

### Step 4 · `Trunk.toml`

Configures zero-hook Trunk `0.21.14` bundling (`public_url = "./"`, `no_sri = true`, port `8770`, and `Cache-Control = "no-store"`).

```toml
--8<-- "laika_viewer/Trunk.toml"
```

### Step 5 · `index.html`

Preloads `view_floor.yaml` and `view_floor.pb`, mounts `<canvas id="canvas">` with `data-wasm-opt="z"`, and copies `scenes`, `fonts`, and `decks` assets.

```html
--8<-- "laika_viewer/index.html"
```

### Step 6 · `AGENTS.md`

Documents `L0`–`L6` crate layer boundaries, panic-free lint rules, and SI metre / CAD millimetre conventions.

```markdown
--8<-- "laika_viewer/AGENTS.md"
```

### Step 7 · `ATTRIBUTION.md`

Records licenses for bundled `Noto Sans` (SIL OFL 1.1), `New Computer Modern 8.1.1` (GUST 1.0), and Stage deck marks.

```markdown
--8<-- "laika_viewer/ATTRIBUTION.md"
```

### Step 8 · `src/scene.rs`

Implements `data_base`, `safe_scene`, `path_scene`, `route_with_path`, `#session=<base64>` `decode_hash`, and concurrent `fetch_all` manifest and Potree loading.

```rust
--8<-- "laika_viewer/src/scene.rs"
```

### Step 9 · `src/live.rs`

Implements `fnv1a_64`, `LiveConfig::parse`, `Revisions`, and `spawn_poller` conditional HTTP `ETag`/`Last-Modified` and byte-hash polling.

```rust
--8<-- "laika_viewer/src/live.rs"
```

### Step 10 · `src/url_params.rs`

Applies two-phase URL query options (`apply_url_options`, `apply_boot_scene`, `fetch_reload_scene`, `set_canvas_attrs`) and the origin-checked `postMessage` listener.

```rust
--8<-- "laika_viewer/src/url_params.rs"
```

### Step 11 · `src/text_overlay.rs`

Implements `CadTextPainter` (`512`-entry `NewCM` `Expr` cache with `O(1)` `ScenePacket` label anchors and camera-rebased 3D TeX halos) and square `Noto Sans` single-selection nameplates.

```rust
--8<-- "laika_viewer/src/text_overlay.rs"
```

### Step 12 · `src/stage_fetch.rs`

Resolves short `?stage=` aliases, warms `fonts/NewCM*.otf` via `fetch_all`, and streams `index.yaml`, chapter `.yaml` files, and deck PNGs.

```rust
--8<-- "laika_viewer/src/stage_fetch.rs"
```

### Step 13 · `src/stage_host.rs`

Implements `StageHost` (`StageIntegration`), driving 3D-Left / 2D-Right `Scene3` and `Presentation` frames plus on-demand `CadTextPainter` upgrades.

```rust
--8<-- "laika_viewer/src/stage_host.rs"
```

## Run and observe

Verify all `13` stages, render the `26` tutorial figures, and build the release WebAssembly bundle:

```sh
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- verify-stages
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- render-tutorials target/tutorials
trunk build --release
```

Serve locally with `trunk serve --port 8770` and open `http://127.0.0.1:8770/?data=off` or `?stage=thrust-network_analysis_one_node&data=off` in a WebGPU browser.

| Workflow | Browser WebGPU (`trunk serve`) | Desktop (`cargo run -p laika-viewer`) |
| --- | --- | --- |
| **Default CAD view** | `http://127.0.0.1:8770/?data=off` | `-- assets/scenes/view_floor.yaml` |
| **Lighting / Arctic** | `?lit=1`, `?arctic=1`, `A`, or `view.arctic` | `--lit`, `--arctic`, `A`, or `view.arctic` |
| **Potree 2.0** | `?scene=...`, `open <url>/metadata.json`, or drop 3 files | `-- path/to/potree_dir --edl 0.35 --point-size 5` |
| **CAD / scan files** | `?scene=`, `#session=<base64>`, `open`, or drop | Positional paths, `open <path>`, or drop |
| **Exports & PNG** | `save`, `export`, `view.screenshot` (Blob download) | `save`, `export`, `view.screenshot`, or `--capture` |

## Predict and try

Run the root crate routing, `#session=` hash, and `fnv1a_64` live-validator unit tests:

```sh
cargo xtest -p laika_viewer -- --nocapture
```

- **Routing firewall:** `short_path_routing_and_hash_session_bridge_obey_safety_invariants` confirms `/laika/view_lines` maps to `scenes/view_lines.yaml` while `/laika/index.html`, `/laika/..`, `/a//b`, and `/.env` return `None`.
- **DOM readiness:** Opening `?data=off&ortho=1&cmd=solid.block_with_hole+0,0,920+220+220+60+65` loads `654` floor entities plus `1` perforated block, setting `data-laika-ready="1"` and `data-laika-objects="655"`.

## Question and answer

**How does one Rust workspace produce a desktop GUI, a headless CLI/MCP server, and a zero-JS WebAssembly app without duplicating state logic?**

??? tip "Answer"
    `L0`–`L5` and `mcp` avoid UI and windowing crates so `laika-viewer-cli` runs headlessly, while `L6` (`ui-egui` and `stage`) targets `eframe` abstractly across both `eframe::run_native` and `eframe::WebRunner`.

## Validation

Run `cargo clippy --workspace --all-targets --target x86_64-unknown-linux-gnu -- -D warnings`, `cargo xtest -p laika_viewer`, `laika-viewer-cli verify-stages`, and `trunk build --release` to verify all `233` workspace files across Stages `01..=13`.

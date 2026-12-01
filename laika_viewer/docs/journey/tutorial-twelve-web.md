# Tutorial 13 · Zero-JS WebAssembly viewer, standalone Trunk bundle and Chrome WebGPU

## Goal

Complete the root `laika_viewer` WebAssembly crate (`Cargo.toml`, `src/lib.rs`, `src/scene.rs`, `src/live.rs`, `src/url_params.rs`, `src/text_overlay.rs`, `src/stage_fetch.rs`, `src/stage_host.rs`, `Trunk.toml`, `index.html`, `AGENTS.md`, and `ATTRIBUTION.md`) so the exact same `LaikaWorkbench` + `StageHost` builds standalone via `trunk build` in any folder and launches in the browser over WebGPU in crisp **flat unlit CAD colour** by default!

![Two-bay continuous colonnade with perforated BRep plinths, double-curved NURBS bay vaults, and perimeter ellipse running identically on native desktop and browser WebGPU](../screenshots/tutorials/t12.png)

## How it works

In `src/lib.rs`, `#[wasm_bindgen(start)] pub fn run_web()` starts automatically as soon as Trunk's generated WebAssembly loader instantiates `laika_viewer_bg.wasm`—requiring **zero handwritten `<script>` tags, `.js` files, or external monorepo hooks** in `laika_viewer/`. `start_on_canvas` locates `<canvas id="canvas">`, loads the default connected Wood C++ `view_floor` scene (`654` objects: `quarter_0..3`, `oculus`, `#AD8D68` wedges, cross-lapped plates, and Ø8/Ø4 pins, falling back to `doc.demo_scene` when offline without assets), opens in **flat unlit CAD colour** (`DisplayStyle::ShadedEdges`, `lighting: false`, `outlines: false` — zero idle AO passes, with `?lit=1`, `?arctic=1`, `?edl=`, and `?point_size=` available via URL or `Command:` dock), fetches sibling `hierarchy.bin` + `octree.bin` automatically whenever a scene manifest references a Potree 2.0 `metadata.json`, attaches `StageHost` (`?stage=`), mounts `LaikaWorkbench` via `eframe::WebRunner`, marks `data-laika-ready="1"`, and exports `execute_command_json` and `ui_state_json` for automated Chrome WebGPU verification.

![eframe::WebRunner entry point, zero-JS Trunk HTML shell, and GitHub Pages CI/CD pipeline](../screenshots/tutorials/explain-12-web.png)

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md) through [Tutorial 12](tutorial-thirteen-stage.md). Owns **12 root files** (`214` total verified files across Tutorials `1..=13`, every file `<= 280` lines):

1. `Cargo.toml`
2. `src/lib.rs`
3. `src/scene.rs`
4. `src/live.rs`
5. `src/url_params.rs`
6. `src/text_overlay.rs`
7. `src/stage_fetch.rs`
8. `src/stage_host.rs`
9. `Trunk.toml`
10. `index.html`
11. `AGENTS.md`
12. `ATTRIBUTION.md`

### Final workspace completion (`Stage 13` — full workspace)

Replace your incremental root `Cargo.toml` with the complete `13`-stage workspace manifest in Step 1 (adding `log = "0.4"` and `[target.'cfg(target_arch = "wasm32")'.dependencies]`) and replace `src/lib.rs` with the complete WebAssembly + `StageHost` entry point in Step 2.

## Core code walkthrough

### Automatic `#[wasm_bindgen(start)]` WebGPU bootstrap (`src/lib.rs:46:111`)

```rust
--8<-- "laika_viewer/src/lib.rs:46:111"
```

If browser WebGPU adapter creation fails (for instance on an unflagged headless browser), `run_web` records the diagnostic string on `#canvas[data-laika-error]` instead of panicking; on success, `start_on_canvas` keeps `DisplaySettings::default()` (`ShadedEdges`, flat unlit colour), applies URL query parameters (`apply_url_params`), sets `data-laika-ready="1"`, and stores the `WebRunner` in thread-local storage so `execute_command_json` can drive the live canvas.

## Build

### Step 1 · `Cargo.toml`

- **What you're building:** Final `13`-member (`"."` + `12` crate/app subdirectories) root workspace manifest with `[workspace.lints]`, shared `[workspace.dependencies]`, `wasm32`-only browser bindings, and `[profile.release]` (`lto = "thin"`, `codegen-units = 1`).
- **Key invariant:** `[profile.dev.package."*"] opt-level = 2` keeps debug builds fast enough for smooth `60 fps` `wgpu` + `laika_rs` NURBS/BRep tessellation during local development.
- **Watch out for:** Gate `wasm-bindgen`, `wasm-bindgen-futures`, and `web-sys` under `[target.'cfg(target_arch = "wasm32")'.dependencies]` so native builds stay lean.

```toml
--8<-- "laika_viewer/Cargo.toml"
```

### Step 2 · `src/lib.rs`

- **What you're building:** Root library re-exporting all `10` `L0..L6` crates plus `#[cfg(target_arch = "wasm32")] mod web_app` (`run_web`, `execute_command_json`, `ui_state_json`, `reload_scene`).
- **Key invariant:** Opens in pure flat unlit CAD colour by default (no forced `Arctic` post-pass unless requested via `?arctic=1` / `Arctic` / `A`), while `execute_command_json` borrows `LaikaWorkbench` through `eframe::WebRunner::app_mut` so browser automation can execute any of the `114` engine commands live!
- **Watch out for:** Always surface WebGPU startup errors via `#canvas[data-laika-error]` rather than `.unwrap()`.

```rust
--8<-- "laika_viewer/src/lib.rs"
```

### Step 3 · `Trunk.toml`

- **What you're building:** Standalone, zero-hook Trunk `0.21.14` bundler configuration (`public_url = "./"`, `no_sri = true`).
- **Key invariant:** Zero external Node.js hooks or monorepo relative paths—`trunk build` and `trunk serve` succeed out-of-the-box in any folder bootstrapped with `assets/` and `examples/` (verified automatically inside `target/stage-verify/13-web-stage-complete`)!
- **Watch out for:** `public_url = "./"` makes `dist/` portable across both `http://127.0.0.1:8770/` and GitHub Pages subpath `https://petrasvestartas.github.io/laika/`.

```toml
--8<-- "laika_viewer/Trunk.toml"
```

### Step 4 · `index.html`

- **What you're building:** Self-contained zero-JavaScript HTML5 shell mounting full-viewport `#canvas`, copying local `assets/scenes` and `examples/stage` (`data-trunk rel="copy-dir"`), compiling the `laika_viewer` Rust `cdylib` via `data-trunk rel="rust"`, and providing a crisp `#111111` bottom-right `#viewer-docs` corner triangle to `./docs/`.
- **Key invariant:** Zero `.js`/`.ts` scripts anywhere in `laika_viewer/` (`AGENTS.md`), and only self-contained `laika_viewer/{assets,examples}` asset copies.
- **Watch out for:** Set `width: 100vw; height: 100vh; overflow: hidden;` on `html, body, #canvas` so browser scrollbars never clip the `32 px` `Command:` dock.

```html
--8<-- "laika_viewer/index.html"
```

### Step 5 · `AGENTS.md`

- **What you're building:** Standing architectural & quality contract enforced across every crate (`L0..L6` DAG, zero `unwrap`/`unsafe`, SI/mm boundaries, `ThemeTokens`, `<area>.<thing>` commands).
- **Key invariant:** Keeping `AGENTS.md` inside the repository alongside `audit.rs` and `verify-stages` turns engineering conventions into executable invariants.
- **Watch out for:** Update `AGENTS.md` only when intentionally evolving workspace-wide layer rules.

```markdown
--8<-- "laika_viewer/AGENTS.md"
```

### Step 6 · `ATTRIBUTION.md`

- **What you're building:** License attribution record for bundled permissive assets (`NotoSans` under SIL OFL 1.1 and `NewComputerModern` under GUST Font License).
- **Key invariant:** Every font, icon, or sample mesh shipped in `assets/` must carry an explicit permissive license entry.
- **Watch out for:** Never bundle CC-BY-NC or unattributed third-party assets.

```markdown
--8<-- "laika_viewer/ATTRIBUTION.md"
```

### Step 7 · `src/scene.rs`

- **What you're building:** Browser scene URL routing (`?scene=`, short `/laika/view_*` path segments, `?data=`, `?live=1`, `#session=<base64>` Python bridge) and async YAML/JSON `.pb`/`.pb.gz`/Potree `metadata.json` (`hierarchy.bin` + `octree.bin`) manifest loading (`fetch_bytes`, `load`).
- **Key invariant:** `safe_scene` and `path_scene` reject `..`, `//`, `:`, `.html`, and leading `/` path escapes before issuing any browser `fetch`.
- **Watch out for:** Pre-fetch sibling `hierarchy.bin` and `octree.bin` via `potree2_sibling_paths` before handing the in-memory `payloads` map to `laika_viewer_io::load_manifest_with`.

```rust
--8<-- "laika_viewer/src/scene.rs"
```

### Step 8 · `src/live.rs`

- **What you're building:** Non-blocking `?live=1` ETag / `Last-Modified` + FNV-1a `64`-bit content-fingerprint poller (`spawn_poller`) hot-swapping scenes in place while preserving the user's `OrbitCamera` pose.
- **Key invariant:** `RequestCache::NoStore` bypasses stale browser HTTP caches on `HEAD`/`GET` live polls without flashing or resetting camera orientation.
- **Watch out for:** Compare both HTTP validator headers and FNV-1a byte hashes so static servers without `ETag` still trigger clean hot reloads.

```rust
--8<-- "laika_viewer/src/live.rs"
```

### Step 9 · `src/url_params.rs`

- **What you're building:** URL query-parameter applier (`?style=`, `?lit=`/`?lighting=`, `?arctic=`, `?shadows=`, `?outlines=`, `?outline=`, `?edl=`, `?point_size=`/`?cloud=`, `?ortho=`, `?opacity=`, `?chrome=0`, `?ground=0`, `?cmd=...`) plus `window` `postMessage` reload listener (`laika-viewer:reload-scene` / `session-viewer:reload-scene`).
- **Key invariant:** Validates `ev.origin()` or `window.parent` before accepting `postMessage` scene reload requests.
- **Watch out for:** Run `apply_url_params` *before* fitting initial scene bounds so `?ortho=1` computes orthographic `distance_m` accurately.

```rust
--8<-- "laika_viewer/src/url_params.rs"
```

### Step 10 · `src/text_overlay.rs`

- **What you're building:** `CadTextPainter` rendering 3D CAD `Text` annotations (`$F_{ji} = q_{ij}\ell_{ij}$` OpenType `MATH` equations and prose) and `View Names` object nameplates via `laika-viewer-stage`'s `NewCM` + `swash` glyph atlas with dilated viewport-background halos.
- **Key invariant:** Caches laid-out `Expr` boxes (capped at `256` entries) so 3D mathematical annotations render at `60 fps` with zero per-frame re-typesetting.
- **Watch out for:** Re-project 3D `Point` anchors through `OrbitCamera` on camera motion while reusing cached glyph quads when stationary.

```rust
--8<-- "laika_viewer/src/text_overlay.rs"
```

### Step 11 · `src/stage_fetch.rs`

- **What you're building:** Short Stage deck alias table (`01`/`tna` -> `thrust-network_analysis_one_node`, `fd` -> `force-density`, `matrices` -> `force-density-matrices`, ...) and async browser YAML + PNG deck loader (`decks/<slug>/index.yaml`).
- **Key invariant:** Tries bundled local `decks/<slug>/` (`copy-dir examples/stage`) first and falls back cleanly to `{data_base}stage/<slug>/`.
- **Watch out for:** Sanitize deck slugs before building relative fetch URLs.

```rust
--8<-- "laika_viewer/src/stage_fetch.rs"
```

### Step 12 · `src/stage_host.rs`

- **What you're building:** `StageHost` implementing `StageIntegration`: renders the interactive 3D `Scene3` WebGPU viewport on the **LEFT** (`ViewportTarget::draw_passive_rect`) and the 2D OpenType `MATH` TeX slide & matrix column on the **RIGHT** (`Presentation::paint_mode`).
- **Key invariant:** Synchronizes `Scene3::sync_camera` -> `stage.lens = Some(lens)` -> `stage.frame(now_ms)` -> `Scene3::sync_objects` in lockstep on every frame so 2D open-circle nodes, `0.60`-aspect arrowheads, and collision-avoiding 3D TeX labels align pixel-for-pixel with WebGPU 3D network bars!
- **Watch out for:** Keep `Scene3` flat-shaded (`lighting: false`, `show_grid: false`) so force/form diagram linework matches right-pane equation colours exactly.

```rust
--8<-- "laika_viewer/src/stage_host.rs"
```

## Run and observe

Verify all `13` stages end-to-end (including the isolated standalone `trunk build` in `target/stage-verify/13-web-stage-complete`), regenerate all `26` tutorial figures, and build the release WebAssembly bundle:

```sh
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- verify-stages
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- render-tutorials
trunk build --release
```

Serve `dist/` (`trunk serve --port 8770`) and open Google Chrome with WebGPU enabled (`google-chrome --enable-unsafe-webgpu --enable-features=Vulkan,DefaultANGLEVulkan,VulkanFromANGLE http://127.0.0.1:8770/?data=off`) to orbit the `654`-object connected Wood C++ floor in crisp **flat unlit CAD colour**, press `A` (or type `arctic`) to toggle half-res GTAO + floor shadows, type `layer` + `Enter` to select and drag `quarter_0` at `80 fps` with manipulation-only `OSnap`, drag-and-drop a local Potree 2.0 trio (`metadata.json` + `hierarchy.bin` + `octree.bin`) or `.ply`/`.xyz` cloud directly onto `#canvas`, or open `?stage=thrust-network_analysis_one_node&data=off` and `?stage=tutorials-interaction&chapter=11&data=off`!

### Web ↔ Standalone Desktop Workflow Reference

Every workflow runs identically across the **Browser WebGPU App** (`laika_viewer` WASM) and the **Standalone Native Desktop App** ([Tutorial 9](tutorial-nine-ui.md) `laika-viewer` & [Tutorial 11](tutorial-eleven-cli.md) `laika-viewer-cli`):

| Task | Browser WebGPU (`trunk serve` / GitHub Pages) | Standalone Desktop (`cargo run -p laika-viewer`) |
| --- | --- | --- |
| **Flat unlit CAD default** | `http://127.0.0.1:8770/?data=off` (`lighting: false`) | `cargo run -p laika-viewer -- assets/scenes/view_floor.yaml` |
| **Headlight Lighting / Arctic GTAO** | `?lit=1`, `?arctic=1`, press `A`, or `view.lighting` / `view.arctic` | `--lit`, `--arctic`, press `A`, or `view.lighting` / `view.arctic` |
| **Potree 2.0 (`metadata.json` + `hierarchy.bin` + `octree.bin`)** | `?scene=...`, `open <url>/metadata.json`, or **drag-and-drop / multi-select `metadata.json` + `hierarchy.bin` + `octree.bin` together** | `cargo run -p laika-viewer -- path/to/potree_dir --edl 0.35 --point-size 5`, `open path/to/potree_dir`, or drag folder onto window |
| **`.ply` / RGB `.xyz` / `.pb` / `.obj` / `.laika`** | `?scene=`, `open` / `import` picker, `#session=<base64>`, or drag-and-drop | CLI path(s), `open <path>` / `import <path>`, or drag-and-drop |
| **Adjust Potree splat size & EDL** | `?point_size=5&edl=0.35` or `view.point_size 5` / `view.edl 0.35` | `--point-size 5 --edl 0.35` or `view.point_size 5` / `view.edl 0.35` |
| **Export `.laika` / `.obj` / PNG** | `save`, `export`, `view.screenshot` (instant browser downloads) | `save scene.laika`, `export mesh.obj`, `view.screenshot vp.png`, or `--capture vp.png` |

## Predict and try

1. **Root URL routing & `#session=` invariants:** Run the `2` root unit tests verifying path-escape rejection and FNV-1a live-poll fingerprinting:

```sh
cargo xtest -p laika_viewer -- --nocapture
```

2. **Live WebGPU DOM attributes:** Open `http://127.0.0.1:8770/?data=off&ortho=1&cmd=solid.block_with_hole+0,0,920+220+220+60+65` in Chrome WebGPU and predict the DOM attributes on `#canvas` once `start_on_canvas` finishes:
   - `start_on_canvas` loads the bundled `assets/scenes/view_floor.yaml` (`654` objects) in flat unlit `ShadedEdges` mode, applies scale-matched `Orthographic` projection, and places `solid.block_with_hole` (`+1` object).
   - Inspect `#canvas` in Chrome DevTools Elements: **`data-laika-ready="1"`** and **`data-laika-objects="655"`**!

## Question and answer

**How does `Laika Viewer` run identically as a native OS window, a headless CLI/MCP server, and a zero-JS WebAssembly web app from a single Rust workspace?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Trace the dependency boundary across `L0` (`model`), `L1` (`geometry`, `mesh`, `render`), `L3` (`doc`), `L4` (`io`), `L5` (`engine`), and `L6` (`ui-egui`, `stage`, `mcp`).

    **The answer:** Keeping `L0..L5` `100%` free of windowing and UI crates allows `laika-viewer-cli` and `laika-viewer-mcp` to execute every command, Potree/CAD import, and `wgpu` snapshot headlessly, while `L6` (`laika-viewer-ui-egui` + `laika-viewer-stage`) targets `eframe` + `egui_wgpu` abstractly—so native desktop (`eframe::run_native`) and browser WebAssembly (`eframe::WebRunner`) compile the exact same `LaikaWorkbench` struct without a single line of JavaScript glue.

## Validation

Verified end-to-end via `laika-viewer-cli verify-stages` (`<= 280`-line retypeability cap, `100%` `--8<--` ownership across `214` files, monotonic stage manifests, and `13/13` stages passing `clippy -- -D warnings`, `cargo test`, `wasm32-unknown-unknown`, and standalone `trunk build`), `cargo xtest -p laika_viewer` (`2/2` passed), `trunk build --release`, Vite documentation build in `laika_tests`, and Google Chrome Vulkan WebGPU execution (`#canvas[data-laika-ready="1"]`).

# Tutorial 12 · Zero-JS WebAssembly viewer, live scene routing, browser file I/O and Chrome WebGPU

## Goal

Complete the browser & desktop file I/O modules (`crates/ui-egui/src/{web_io.rs, web_capture.rs}`) and the root `laika_viewer` WebAssembly crate (`Cargo.toml`, `src/{scene.rs, live.rs, url_params.rs, lib.rs}`, `Trunk.toml`, `index.html`, `AGENTS.md`, and `ATTRIBUTION.md`) so `LaikaWorkbench` supports short scene URLs (`/laika/view_lines`), `#session=<base64>` Python notebooks, live `ETag`/`FNV-1a` reload polling (`?live=1`), browser Open/Save/Import/Export/Screenshot/Drag-and-Drop, and standalone `trunk build`!

![Two-bay continuous colonnade with perforated BRep plinths, double-curved NURBS bay vaults, and perimeter ellipse running identically on native desktop and browser WebGPU](../screenshots/tutorials/t12.png)

## How it works

In `src/lib.rs`, `#[wasm_bindgen(start)] pub fn run_web()` starts automatically as soon as Trunk's generated WebAssembly loader instantiates `laika_viewer_bg.wasm`—requiring **zero handwritten `<script>` tags or `.js` files** in `laika_viewer/`:

- **Scene Routing & `#session=` Python Bridge (`src/scene.rs`):** Checks `window.location.hash` first for `#session=<base64_or_url_safe_base64>` (unpacking optional gzip + `laika_proto` bytes from `laika_py.viewer`), then resolves `?scene=` or short GitHub Pages path segments (`/laika/view_lines`, `/view_floor`) against `?data=` or the public R2 bucket `DATA_BASE`, falling back to `scenes/view_floor.yaml`.
- **Live Scene Polling & `reload_scene` (`src/live.rs`, `src/url_params.rs`, `src/lib.rs`):** `spawn_poller` runs an async `wasm_bindgen_futures::spawn_local` loop (`?live=1` or `?live=<url>`, `?poll=<sec>` default `5` s) checking `ETag`, `Last-Modified`, and `64`-bit `FNV-1a` byte hashes, while `reload_scene` and the `window` `message` listener (`laika-viewer:reload-scene` / `session-viewer:reload-scene`) hot-swap `Document` geometry while **preserving the current camera pose and display settings**!
- **Browser File I/O, Drag-and-Drop & Viewport PNG (`crates/ui-egui/src/{web_io.rs, web_capture.rs}`):** Wires `egui::DroppedFile` drag-and-drop (1 undo step across desktop and WASM), `<input type="file">` pickers (`open`, `import`), Blob downloads (`save` -> `scene.laika`, `export` -> `scene.obj`), and offscreen WebGPU `RGBA8` -> `encode_rgba_png` downloads (`screenshot` -> `laika-viewport.png`).

![eframe::WebRunner entry point, zero-JS Trunk HTML shell, and GitHub Pages CI/CD pipeline](../screenshots/tutorials/explain-12-web.png)

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md) through [Tutorial 11](tutorial-eleven-cli.md). Owns **11 files** completing `100%` workspace closure (every file `<= 280` lines):

1. `Cargo.toml`
2. `crates/ui-egui/src/web_io.rs`
3. `crates/ui-egui/src/web_capture.rs`
4. `src/scene.rs`
5. `src/live.rs`
6. `src/url_params.rs`
7. `src/lib.rs`
8. `Trunk.toml`
9. `index.html`
10. `AGENTS.md`
11. `ATTRIBUTION.md`

### Append-only completion (`Stage 12` — full workspace)

Append the `wasm32` browser dependencies (`flate2`, `js-sys`, `log`, `wasm-bindgen`, `wasm-bindgen-futures`, `web-sys`, `[target.'cfg(target_arch = "wasm32")'.dependencies]`, and `[profile.*]`) to root `Cargo.toml` and wire `src/{scene.rs, live.rs, url_params.rs, lib.rs}`.

## Core code walkthrough

### Automatic `#[wasm_bindgen(start)]` WebGPU & `#session=` bootstrap (`src/lib.rs:41:115`)

```rust
--8<-- "laika_viewer/src/lib.rs:41:115"
```

If browser WebGPU adapter creation fails, `run_web` records the diagnostic string on `#canvas[data-laika-error]` instead of panicking; on success, `start_on_canvas` decodes `#session=<base64>` or fetches the routed YAML manifest, mounts `LaikaWorkbench`, sets `data-laika-ready="1"`, installs the `postMessage` reload listener, and spawns `live::spawn_poller` when `?live=` is active.

## Build

### Step 1 · `Cargo.toml`

- **What you're building:** Final `12`-member root workspace manifest with `[workspace.lints]`, shared `[workspace.dependencies]` (including pure-Rust `web-sys` `Blob`, `File`, `Headers`, `HtmlInputElement`, `MessageEvent`, `Request`, and `Url` features), and `[profile.release]`.
- **Key invariant:** `[profile.dev.package."*"] opt-level = 2` keeps debug builds fast enough for smooth `60 fps` `wgpu` + `laika_rs` NURBS/BRep tessellation.
- **Watch out for:** Gate `wasm-bindgen`, `wasm-bindgen-futures`, and `web-sys` under `[target.'cfg(target_arch = "wasm32")'.dependencies]` so native builds stay lean.

```toml
--8<-- "laika_viewer/Cargo.toml"
```

### Step 2 · `crates/ui-egui/src/web_io.rs`

- **What you're building:** Interactive `LaikaWorkbench` file picker (`<input type="file">`), `Blob` `<a download>` triggers (`scene.laika`, `scene.obj`), and cross-platform `egui::DroppedFile` drag-and-drop (`import_dropped_files`).
- **Key invariant:** Dropping one or more `.laika`, `.pb`, `.json`, `.obj`, or `.xyz` files records exactly **1** undo snapshot before mutating `doc` and pushes an object-count confirmation to `ui_state`.
- **Watch out for:** Queue async `File::array_buffer()` results through thread-local `QUEUE` and drain them on the next `egui` frame rather than borrowing `WebRunner` re-entrantly.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/web_io.rs"
```

### Step 3 · `crates/ui-egui/src/web_capture.rs`

- **What you're building:** Viewport `PNG` screenshot capture (`view.screenshot` / `screenshot`) rendering offscreen `Rgba8Unorm` + `SsaoPass` onto `ViewportTarget`'s `RenderDevice`, reading back `256`-byte-aligned rows (`map_async` on WebGPU, `render_scene_rgba8_ao` natively), encoding via `encode_rgba_png`, and downloading `laika-viewport.png`.
- **Key invariant:** Rendering directly into a `COPY_SRC` offscreen target avoids blank swapchain `toBlob()` captures on WebGPU and excludes UI chrome panels automatically.
- **Watch out for:** Unpad `bytes_per_row = (w * 4).div_ceil(256) * 256` row-by-row before calling `encode_rgba_png`.

```rust
--8<-- "laika_viewer/crates/ui-egui/src/web_capture.rs"
```

### Step 4 · `src/scene.rs`

- **What you're building:** Scene URL router (`DATA_BASE`, `path_scene`, `safe_scene`, `route_with_path`, `resolve_item_url`, `decode_hash`) and `wasm32` YAML/JSON `.pb`/`.pb.gz` manifest fetcher (`load`).
- **Key invariant:** `path_scene` extracts short GitHub Pages URLs (`/laika/view_lines`, `/view_floor`) while rejecting `.html`, `.`, `..`, `:`, `//`, and bare mount roots (`""`, `"laika"`).
- **Watch out for:** Check `#session=<base64>` before `?scene=` so `laika_py.viewer`'s `?scene=notebook.yaml&data=off#session=...` loads directly from the hash without a `404` fetch!

```rust
--8<-- "laika_viewer/src/scene.rs"
```

### Step 5 · `src/live.rs`

- **What you're building:** Live scene polling (`LiveConfig::parse`, `fnv1a_64`, `Revisions`, `spawn_poller`) supporting `?live=1` or `?live=<manifest_url>` and `?poll=<sec>` (default `5` s).
- **Key invariant:** Combines conditional HTTP validators (`If-None-Match` / `If-Modified-Since` -> `304 Not Modified`) with a deterministic `64`-bit `FNV-1a` byte hash so identical republishes never reset selection or trigger redundant GPU uploads.
- **Watch out for:** Clamp `?poll=` to `[1.0, 3600.0]` seconds so hostile query strings cannot spin a `0 ms` fetch storm.

```rust
--8<-- "laika_viewer/src/live.rs"
```

### Step 6 · `src/url_params.rs`

- **What you're building:** Browser URL display-mode / Session Viewer command adapter (`apply_url_params`, `window_aspect`) and same-origin / `window.parent` `message` event listener (`install_message_listener`).
- **Key invariant:** Only `postMessage` events from `window.location.origin` or `window.parent` with `type` `"laika-viewer:reload-scene"` or `"session-viewer:reload-scene"` can trigger `reload_scene`.
- **Watch out for:** Retain the `Closure<dyn FnMut(MessageEvent)>` in thread-local storage without `.forget()`.

```rust
--8<-- "laika_viewer/src/url_params.rs"
```

### Step 7 · `src/lib.rs`

- **What you're building:** Root library re-exporting all `9` `L0..L6` crates plus `run_web`, `reload_scene`, `execute_command_json`, and `ui_state_json`.
- **Key invariant:** Both `reload_scene` and `live::spawn_poller` route through `hot_swap_scene`, swapping `doc.session` in place while preserving `doc.camera`, `doc.display`, and `doc.cplane`!
- **Watch out for:** Guard `reload_scene` with a monotonic `RELOAD_GEN` counter so an older slow fetch never overwrites a newer reload.

```rust
--8<-- "laika_viewer/src/lib.rs"
```

### Step 8 · `Trunk.toml`

- **What you're building:** Standalone, zero-hook Trunk bundler configuration (`public_url = "./"`, `no_sri = true`).
- **Key invariant:** Zero external Node.js hooks or monorepo relative paths—`trunk build` and `trunk serve` succeed out-of-the-box in any standalone folder!
- **Watch out for:** `public_url = "./"` makes `dist/` portable across both `http://127.0.0.1:8770/` and GitHub Pages subpath `https://petrasvestartas.github.io/laika/`.

```toml
--8<-- "laika_viewer/Trunk.toml"
```

### Step 9 · `index.html`

- **What you're building:** Self-contained zero-JavaScript HTML5 shell mounting full-viewport `#canvas`, copying `assets/scenes` via Trunk, and compiling the `laika_viewer` Rust `cdylib`.
- **Key invariant:** Zero `.js`/`.ts` scripts (`AGENTS.md`).
- **Watch out for:** Set `width: 100vw; height: 100vh; overflow: hidden;` on `html, body, canvas` so browser scrollbars never clip the `egui` status dock.

```html
--8<-- "laika_viewer/index.html"
```

### Step 10 · `AGENTS.md`

- **What you're building:** Standing architectural & quality contract enforced across every crate (`L0..L6` DAG, zero `unwrap`/`unsafe`, SI/mm boundaries, `ThemeTokens`, `<area>.<thing>` commands).
- **Key invariant:** Keeping `AGENTS.md` inside the repository alongside `audit.rs` and `verify-stages` turns engineering conventions into executable invariants.
- **Watch out for:** Update `AGENTS.md` only when intentionally evolving workspace-wide layer rules.

```markdown
--8<-- "laika_viewer/AGENTS.md"
```

### Step 11 · `ATTRIBUTION.md`

- **What you're building:** License attribution record for bundled permissive assets (`NotoSans-Regular.ttf` under SIL OFL 1.1).
- **Key invariant:** Every font, icon, or sample mesh shipped in `assets/` must carry an explicit permissive license entry.
- **Watch out for:** Never bundle CC-BY-NC or unattributed third-party assets.

```markdown
--8<-- "laika_viewer/ATTRIBUTION.md"
```

## Run and observe

Verify all `12` stages end-to-end, render the local vaulted-floor YAML scene headlessly, and build the release WebAssembly bundle:

```sh
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- exec \
  --open assets/scenes/view_floor.yaml --cmd "arctic on" --render target/view_floor_cli.png
trunk build --release
```

Serve `dist/` (`trunk serve --port 8770`) and open `http://127.0.0.1:8770/?scene=view_floor&data=off` or a `#session=<base64>` URL in Chrome WebGPU—or type `save`, `open`, `import`, `export`, or `screenshot` into `Command >` (or drag-and-drop `.laika`, `.pb`, `.json`, `.obj`, `.xyz` files directly onto the canvas)!

## Predict and try

Open `http://127.0.0.1:8770/?scene=view_floor&data=off&chrome=0` in Chrome WebGPU and predict the DOM attributes on `#canvas` once `start_on_canvas` finishes:

- `route_with_path` resolves `scenes/view_floor.yaml` locally (`data=off`), unpacks stored-gzip `scenes/view_floor.pb`, frames the `491` vaulted-floor meshes & polylines in Arctic mode, and hides UI panels (`chrome=0`).
- Inspect `#canvas`: `data-laika-ready="1"` and `data-laika-objects="491"`!

## Question and answer

**Why does `reload_scene` (and `live::spawn_poller`) hot-swap `Document::load_session` inside the running `LaikaWorkbench` instead of calling `window.location.reload()`?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Trace what happens to the WebGPU adapter/device, compiled WGSL pipelines, and the user's current `OrbitCamera` yaw/pitch/zoom if an iframe reloads the whole HTML document whenever a Python script republishes a `.pb` file.

    **The answer:** Reloading the page destroys the WebGPU context, flashes white, recompiles pipelines, and resets the user's camera back to default isometric. Swapping `doc.session` inside `hot_swap_scene` while preserving `doc.camera`, `doc.display`, and `doc.cplane` updates 3D geometry instantaneously from the exact angle the user is inspecting!

## Validation

Verified end-to-end via `cargo test --workspace --target x86_64-unknown-linux-gnu` (including `audit.rs` `<= 280`-line & `100%` `--8<--` single-owner gates across all `src/*.rs`, `crates/**`, and `apps/**`), `wasm32` clippy, `trunk build`, and headless Google Chrome Vulkan WebGPU verification of `?scene=view_floor&data=off` and `#session=<base64>`.

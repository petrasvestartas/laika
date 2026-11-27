# Tutorial 12 · Zero-JS WebAssembly viewer, Trunk bundle and Chrome WebGPU

## Goal

Complete the root `laika_viewer` WebAssembly crate (`Cargo.toml`, `src/lib.rs`, `Trunk.toml`, `index.html`, and `ATTRIBUTION.md`) so the exact same `LaikaWorkbench` runs in the browser over WebGPU and deploys alongside `/laika/docs/` on GitHub Pages.

![Complete Laika Viewer showcase scene running across native desktop and browser WebGPU](../screenshots/tutorials/t12.png)

## How it works

In `src/lib.rs`, `#[wasm_bindgen(start)] pub fn run_web()` starts automatically as soon as Trunk's generated WebAssembly loader instantiates `laika_viewer_bg.wasm`—requiring **zero handwritten `<script>` tags or `.js` files** in `laika_viewer/`. `start_on_canvas` locates `<canvas id="canvas">`, populates `doc.demo_scene`, applies optional URL query parameters (`?style=arctic`, `?ortho=1`, `?cmd=solid.torus+0,0,300+240+50`), mounts `LaikaWorkbench` via `eframe::WebRunner`, marks `data-laika-ready="1"`, and exports `execute_command_json` and `ui_state_json` for automated browser WebGPU verification.

![eframe::WebRunner entry point, zero-JS Trunk HTML shell, and GitHub Pages CI/CD pipeline](../screenshots/tutorials/explain-12-web.png)

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md) through [Tutorial 11](tutorial-eleven-cli.md). Owns the **6 root files** completing `100%` workspace closure:

1. `Cargo.toml`
2. `src/lib.rs`
3. `Trunk.toml`
4. `index.html`
5. `AGENTS.md`
6. `ATTRIBUTION.md`

### Compilable checkpoint slice (`Stage 12` — complete workspace)

`Stage 12` is the finished `12`-member production workspace (`laika_viewer` + `9` layered crates + `2` native app binaries).

## Core code walkthrough

### Automatic `#[wasm_bindgen(start)]` WebGPU bootstrap (`src/lib.rs:30:76`)

```rust
--8<-- "laika_viewer/src/lib.rs:30:76"
```

If browser WebGPU adapter creation fails (for instance on an unflagged headless browser), `run_web` records the diagnostic string on `#canvas[data-laika-error]` instead of panicking; on success, `start_on_canvas` sets `data-laika-ready="1"` and stores the `WebRunner` in thread-local storage so `execute_command_json` can drive the live canvas.

## Build

### Step 1 · Root `Cargo.toml`

Finalize root `Cargo.toml` listing all `12` workspace members, `[workspace.lints]`, and `wasm32`-only `eframe`/`wasm-bindgen`/`web-sys` dependencies:

```toml
--8<-- "laika_viewer/Cargo.toml"
```

### Step 2 · `src/lib.rs`

Type `src/lib.rs` re-exporting `L0..L6` crates and mounting `LaikaWorkbench` on `#canvas` under `cfg(target_arch = "wasm32")`.

```rust
--8<-- "laika_viewer/src/lib.rs"
```

### Step 3 · `Trunk.toml` and zero-JS `index.html`

Type `Trunk.toml` and `index.html` (pure HTML + CSS + `data-trunk` asset directives, zero `<script>` blocks):

```toml
--8<-- "laika_viewer/Trunk.toml"
```

```html
--8<-- "laika_viewer/index.html"
```

### Step 4 · `AGENTS.md` and `ATTRIBUTION.md`

Keep the workspace rules and permissive asset attribution table beside `Cargo.toml`:

```markdown
--8<-- "laika_viewer/AGENTS.md"
```

```markdown
--8<-- "laika_viewer/ATTRIBUTION.md"
```

## Run and observe

Verify all 12 stages one-by-one, generate the tutorial gallery, and build the optimized WebAssembly bundle:

```sh
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- verify-stages
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- render-tutorials
trunk build --release
```

Serve `dist/` (`trunk serve` on `http://127.0.0.1:8770/`) and open Chrome with WebGPU enabled (`--enable-unsafe-webgpu --enable-features=Vulkan,DefaultANGLEVulkan,VulkanFromANGLE`) to orbit, pan, cursor-zoom, drag the 3D Gumball, and run `<area>.<thing>` commands identically in the browser and native desktop app.

## Predict and try

Open `http://127.0.0.1:8770/?style=arctic&ortho=1&cmd=solid.sphere+0,0,900+140` in a WebGPU browser and predict the initial scene state before the frame appears: `apply_url_params` switches `DisplayStyle` to `Arctic`, enables scale-matched `Orthographic` projection, and adds an analytical BRep sphere at `Z = 900 mm` above the canopy (`data-laika-objects="11"`).

## Question and answer

**How does `Laika Viewer` run identically as a native OS window, a headless CLI/MCP server, and a zero-JS WebAssembly web app from a single Rust workspace?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Trace the dependency boundary across `L0` (`model`), `L1` (`geometry`, `mesh`, `render`), `L3` (`doc`), `L4` (`io`), `L5` (`engine`), and `L6` (`ui-egui`, `mcp`).

    **The answer:** Keeping `L0..L5` 100% free of windowing and UI crates allows `laika-viewer-cli` and `laika-viewer-mcp` to execute every command and `wgpu` snapshot headlessly, while `L6` (`laika-viewer-ui-egui`) targets `eframe` + `egui_wgpu` abstractly—so native desktop (`eframe::run_native`) and browser WebAssembly (`eframe::WebRunner`) compile the exact same `LaikaWorkbench` struct without a single line of JavaScript glue.

## Validation

Verified end-to-end via `laika-viewer-cli verify-stages` (`12/12` stages passed `clippy -- -D warnings`, `cargo test`, and `wasm32-unknown-unknown`), `trunk build --release`, `DOCS_STRICT_LINKS=1` Vite documentation build in `laika_tests`, and headless Google Chrome Vulkan WebGPU execution (`#canvas[data-laika-ready="1"]`).

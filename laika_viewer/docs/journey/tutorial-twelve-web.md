# Tutorial 12 · Zero-JS WebAssembly viewer, standalone Trunk bundle and Chrome WebGPU

## Goal

Complete the root `laika_viewer` WebAssembly crate (`Cargo.toml`, `src/lib.rs`, `Trunk.toml`, `index.html`, `AGENTS.md`, and `ATTRIBUTION.md`) so the exact same `LaikaWorkbench` builds standalone via `trunk build` in any folder and runs in the browser over WebGPU!

![Two-bay continuous colonnade with perforated BRep plinths, double-curved NURBS bay vaults, and perimeter ellipse running identically on native desktop and browser WebGPU](../screenshots/tutorials/t12.png)

## How it works

In `src/lib.rs`, `#[wasm_bindgen(start)] pub fn run_web()` starts automatically as soon as Trunk's generated WebAssembly loader instantiates `laika_viewer_bg.wasm`—requiring **zero handwritten `<script>` tags, `.js` files, or external monorepo hooks** in `laika_viewer/`. `start_on_canvas` locates `<canvas id="canvas">`, populates `doc.demo_scene`, applies optional URL query parameters (`?style=arctic`, `?ortho=1`, `?cmd=solid.torus+0,0,300+240+50`), mounts `LaikaWorkbench` via `eframe::WebRunner`, marks `data-laika-ready="1"`, and exports `execute_command_json` and `ui_state_json` for automated Chrome WebGPU verification.

![eframe::WebRunner entry point, zero-JS Trunk HTML shell, and GitHub Pages CI/CD pipeline](../screenshots/tutorials/explain-12-web.png)

## Prerequisites and owned files

Requires [Tutorial 1](tutorial-one-model.md) through [Tutorial 11](tutorial-eleven-cli.md). Owns the **6 root files** completing `100%` workspace closure (`96` total files across Stages `01..=12`, every file `<= 280` lines):

1. `Cargo.toml`
2. `src/lib.rs`
3. `Trunk.toml`
4. `index.html`
5. `AGENTS.md`
6. `ATTRIBUTION.md`

### Append-only completion (`Stage 12` — full workspace)

Append the `wasm32` browser dependencies (`log`, `wasm-bindgen`, `wasm-bindgen-futures`, `web-sys`, `[target.'cfg(target_arch = "wasm32")'.dependencies]`, and `[profile.*]`) to root `Cargo.toml` (Step 1) and append `#[cfg(target_arch = "wasm32")] mod web_app` to `src/lib.rs` (Step 2).

## Core code walkthrough

### Automatic `#[wasm_bindgen(start)]` WebGPU bootstrap (`src/lib.rs:31:80`)

```rust
--8<-- "laika_viewer/src/lib.rs:31:80"
```

If browser WebGPU adapter creation fails (for instance on an unflagged headless browser), `run_web` records the diagnostic string on `#canvas[data-laika-error]` instead of panicking; on success, `start_on_canvas` sets `data-laika-ready="1"` and stores the `WebRunner` in thread-local storage so `execute_command_json` can drive the live canvas.

## Build

### Step 1 · `Cargo.toml`

- **What you're building:** Final `12`-member root workspace manifest with `[workspace.lints]`, shared `[workspace.dependencies]`, `wasm32`-only browser bindings, and `[profile.release]` (`lto = "thin"`, `codegen-units = 1`).
- **Key invariant:** `[profile.dev.package."*"] opt-level = 2` keeps debug builds fast enough for smooth `60 fps` `wgpu` + `laika_rs` NURBS/BRep tessellation during local development.
- **Watch out for:** Gate `wasm-bindgen`, `wasm-bindgen-futures`, and `web-sys` under `[target.'cfg(target_arch = "wasm32")'.dependencies]` so native builds stay lean.

```toml
--8<-- "laika_viewer/Cargo.toml"
```

### Step 2 · `src/lib.rs`

- **What you're building:** Root library re-exporting all `9` `L0..L6` crates plus `#[cfg(target_arch = "wasm32")] mod web_app` (`run_web`, `execute_command_json`, `ui_state_json`).
- **Key invariant:** `execute_command_json` borrows `LaikaWorkbench` through `eframe::WebRunner::app_mut`, allowing automated Chrome WebGPU tests (or browser devtools) to run any `<area>.<thing>` command against the live 3D canvas!
- **Watch out for:** Always surface WebGPU startup errors via `#canvas[data-laika-error]` rather than `.unwrap()`.

```rust
--8<-- "laika_viewer/src/lib.rs"
```

### Step 3 · `Trunk.toml`

- **What you're building:** Standalone, zero-hook Trunk `0.21.14` bundler configuration (`public_url = "./"`, `no_sri = true`).
- **Key invariant:** Zero external Node.js hooks or monorepo relative paths—`trunk build` and `trunk serve` succeed out-of-the-box in any standalone folder (verified automatically inside `target/stage-verify/12-web-complete`)!
- **Watch out for:** `public_url = "./"` makes `dist/` portable across both `http://127.0.0.1:8770/` and GitHub Pages subpath `https://petrasvestartas.github.io/laika/`.

```toml
--8<-- "laika_viewer/Trunk.toml"
```

### Step 4 · `index.html`

- **What you're building:** Self-contained zero-JavaScript HTML5 shell mounting full-viewport `#canvas`, compiling the `laika_viewer` Rust `cdylib` via `data-trunk rel="rust"`, and providing a crisp `#111111` bottom-right `#viewer-docs` corner triangle to `./docs/`.
- **Key invariant:** Zero `copy-dir` assumptions on external folders and zero `.js`/`.ts` scripts (`AGENTS.md`).
- **Watch out for:** Set `width: 100vw; height: 100vh; overflow: hidden;` on `html, body, #canvas` so browser scrollbars never clip the `egui` status dock.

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

- **What you're building:** License attribution record for bundled permissive assets (`NotoSans-Regular.ttf` under SIL OFL 1.1).
- **Key invariant:** Every font, icon, or sample mesh shipped in `assets/` must carry an explicit permissive license entry.
- **Watch out for:** Never bundle CC-BY-NC or unattributed third-party assets.

```markdown
--8<-- "laika_viewer/ATTRIBUTION.md"
```

## Run and observe

Verify all `12` stages end-to-end (including the isolated standalone `trunk build`), regenerate all `24` tutorial figures, and build the release WebAssembly bundle:

```sh
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- verify-stages
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- render-tutorials
trunk build --release
```

Serve `dist/` (`trunk serve --port 8770`) and open Google Chrome with WebGPU enabled (`google-chrome --enable-unsafe-webgpu --enable-features=Vulkan,DefaultANGLEVulkan,VulkanFromANGLE http://127.0.0.1:8770/`) to orbit, pan, cursor-zoom, drag the 3D Gumball, slice section planes, and run `<area>.<thing>` commands identically in the browser and native desktop app!

## Predict and try

Open `http://127.0.0.1:8770/?cmd=arctic&ortho=1&cmd=solid.block_with_hole+0,0,920+220+220+60+65` in Chrome WebGPU and predict the DOM attributes on `#canvas` once `start_on_canvas` finishes:

- `apply_url_params` executes `arctic` (toggling GTAO + ground contact shadows ON over the finite Rhino3D `CPlane` grid), enables scale-matched `Orthographic` projection, and places `solid.block_with_hole` above the vault canopy.
- Inspect `#canvas` in Chrome DevTools Elements: `data-laika-ready="1"` and `data-laika-objects="11"` (`10` showcase pavilion objects + `1` perforated BRep block)!

## Question and answer

**How does `Laika Viewer` run identically as a native OS window, a headless CLI/MCP server, and a zero-JS WebAssembly web app from a single Rust workspace?**

??? tip "Think first — click to reveal how to work it out and the answer"
    **How to work it out:** Trace the dependency boundary across `L0` (`model`), `L1` (`geometry`, `mesh`, `render`), `L3` (`doc`), `L4` (`io`), `L5` (`engine`), and `L6` (`ui-egui`, `mcp`).

    **The answer:** Keeping `L0..L5` `100%` free of windowing and UI crates allows `laika-viewer-cli` and `laika-viewer-mcp` to execute every command and `wgpu` snapshot headlessly, while `L6` (`laika-viewer-ui-egui`) targets `eframe` + `egui_wgpu` abstractly—so native desktop (`eframe::run_native`) and browser WebAssembly (`eframe::WebRunner`) compile the exact same `LaikaWorkbench` struct without a single line of JavaScript glue.

## Validation

Verified end-to-end via `laika-viewer-cli verify-stages` (`<= 280`-line retypeability cap, `100%` `--8<--` ownership across `96` files, monotonic stage manifests, and `12/12` stages passing `clippy -- -D warnings`, `cargo test`, `wasm32-unknown-unknown`, and standalone `trunk build`), `trunk build --release`, Vite documentation build in `laika_tests`, and headless Google Chrome Vulkan WebGPU execution (`#canvas[data-laika-ready="1"]`).

# Laika Viewer

Pure-Rust 3D CAD, presentation, CLI, and MCP viewer for the Laika geometry kernel (`laika_rs`, `laika_cpp`, `laika_py`, `laika_proto`, `laika_data`), built on `wgpu` 29 and `egui`/`eframe` 0.34 following the Craft layered architecture (`L0`–`L6` + `apps`).

- **[12-Stage Tutorials](docs/README.md)**: retype and compile the complete viewer stage-by-stage (`Stage 01` → `Stage 12`).
- **[Architecture](ARCHITECTURE.md)**: crate layer boundaries and rendering/command invariants.

## Run Locally (Native Desktop, CLI & MCP)

```sh
# Launch native desktop window on wgpu (boots showcase CAD scene or opens argv[1])
cargo run -p laika-viewer --target x86_64-unknown-linux-gnu

# Execute dotted engine commands headlessly and render a 1280x720 PNG
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- exec \
  --cmd "doc.demo_scene" \
  --cmd "view.display_mode style=arctic" \
  --save target/demo.laika \
  --render target/demo.png

# Run pure-Rust MCP JSON-RPC 2.0 server over stdio
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- mcp

# Compile, clippy-check, test, and wasm32-verify all 12 tutorial stages one-by-one
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- verify-stages
```

## Run in the Browser (WebAssembly + WebGPU)

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --version 0.21.14 --locked
trunk serve
```

Open <http://127.0.0.1:8770/> in a WebGPU browser (Chrome, Edge, Firefox Nightly, or Safari 18+; on Linux Chrome pass `--enable-unsafe-webgpu --enable-features=Vulkan,DefaultANGLEVulkan,VulkanFromANGLE`).

## Controls & Dotted Commands

| Input | Action |
| --- | --- |
| Left click / Shift + Left click | Select object / toggle multi-selection |
| Left drag on Gumball arrow | Constrained axis translation (single undo step) |
| Right drag (or Alt + Left drag) | Turntable orbit (`Z` up) |
| Middle drag (or Shift + Right drag) | Screen-plane pan |
| Scroll wheel | Cursor-pinned zoom |
| `F` / `Delete` / `Ctrl+Z` / `Ctrl+Y` | Fit bounds / Delete selection / Undo / Redo |

Example dotted commands in the bottom **Command Dock**, CLI `--cmd`, or MCP `tools/call`:
`solid.box 0,0,0 180 240 600`, `solid.torus 0,0,300 220 45`, `curve.circle 0,0,0 500`, `surface.extrude direction=0,0,400`, `element.box 0,0,0 420 100 140`, `view.display_mode style=arctic`, `view.section_plane enabled=true z_mm=360`, `measure.volume`, `doc.undo`.

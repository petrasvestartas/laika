# Build a viewer you can explain

Build the complete production **Laika Viewer** from `L0` pure model types to native desktop, CLI/MCP, and WebAssembly/WebGPU across the [12 layered Craft tutorials](journey/active.md) in dependency order (`L0` → `L1` → `L3` → `L4` → `L5` → `L6` → `apps`).

Every tutorial compiles as a standalone workspace checkpoint (`laika-viewer-cli verify-stages`, Stages `01` through `12`), includes 100% of its live Rust/WGSL/HTML/TOML files directly via `--8<--`, and enforces zero `unwrap`, `expect`, `panic!`, or `unsafe` in non-test code.

Historical reconstruction remains available with its archived lessons and fixtures under `docs/archived/` and `docs/lessons/`.

Start with [Tutorial 1: Layered workspace, units, IDs and theme tokens](journey/tutorial-one-model.md). Use [Foundations](foundations.md) when a Rust or WebGPU concept needs extra practice, [References](references.md) for pinned crates and primary papers, and [Maintaining](maintaining.md) for the exact build and verification commands.

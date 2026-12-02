# Build Performance Guide

Reference for diagnosing and fixing slow builds in this multi-language geometry kernel and viewer workspace.

## Bottleneck Rankings (worst first)

| # | Bottleneck | Area | Time Cost | File |
|---|-----------|------|-----------|------|
| 1 | `laika_rs` `--release` (`codegen-units=1`, thin LTO) | Rust kernel | 30-120s per build | `bash/test_rust.sh`, `laika_rs/Cargo.toml` |
| 2 | C++ protobuf built from source (`FetchContent` + abseil) | C++ kernel | 2-5 min first build | `laika_cpp/CMakeLists.txt` |
| 3 | Monolithic `laika_rs` crate (~96 modules) | Rust kernel | Recompiles together on change | `laika_rs/src/lib.rs` |
| 4 | Unshared `target/` directories across stage/worktree runs | Viewer | Multi-GB rebuilds | Always share `CARGO_TARGET_DIR` |
| 5 | C++ files excluded from unity build | C++ kernel | Slower incremental for excluded files | `laika_cpp/CMakeLists.txt` |
| 6 | Missing `sccache`/`ccache` | C++/Rust | Cold recompiles | Auto-detected in `laika_cpp/CMakeLists.txt` |
| 7 | JSON consolidation into `laika_tests/public/testData.js` | All kernels | 1-3s overhead | `bash/lib/consolidate.sh` |

## What IS Already Cached (does NOT rebuild)

- **Laika Viewer (`laika_viewer/`):** Split into a 12-crate layered workspace (`L0..L6` + `apps`) with `[profile.dev.package."*"] opt-level = 2`, and `laika-viewer-cli verify-stages` reuses one shared `CARGO_TARGET_DIR`.
- **C++ protobuf & CMake configure:** Cached after first `cmake -S . -B build` (skipped if `build/` exists; pass `--clean` to force).
- **Python proto:** Conditional on `.proto` timestamps vs `*_pb2.py` timestamps.
- **Rust protoc binary:** Cached in `target/*/build/*/out/protoc/`.
- **Python venv:** Cached in `uvlaika/`, `--fast` skips `pip install`.
- **C++ unity build:** Stable files batched into ~6 compilation units.

## Quick Wins

1. **Single-language & single-class iteration:** Develop in Python first (`./bash/quicktest.sh <class> --py` runs in ~1 s), then port to Rust and C++.
2. **Targeted viewer crate checks:** When editing a single viewer layer, test that crate directly (`cargo test -p laika-viewer-engine --target x86_64-unknown-linux-gnu`) before running full `cargo xtest` or `verify-stages`.
3. **Shared `CARGO_TARGET_DIR`:** Keep one build cache per toolchain; never create per-checkpoint `target/` copies. When working in the shared superproject, wrap builds with `python -B <workspace>/bash/workspace_storage.py run -- ...`.
4. **Install `sccache`:** `laika_cpp/CMakeLists.txt` automatically uses `sccache` or `ccache` when present on `PATH`.

## Medium-Term Kernel Improvements

- **`laika_rs` workspace split:** Separating core primitives (`laika_core`: `point`, `vector`, `plane`, `line`, `tolerance`), shapes (`laika_shapes`: `mesh`, `nurbs*`, `brep`), and algorithms (`laika_algorithms`: `intersection`, `closest`, `spatial_*`) would allow parallel crate codegen just like `laika_viewer/crates/*`.
- **Pre-built C++ protobuf:** Supplying a cached pre-built protobuf prefix avoids the 2–5 minute first-time `FetchContent` compile.

## Iteration Cheat Sheet

| Scenario | Command | Approx Time |
|----------|---------|-------------|
| Single Python class | `./bash/quicktest.sh point --py` | ~1s |
| All Python (fast) | `./bash/minitest.sh --py --fast --no-web` | ~5s |
| Single viewer crate test | `cd laika_viewer && cargo test -p laika-viewer-engine --target x86_64-unknown-linux-gnu` | ~2-5s |
| Offline MCP + Stage/Course tests | `PYTHONPATH=laika_mcp/src python3 -m unittest discover -s laika_mcp/tests` | ~1-3s |
| C++ incremental (1 file changed) | `./bash/minitest.sh --cpp --no-web` | ~5-15s |
| Viewer workspace (`cargo xtest` + `wasm32`) | `cd laika_viewer && cargo xtest && cargo check --workspace` | ~10-25s |
| Rust kernel incremental | `./bash/minitest.sh --rust --no-web` | 30-90s |
| Full 13-stage isolated verification | `cargo run --manifest-path laika_viewer/Cargo.toml --target x86_64-unknown-linux-gnu -p laika-viewer-cli -- verify-stages` | ~1-3 min |

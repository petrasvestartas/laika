---
name: build
description: Build and test command reference - minitest.sh, quicktest.sh, laika_viewer (cargo xtest, verify-stages, trunk serve), laika_mcp, and manual cmake/cargo/uv builds - plus performance.md. Use when unsure how to run tests or when a build is slow.
argument-hint: [class]
---

Build and test commands reference.

## Quick kernel test (single language)
```bash
./bash/minitest.sh --py --no-web      # Python only (fastest)
./bash/minitest.sh --rust --no-web    # Rust only
./bash/minitest.sh --cpp --no-web     # C++ only
./bash/minitest.sh --fast --py        # Skip dependency installs
```

## Quick single-class kernel test
```bash
./bash/quicktest.sh $ARGUMENTS             # All languages
./bash/quicktest.sh $ARGUMENTS --py        # Python only
./bash/quicktest.sh $ARGUMENTS --rust      # Rust only
./bash/quicktest.sh $ARGUMENTS --cpp       # C++ only
```

## Full kernel build + Vue viewer
```bash
./bash/minitest.sh                    # All kernel tests + Vue viewer at localhost:8769
./bash/minitest.sh --no-web           # Skip Vue viewer
./bash/minitest.sh --kill             # Stop dev server
```

## Laika Viewer (`laika_viewer/`) & FastMCP (`laika_mcp/`)
Note: `laika_viewer/.cargo/config.toml` sets `target = "wasm32-unknown-unknown"` by default, so native Cargo builds/tests pass `--target <host>` (aliased as `cargo xtest` on `x86_64-unknown-linux-gnu`):
```bash
cd laika_viewer
cargo xtest                                                        # All L0..L6 + app unit/integration tests
cargo check --workspace                                            # WebAssembly (wasm32-unknown-unknown) check
cargo run -p laika-viewer --target x86_64-unknown-linux-gnu        # Native desktop CAD window
cargo run -p laika-viewer-cli --target x86_64-unknown-linux-gnu -- verify-stages
trunk serve                                                        # Browser WebGPU app at http://127.0.0.1:8770

cd ..
PYTHONPATH=laika_mcp/src python3 -m unittest discover -s laika_mcp/tests -v
```

## Manual kernel builds
- C++: `cd laika_cpp && cmake -B build && cmake --build build --config Release`
- Rust: `cd laika_rs && cargo build --release && cargo test`
- Python: `source uvlaika/bin/activate && cd laika_py && uv pip install -e . && pytest -v`

See `performance.md` next to this file for build bottleneck diagnostics.

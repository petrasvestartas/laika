# CLAUDE.md

Multi-language geometry kernel (Python, C++, Rust) with shared protobuf schemas, pure-Rust 3D CAD/Stage/MCP viewer (`laika_viewer`), Python `FastMCP` server (`laika_mcp`), and Vue test/course viewer (`laika_tests`).

## Style
- Least verbose, no print messages, no excessive comments
- C++ is ground truth — port to Rust and Python with identical APIs, variable names, test logic, line counts

## Structure
```
laika_cpp/      # C++ kernel (submodule)
laika_py/       # Python kernel (submodule)
laika_rs/       # Rust kernel (submodule)
laika_proto/    # Protobuf schemas (submodule)
laika_data/     # Shared geometry datasets (submodule)
laika_viewer/   # Pure-Rust 3D CAD, Stage & MCP viewer (L0..L6 + apps + WASM)
laika_mcp/      # Python FastMCP & stdlib JSON-RPC 2.0 server/client for Laika Viewer
laika_tests/    # Vue 3 minitest & 13-stage course viewer
```

## Build & Test
```bash
./bash/minitest.sh --py --no-web      # Python kernel only (fastest)
./bash/minitest.sh --rust --no-web    # Rust kernel only
./bash/minitest.sh --cpp --no-web     # C++ kernel only
./bash/minitest.sh                    # All kernels + Vue viewer at localhost:8769
./bash/quicktest.sh <class> --py      # Single kernel class test
./bash/git_push.sh "message"          # Push all submodules

# Laika Viewer & MCP
cd laika_viewer && cargo xtest        # Workspace tests (native host target)
cargo run --manifest-path laika_viewer/Cargo.toml --target x86_64-unknown-linux-gnu -p laika-viewer-cli -- verify-stages
PYTHONPATH=laika_mcp/src python3 -m unittest discover -s laika_mcp/tests -v
```
Kernel dev order: Python → Rust → C++. `/build` has the full reference.

## Git
- NEVER add Claude/AI as git contributor, author, or co-author
- The daily kernel-audit action (05:00 Europe/Zurich) opens ONE review-ready PR per kernel
  submodule and merges nothing — you approve and merge, then bump the parent pointers.
  At session start and after merging an audit PR: `git pull` in the parent and `git submodule update --remote`
  (or pull inside `laika_cpp`/`laika_py`/`laika_rs`) before editing kernel code.
- After EVERY push (parent or submodule): watch ALL workflows that push triggered to
  completion — parent `Laika mini tests` included — `gh run list`/`gh run watch`; a push is
  not done until its runs are green. Never split a parent CI-config change and the submodule
  pointer bump it depends on into two commits (the intermediate commit is a guaranteed-red run).
- A submodule pointer bump triggers `viewer-check` (compiles `laika_viewer` on `wasm32` + native
  and runs `cargo xtest`, gating the Pages deploy) — watch it too.
- Check CI: `gh run list --limit 5`, failures: `gh run view <id> --log-failed`
- CI: macOS-15 (ARM64), manylinux_2_28 (Linux), chmod +x bash scripts in CI

## Minitest Rules (essentials)
- Tests identical across all 3 languages (names, logic, line count)
- One test per API method; constructor test groups: ctor, [], ==, !=, str, repr
- JSON fields alphabetically ordered across all languages
- Every class needs: `file_json_dump`/`file_json_load` + `pb_dump`/`pb_load` (`to_proto`/`from_proto`) tests
- Operators go inside `Constructor` test, not separate tests
- Method order: constructors → accessors → mutators (`*_self`) → operators → utilities → serialization → `str`/`repr`
- `/test-rules` has the full import patterns and conventions

## Adding or renaming a class
Each list below is explicit; a class missing from one silently runs no tests or fails CI.
- C++: production `src/*.cpp` is globbed, but every `src/<name>_test.cpp` goes in `MINITEST_SOURCES` (`laika_cpp/CMakeLists.txt`).
- Python: export the class from `laika_py/src/laika_py/__init__.py`.
- Rust: `pub mod <name>;` and `pub mod <name>_test;` in `laika_rs/src/lib.rs`; each test in BOTH its `REGISTER_MINI_TEST!` and `get_all_tests()` in `laika_rs/src/mini_test.rs`.
- `bash/lib/common.sh` `CLASS_NAMES`; delete a renamed class's stale `laika_tests/laika_*/<old>_test.json` test results.

## Code Style
- Python: 3.12 is the floor, matching wood_nano (nanobind 3, abi3). Style stays modern — `X | None`, builtin generics (`list[str]`), never `typing.Union/Optional/List`. `from __future__ import annotations` still heads EVERY module (it neutralizes the house `str` property shadowing builtins in class-body annotations). protobuf 7.x (`protobuf>=7.35.1,<8`, 7.36.2 current) + grpcio-tools 1.84.0, whose protoc 35.1 stamps 7.35.1 into the `*_pb2.py` (the runtime must be at least the gencode version). One import per line. `TOLERANCE`/`PI` from `.tolerance` at top of file. Geometry imports inside test functions. Use flat imports: `from laika_py import Line` not `from laika_py.line import Line`. Exception: `from laika_py.intersection import line_line`.
- C++: never `#include "tolerance.h"` in production code. Use `std::cout << point` not manual coords.
- Rust: `use crate::tolerance::{TOLERANCE, PI};` at top in `laika_rs`. Geometry imports inside `MINI_TEST!` blocks. Inside `laika_viewer/`, `[workspace.lints]` denies `unsafe_code`, `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, and `unreachable` in non-test code.

## Skills (`.claude/skills/<name>/SKILL.md`, mirrored in `.agents/skills/<name>/SKILL.md`)
- `/laika_viewer`, `/laika_viewer_stages`, `/laika_viewer_extend`, `/laika_viewer_mcp` — end-user `Viewer` Rust/CLI/WASM API & 18 command namespaces (`114` commands), the 13 cumulative `L0..L6` stages, extending commands/formats/passes/UI/Stage macros, and MCP (`laika-viewer-cli mcp` + `laika_mcp` `FastMCP`)
- `/laika_viewer_math <request>` — make or change a Stage deck (YAML math slides in `laika_viewer/examples/stage/`);
  its parts: `/laika_viewer_math_scene`, `/laika_viewer_math_steps`, `/laika_viewer_math_motion`, `/laika_viewer_math_publish`
- `/new-class <name>`, `/port <class>`, `/sync <class>` — add, port, audit a geometry class (`templates` under `new-class/`)
- `/build [class]`, `/ci`, `/test-rules`, `/recipe <desc>`, `/publish <what>` (asks first; R2 keeps no history)
- `/step-format`, `/docstrings`, `/highlighting` — reference skills
- Agent `laika-reviewer` (`.claude/agents/laika-reviewer.md`) — kernel parity, tests and house style review/fix
- Path-scoped rules in `.claude/rules/` (viewer lesson rules load only when `laika_viewer/` is touched)

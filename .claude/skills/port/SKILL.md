---
name: port
description: Port a class from Python/C++ to Rust and/or C++ under the parity rules (same names, p[0] access, explicit loops, matched line count). Use when asked to port, translate or mirror a Laika kernel class into another language.
argument-hint: <class> [--rust|--cpp]
---

Port a class implementation across the Laika kernels (`laika_cpp`, `laika_py`, `laika_rs`).

Usage: `/port <class> [--rust|--cpp]` (default: both targets)

## Read first
- `laika_cpp/src/$ARGUMENTS.h` + `laika_cpp/src/$ARGUMENTS.cpp` + `laika_cpp/src/$ARGUMENTS_test.cpp` (when C++ is ground truth)
- `laika_py/src/laika_py/$ARGUMENTS.py` + `laika_py/src/laika_py/$ARGUMENTS_test.py`
- Existing target files if present (partial port detection)
- `../new-class/basic/` and `../new-class/visual/` templates for target language patterns

## Porting rules (enforced)
- Variable names, method names, test names: identical across languages (space-separated Title Case test names)
- Coordinate access: ONLY `p[0]`, `p[1]`, `p[2]` — NEVER `p.x`, `p.y`, `p.z`
- Tests: explicit `for` loops only — no iterators, no `map`/`collect`, no comprehensions
- Tests: inline counts — never bind temporary count variables solely for one assertion
- JSON fields: alphabetically ordered
- Line count: match source density — no extra comments, no verbosity
- Imports: one symbol per line; Rust geometry `use` inside `MINI_TEST!` block; Python `from __future__ import annotations` at top and geometry imports inside test functions; C++ `#include` at top (never `#include "tolerance.h"` in production code)

## Rust output files
- `laika_rs/src/$ARGUMENTS.rs`
- `laika_rs/src/$ARGUMENTS_test.rs`
- Register: `pub mod $ARGUMENTS; pub mod $ARGUMENTS_test;` in `laika_rs/src/lib.rs`, plus `REGISTER_MINI_TEST!` and `get_all_tests()` in `laika_rs/src/mini_test.rs`

## C++ output files
- `laika_cpp/src/$ARGUMENTS.h` + `laika_cpp/src/$ARGUMENTS.cpp`
- `laika_cpp/src/$ARGUMENTS_test.cpp`
- Register: add `src/$ARGUMENTS_test.cpp` to `MINITEST_SOURCES` in `laika_cpp/CMakeLists.txt`

## Shell registration
- Ensure `"$ARGUMENTS"` is in `CLASS_NAMES` (and removed from `NOT_IMPLEMENTED_<lang>`) in `bash/lib/common.sh`

## Verify
```bash
./bash/quicktest.sh $ARGUMENTS --py
./bash/quicktest.sh $ARGUMENTS --rust
./bash/quicktest.sh $ARGUMENTS --cpp
```

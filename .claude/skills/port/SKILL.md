---
name: port
description: Port a class from Python to Rust and/or C++ under the parity rules (same names, p[0] access, explicit loops, matched line count). Use when asked to port, translate or mirror a session class into another language.
argument-hint: <class> [--rust|--cpp]
---

Port a class implementation from Python to Rust and/or C++.

Usage: /port <class> [--rust|--cpp]  (default: both targets)

## Read first
- `laika_py/src/laika_py/$ARGUMENTS.py`
- `laika_py/src/laika_py/$ARGUMENTS_minitest.py`
- Existing Rust/C++ files if present (partial port detection)
- `../new-class/basic/` and `../new-class/visual/` templates for target language patterns

## Porting rules (enforced)
- Variable names, method names, test names: identical to Python
- Coordinate access: ONLY p[0], p[1], p[2] — NEVER p.x, p.y, p.z
- Tests: explicit for loops only — no iterators, no map/collect, no comprehensions
- Tests: inline counts — never `let nv = mesh.number_of_vertices(); ... nv`
- JSON fields: alphabetically ordered
- Line count: match Python density — no extra comments, no verbosity
- Imports: Rust `use` inside MINI_TEST block; C++ `#include` at top of file

## Rust output files
- `laika_rs/src/$ARGUMENTS.rs`
- `laika_rs/src/$ARGUMENTS_minitest.rs`
- Register: `pub mod $ARGUMENTS; pub mod $ARGUMENTS_minitest;` in `laika_rs/src/lib.rs`

## C++ output files
- `laika_cpp/src/$ARGUMENTS.h` + `laika_cpp/src/$ARGUMENTS.cpp`
- `laika_cpp/src/$ARGUMENTS_minitest.cpp`
- Register: add `src/$ARGUMENTS_minitest.cpp` to MINITEST_SOURCES in `laika_cpp/CMakeLists.txt`

## Verify
```bash
./bash/quicktest.sh $ARGUMENTS --rust   # Rust
./bash/quicktest.sh $ARGUMENTS --cpp    # C++
```

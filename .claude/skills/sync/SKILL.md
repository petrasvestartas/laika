---
name: sync
description: Audit cross-language parity for one class - read its six files and report every divergence in methods, test names, variable names, coordinate access, imports and line count. Use when asked whether a class is in sync, or before finishing a port.
argument-hint: <class>
---

Audit cross-language parity for class `$ARGUMENTS`. Read all 6 files and report every divergence.

## Files to read
- `laika_py/src/laika_py/$ARGUMENTS.py`
- `laika_py/src/laika_py/$ARGUMENTS_test.py`
- `laika_rs/src/$ARGUMENTS.rs`
- `laika_rs/src/$ARGUMENTS_test.rs`
- `laika_cpp/src/$ARGUMENTS.h` + `laika_cpp/src/$ARGUMENTS.cpp`
- `laika_cpp/src/$ARGUMENTS_test.cpp`

## Check for divergences
- Registration missing in `laika_cpp/CMakeLists.txt` (`MINITEST_SOURCES`), `laika_py/src/laika_py/__init__.py`, `laika_rs/src/lib.rs`, `laika_rs/src/mini_test.rs` (`get_all_tests()`), or `bash/lib/common.sh` (`CLASS_NAMES`)
- Methods present in one language but missing in another
- Test names that differ across languages or use underscores/CamelCase instead of space-separated Title Case
- Test count mismatch (must be identical across all 3 languages)
- Variable names that differ between languages
- Coordinate access violations: `p.x`/`p.y`/`p.z` instead of `p[0]`/`p[1]`/`p[2]`
- Test loops using iterators/comprehensions instead of explicit `for`
- JSON fields not alphabetically ordered
- Multi-symbol imports on one line or geometry imports in wrong scope (Rust: inside `MINI_TEST!`; Python: inside test functions, `from __future__ import annotations` at top)
- Line count divergence > 10% (may indicate missing logic)

## Output format
Report as a compact list grouped by category. For each issue: `file:line` + concise description.
If all three languages are in sync, state so explicitly.

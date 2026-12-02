---
name: new-class
description: Create a new geometry class in all three kernels (C++, Python, Rust) with identical API and minitests. Use when adding a class, when asked to "add X to laika", or when a class exists in one language but not the others. Carries the basic/visual templates under basic/ and visual/.
argument-hint: <classname>
---

Create a new geometry class in all 3 languages (C++, Python, Rust) with full minitest coverage.

## Implementation files
- `laika_cpp/src/$ARGUMENTS.h` + `laika_cpp/src/$ARGUMENTS.cpp`
- `laika_py/src/laika_py/$ARGUMENTS.py` (`from __future__ import annotations` at top)
- `laika_rs/src/$ARGUMENTS.rs`

## Minitest files
- `laika_cpp/src/$ARGUMENTS_test.cpp` (`MINI_TEST`, `MINI_CHECK`)
- `laika_py/src/laika_py/$ARGUMENTS_test.py` (`@MINI_TEST`, `MINI_CHECK`)
- `laika_rs/src/$ARGUMENTS_test.rs` (`MINI_TEST!`, `MINI_CHECK!`, `REGISTER_MINI_TEST!`)

## Register (every list is explicit)
- C++: add `src/$ARGUMENTS_test.cpp` to `MINITEST_SOURCES` in `laika_cpp/CMakeLists.txt`
- Python: export `ClassName` from `laika_py/src/laika_py/__init__.py`
- Rust: add `pub mod $ARGUMENTS;` and `pub mod $ARGUMENTS_test;` in `laika_rs/src/lib.rs`, AND register every test in BOTH `REGISTER_MINI_TEST!` and `get_all_tests()` in `laika_rs/src/mini_test.rs`
- Shell: add `"$ARGUMENTS"` (alphabetically) to `CLASS_NAMES` in `bash/lib/common.sh`

## Required API (all classes)
Constructor(s), lazy `guid` / `name` fields, `duplicate()`, `[]`, `==`, `!=`, `str`/`repr`, `jsondump`/`jsonload`, `file_json_dump`/`file_json_load` (`file_json_dumps`/`file_json_loads`), `to_proto`/`from_proto`, `pb_dump`/`pb_load` (`pb_dumps`/`pb_loads`).

## Visual classes also need
`width`, `Color` field, `is_visible` (`true`), `is_locked` (`false`), and `transform(xform)` / `transformed(xform)` (note: `Session` owns placement `xforms` centrally; individual geometry types do not store an `xform` member).

## Arithmetic classes also need
`+=`, `-=`, `*=`, `/=`, `+`, `-`, `*`, `/` (tested inside `Constructor`).

## Test structure
- `Constructor` test groups: default ctor, overloads, `[]`, `==`, `!=`, operators, `duplicate()`, `str()`, `repr()`
- One test per API method; space-separated Title Case names (`"Json Roundtrip"`, `"Protobuf Roundtrip"`)
- Tests identical across all 3 languages (names, logic, line count); JSON fields alphabetically ordered

## Reference
Templates live in `basic/` and `visual/` (`README.md`, `cpp.md`, `py.md`, `rust.md`).

Verify: run `./bash/minitest.sh --no-web` — all tests must pass in all 3 languages.

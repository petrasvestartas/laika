# New Basic Class

Use this for classes WITHOUT visual display properties (`Color`, `Xform`, `Tolerance`, `NurbsKnot`).

## Files to Create

| Language | Files |
|----------|-------|
| C++ | `laika_cpp/src/name.h`, `laika_cpp/src/name.cpp`, `laika_cpp/src/name_test.cpp` |
| Python | `laika_py/src/laika_py/name.py`, `laika_py/src/laika_py/name_test.py` |
| Rust | `laika_rs/src/name.rs`, `laika_rs/src/name_test.rs` |

## Required Methods

- Constructor(s), `is_valid()`, `duplicate()` / copy
- `operator[]`, `==`, `!=`, `str()`, `repr()`
- `jsondump` / `jsonload`, `file_json_dump` / `file_json_load`, `file_json_dumps` / `file_json_loads`
- `to_proto` / `from_proto`, `pb_dump` / `pb_load`, `pb_dumps` / `pb_loads`

## Templates

- `cpp.md`, `py.md`, `rust.md`

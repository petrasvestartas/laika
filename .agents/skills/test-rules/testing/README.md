# Testing

## Standard Test Groups

| Test | Content |
|------|---------|
| `Constructor` | Default/param constructors, `[]`, `str`, `repr`, `==`, `!=`, arithmetic, `duplicate()` |
| `Transformation` | `transform(xform)`, `transformed(xform)` (visual classes) |
| `Json Roundtrip` | `file_json_dump` / `file_json_load` & `file_json_dumps` / `file_json_loads` |
| `Protobuf Roundtrip` | `pb_dump` / `pb_load`, `pb_dumps` / `pb_loads`, `to_proto` / `from_proto` |

## Multi-Language Alignment

- All three test files (`laika_cpp/src/<name>_test.cpp`, `laika_py/src/laika_py/<name>_test.py`, `laika_rs/src/<name>_test.rs`) must implement the exact same tests in the order of the C++ header.
- Write collection elements one per line:
```cpp
Polyline pl({
    Point(0.0, 0.0, 0.0),
    Point(1.0, 0.0, 0.0),
    Point(1.0, 1.0, 0.0),
    Point(0.0, 1.0, 0.0),
});
```

## Naming

- Test names use space-separated Title Case (`MINI_TEST("Quaternion", "Normalized")`, `"Hull 2d Circle"`, `"Json Roundtrip"`). Never use underscores or CamelCase in test names.

## Import Style

Never import multiple symbols on one line. Each import goes on its own line:

```python
from laika_py import ConvexHull
from laika_py import Point
```

```rust
use crate::ConvexHull;
use crate::Point;
```

## Output

Tests write JSON to `laika_tests/laika_{cpp,py,rs}/<classname>_test.json` (consolidated into `laika_tests/public/testData.js`).

## Language Templates

- `cpp.md` - C++ minitest
- `py.md` - Python minitest
- `rust.md` - Rust minitest

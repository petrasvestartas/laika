---
name: test-rules
description: Full minitest conventions - identical test names/logic/line counts across C++, Python and Rust, import placement, constructor test contents, JSON field order - with per-language templates under testing/. Use when writing or reviewing any *_test file.
---

Full minitest rules, conventions, and language-specific templates for the Laika geometry kernels (`laika_cpp`, `laika_py`, `laika_rs`).

## Core Rules

1. Identical test names across all 3 languages (C++, Python, Rust)
2. Space-separated Title Case test names (`"Constructor"`, `"Json Roundtrip"`, `"Protobuf Roundtrip"`) — never underscores or CamelCase
3. Same variable names, assertion order, and similar line count
4. One test per API method; operators go inside `"Constructor"`, not separate tests
5. Method order: constructors -> accessors -> mutators (`*_self`) -> operators -> utilities -> serialization -> `str`/`repr`
6. JSON fields alphabetically ordered across all languages
7. Every class needs: `file_json_dump`/`file_json_load` (`file_json_dumps`/`file_json_loads`) + `pb_dump`/`pb_load` (`pb_dumps`/`pb_loads`, `to_proto`/`from_proto`) tests
8. Collections: each element on its own line
9. Test output writes `laika_tests/laika_{cpp,py,rs}/<classname>_test.json`, consolidated into `laika_tests/public/testData.js`

## Constructor Test Must Include

- Default constructor + parameterized constructor
- Index operator `[]`
- String representation (`str`, `repr`)
- Equality operators (`==`, `!=`)
- In-place operators (`+=`, `-=`, `*=`, `/=`) and copy operators (`+`, `-`, `*`, `/`) when applicable
- `duplicate()` / copy with distinct GUID check

## Test File Imports (One Import Per Line)

### Python (top of file)
```python
from __future__ import annotations

import math

from .mini_test import MINI_CHECK
from .mini_test import MINI_TEST
from .mini_test import run_all
from .tolerance import PI
from .tolerance import TOLERANCE
```
Geometry imports go INSIDE each test function using flat imports:
`from laika_py import ClassName` (never `from laika_py.classname import ClassName`).

### C++ (top of file)
```cpp
#include "mini_test.h"
#include "classname.h"
#include "tolerance.h"
using namespace laika_cpp::mini_test;
```
Never `#include "tolerance.h"` in production code (minitest files only).
Use `std::cout << point` rather than manual coordinate formatting.

### Rust (top of file)
```rust
use crate::mini_test::TestResult;
use crate::tolerance::PI;
use crate::tolerance::TOLERANCE;
use crate::MINI_CHECK;
use crate::MINI_TEST;
use crate::REGISTER_MINI_TEST;
```
Geometry imports go inside `MINI_TEST!` blocks (one `use` per line): `use crate::ClassName;`.

## C++ Template (`laika_cpp/src/classname_test.cpp`)

```cpp
#include "mini_test.h"
#include "classname.h"
#include "tolerance.h"

using namespace laika_cpp::mini_test;

namespace laika_cpp {

MINI_TEST("ClassName", "Constructor") {
    ClassName obj(1.0, 2.0, 3.0);

    const std::string cstr = obj.str();
    const std::string crepr = obj.repr();
    const ClassName copy = obj;

    MINI_CHECK(obj.is_valid());
    MINI_CHECK(obj[0] == 1.0);
    MINI_CHECK(obj.name == "my_classname");
    MINI_CHECK(!obj.guid().empty());
    MINI_CHECK(copy.guid() != obj.guid());
    MINI_CHECK(copy == obj);
}

MINI_TEST("ClassName", "Json Roundtrip") {
    ClassName obj(1.0, 2.0, 3.0);
    obj.name = "test_json";

    const std::string path = "serialization/test_classname.json";
    obj.file_json_dump(path);
    const ClassName loaded = ClassName::file_json_load(path);
    const ClassName parsed = ClassName::file_json_loads(obj.file_json_dumps());

    MINI_CHECK(loaded.name == obj.name);
    MINI_CHECK(loaded == obj);
    MINI_CHECK(parsed == obj);
}

MINI_TEST("ClassName", "Protobuf Roundtrip") {
    ClassName obj(1.0, 2.0, 3.0);
    obj.name = "test_proto";

    const std::string path = "serialization/test_classname.bin";
    obj.pb_dump(path);
    const ClassName loaded = ClassName::pb_load(path);
    const ClassName parsed = ClassName::pb_loads(obj.pb_dumps());

    MINI_CHECK(loaded.name == obj.name);
    MINI_CHECK(loaded == obj);
    MINI_CHECK(parsed == obj);
}

} // namespace laika_cpp

int main() {
    return laika_cpp::mini_test::run_all("cpp") ? 1 : 0;
}
```

Register `src/classname_test.cpp` in `MINITEST_SOURCES` (`laika_cpp/CMakeLists.txt`).

## Python Template (`laika_py/src/laika_py/classname_test.py`)

```python
from __future__ import annotations

from .mini_test import MINI_CHECK
from .mini_test import MINI_TEST
from .mini_test import run_all


@MINI_TEST("ClassName", "Constructor")
def test_classname_constructor():
    from laika_py import ClassName

    obj = ClassName(1.0, 2.0, 3.0)
    copy = obj.duplicate()

    MINI_CHECK(obj.is_valid())
    MINI_CHECK(obj[0] == 1.0)
    MINI_CHECK(obj.name == "my_classname")
    MINI_CHECK(obj.guid != "")
    MINI_CHECK(copy.guid != obj.guid)
    MINI_CHECK(copy == obj)


@MINI_TEST("ClassName", "Json Roundtrip")
def test_classname_json_roundtrip():
    from laika_py import ClassName

    obj = ClassName(1.0, 2.0, 3.0)
    obj.name = "test_json"

    path = "serialization/test_classname.json"
    obj.file_json_dump(path)
    loaded = ClassName.file_json_load(path)
    parsed = ClassName.file_json_loads(obj.file_json_dumps())

    MINI_CHECK(loaded.name == obj.name)
    MINI_CHECK(loaded == obj)
    MINI_CHECK(parsed == obj)


@MINI_TEST("ClassName", "Protobuf Roundtrip")
def test_classname_protobuf_roundtrip():
    from laika_py import ClassName

    obj = ClassName(1.0, 2.0, 3.0)
    obj.name = "test_proto"

    path = "serialization/test_classname.bin"
    obj.pb_dump(path)
    loaded = ClassName.pb_load(path)
    parsed = ClassName.pb_loads(obj.pb_dumps())

    MINI_CHECK(loaded.name == obj.name)
    MINI_CHECK(loaded == obj)
    MINI_CHECK(parsed == obj)


if __name__ == "__main__":
    run_all(language="python")
```

Export `ClassName` from `laika_py/src/laika_py/__init__.py` and add `"classname"` to `CLASS_NAMES` in `bash/lib/common.sh`.

## Rust Template (`laika_rs/src/classname_test.rs`)

```rust
use crate::mini_test::TestResult;
use crate::MINI_CHECK;
use crate::MINI_TEST;
use crate::REGISTER_MINI_TEST;

pub fn run_classname_constructor() -> TestResult {
    MINI_TEST!("Constructor", {
        use crate::ClassName;

        let obj = ClassName::new(1.0, 2.0, 3.0);
        let copy = obj.duplicate();

        MINI_CHECK!(obj.is_valid());
        MINI_CHECK!(obj[0] == 1.0);
        MINI_CHECK!(obj.name == "my_classname");
        MINI_CHECK!(!obj.guid().is_empty());
        MINI_CHECK!(copy.guid() != obj.guid());
        MINI_CHECK!(copy == obj);
    })
}

pub fn run_classname_json_roundtrip() -> TestResult {
    MINI_TEST!("Json Roundtrip", {
        use crate::ClassName;

        let mut obj = ClassName::new(1.0, 2.0, 3.0);
        obj.name = "test_json".to_string();

        let path = "serialization/test_classname.json";
        obj.file_json_dump(path).unwrap();
        let loaded = ClassName::file_json_load(path).unwrap();
        let parsed = ClassName::file_json_loads(&obj.file_json_dumps());

        MINI_CHECK!(loaded.name == obj.name);
        MINI_CHECK!(loaded == obj);
        MINI_CHECK!(parsed == obj);
    })
}

pub fn run_classname_protobuf_roundtrip() -> TestResult {
    MINI_TEST!("Protobuf Roundtrip", {
        use crate::ClassName;

        let mut obj = ClassName::new(1.0, 2.0, 3.0);
        obj.name = "test_proto".to_string();

        let path = "serialization/test_classname.bin";
        obj.pb_dump(path).unwrap();
        let loaded = ClassName::pb_load(path).unwrap();
        let parsed = ClassName::pb_loads(&obj.pb_dumps()).unwrap();
        let converted = ClassName::from_proto(obj.to_proto());

        MINI_CHECK!(loaded.name == obj.name);
        MINI_CHECK!(loaded == obj);
        MINI_CHECK!(parsed == obj);
        MINI_CHECK!(converted == obj);
    })
}

REGISTER_MINI_TEST!("ClassName", "Constructor", crate::classname_test::run_classname_constructor);
REGISTER_MINI_TEST!("ClassName", "Json Roundtrip", crate::classname_test::run_classname_json_roundtrip);
REGISTER_MINI_TEST!("ClassName", "Protobuf Roundtrip", crate::classname_test::run_classname_protobuf_roundtrip);
```

Register `pub mod classname; pub mod classname_test;` in `laika_rs/src/lib.rs`, add all test runners to `get_all_tests()` in `laika_rs/src/mini_test.rs`, and add `"classname"` to `CLASS_NAMES` in `bash/lib/common.sh`.

## Verify
Run `./bash/minitest.sh --no-web` — all tests must pass across C++, Python, and Rust.

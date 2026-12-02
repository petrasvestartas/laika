# Testing - Python

## Test File Structure (`laika_py/src/laika_py/classname_test.py`)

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

    MINI_CHECK(loaded.name == obj.name)
    MINI_CHECK(loaded == obj)


@MINI_TEST("ClassName", "Protobuf Roundtrip")
def test_classname_protobuf_roundtrip():
    from laika_py import ClassName

    obj = ClassName(1.0, 2.0, 3.0)
    obj.name = "test_proto"

    path = "serialization/test_classname.bin"
    obj.pb_dump(path)
    loaded = ClassName.pb_load(path)

    MINI_CHECK(loaded.name == obj.name)
    MINI_CHECK(loaded == obj)


if __name__ == "__main__":
    run_all(language="python")
```

## Registration

1. Export from `laika_py/src/laika_py/__init__.py`:
```python
from .classname import ClassName
```
2. Add `"classname"` to `CLASS_NAMES` in `bash/lib/common.sh`.

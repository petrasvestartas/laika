# Testing - C++

## Test File Structure (`laika_cpp/src/classname_test.cpp`)

```cpp
#include "mini_test.h"
#include "classname.h"
#include "tolerance.h"

using namespace laika_cpp::mini_test;

namespace laika_cpp {

MINI_TEST("ClassName", "Constructor") {
    ClassName obj(1.0, 2.0, 3.0);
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

    MINI_CHECK(loaded.name == obj.name);
    MINI_CHECK(loaded == obj);
}

MINI_TEST("ClassName", "Protobuf Roundtrip") {
    ClassName obj(1.0, 2.0, 3.0);
    obj.name = "test_proto";

    const std::string path = "serialization/test_classname.bin";
    obj.pb_dump(path);
    const ClassName loaded = ClassName::pb_load(path);

    MINI_CHECK(loaded.name == obj.name);
    MINI_CHECK(loaded == obj);
}

} // namespace laika_cpp

int main() {
    return laika_cpp::mini_test::run_all("cpp") ? 1 : 0;
}
```

## CMakeLists.txt Entry (`laika_cpp/CMakeLists.txt`)

```cmake
set(MINITEST_SOURCES
    # ... existing ...
    src/classname_test.cpp
)
```

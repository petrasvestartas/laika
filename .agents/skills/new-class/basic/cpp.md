# New Basic Class - C++ Template

## Header (`laika_cpp/src/name.h`)

```cpp
#pragma once

#include <nlohmann/json.hpp>
#include <ostream>
#include <string>

namespace laika_cpp {

/// One-sentence summary of Name.
class Name {
private:
    mutable std::string _guid;
    double _x = 0.0;
    double _y = 0.0;
    double _z = 0.0;

public:
    std::string name = "my_name";

    Name() = default;
    Name(double x, double y, double z);
    Name(const Name& other);
    Name& operator=(const Name& other);

    const std::string& guid() const;
    std::string& guid();

    double operator[](size_t i) const;
    double& operator[](size_t i);

    bool operator==(const Name& other) const;
    bool operator!=(const Name& other) const;

    std::string str() const;
    std::string repr() const;
    bool is_valid() const;

    nlohmann::ordered_json jsondump() const;
    static Name jsonload(const nlohmann::json& j);
    void file_json_dump(const std::string& filename) const;
    static Name file_json_load(const std::string& filename);
    std::string file_json_dumps() const;
    static Name file_json_loads(const std::string& json_string);

    std::string pb_dumps() const;
    static Name pb_loads(const std::string& data);
    void pb_dump(const std::string& filename) const;
    static Name pb_load(const std::string& filename);
};

std::ostream& operator<<(std::ostream& os, const Name& obj);

} // namespace laika_cpp
```

## CMakeLists.txt (`laika_cpp/CMakeLists.txt`)

Add to `MINITEST_SOURCES`:
```cmake
src/name_test.cpp
```

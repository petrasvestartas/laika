# New Visual Class - C++ Template

## Header Template (`laika_cpp/src/name.h`)

Use `///` single-line comments only (no Doxygen `@brief`/`@class`/`@param` tags; see `/docstrings`).

```cpp
#pragma once

#include "color.h"
#include "point.h"
#include "xform.h"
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
    double width = 1.0;
    Color pointcolor = Color::black();
    bool is_visible = true;
    bool is_locked = false;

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
    bool is_valid() const;

    /// Apply xform to coordinates in place.
    void transform(const Xform& xform);

    /// Return a transformed copy with a new GUID.
    Name transformed(const Xform& xform) const;

    nlohmann::ordered_json jsondump() const;
    static Name jsonload(const nlohmann::json& data);
    void file_json_dump(const std::string& filename) const;
    static Name file_json_load(const std::string& filename);
    std::string file_json_dumps() const;
    static Name file_json_loads(const std::string& json_string);

    std::string pb_dumps() const;
    static Name pb_loads(const std::string& data);
    void pb_dump(const std::string& filename) const;
    static Name pb_load(const std::string& filename);

    std::string str() const;
    std::string repr() const;
    friend std::ostream& operator<<(std::ostream& os, const Name& obj);
};

} // namespace laika_cpp
```

## Transformation Test (`laika_cpp/src/name_test.cpp`)

```cpp
MINI_TEST("Name", "Transformation") {
    Name obj(1.0, 2.0, 3.0);
    const Xform xf = Xform::translation(10.0, 0.0, 0.0);

    const Name moved = obj.transformed(xf);
    obj.transform(xf);

    MINI_CHECK(moved[0] == 11.0);
    MINI_CHECK(obj[0] == 11.0);
}
```

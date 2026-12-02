# Testing - Rust

## Test File Structure (`laika_rs/src/classname_test.rs`)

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

        MINI_CHECK!(loaded.name == obj.name);
        MINI_CHECK!(loaded == obj);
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

        MINI_CHECK!(loaded.name == obj.name);
        MINI_CHECK!(loaded == obj);
    })
}

REGISTER_MINI_TEST!("ClassName", "Constructor", crate::classname_test::run_classname_constructor);
REGISTER_MINI_TEST!("ClassName", "Json Roundtrip", crate::classname_test::run_classname_json_roundtrip);
REGISTER_MINI_TEST!("ClassName", "Protobuf Roundtrip", crate::classname_test::run_classname_protobuf_roundtrip);
```

## Registration

1. `laika_rs/src/lib.rs`: `pub mod classname; pub mod classname_test; pub use classname::ClassName;`
2. `laika_rs/src/mini_test.rs`: add all test functions to `get_all_tests()`
3. `bash/lib/common.sh`: add `"classname"` to `CLASS_NAMES`

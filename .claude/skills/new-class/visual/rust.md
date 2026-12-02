# New Visual Class - Rust Template

## Struct Structure (`laika_rs/src/name.rs`)

```rust
use crate::Color;
use crate::Xform;

#[derive(Clone)]
pub struct Name {
    guid: std::cell::OnceCell<String>,
    pub name: String,
    _x: f64,
    _y: f64,
    _z: f64,
    pub width: f64,
    pub pointcolor: Color,
    pub is_visible: bool,
    pub is_locked: bool,
}

impl Name {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self {
            guid: std::cell::OnceCell::new(),
            name: "my_name".to_string(),
            _x: x,
            _y: y,
            _z: z,
            width: 1.0,
            pointcolor: Color::black(),
            is_visible: true,
            is_locked: false,
        }
    }

    pub fn guid(&self) -> &str {
        self.guid.get_or_init(|| uuid::Uuid::new_v4().to_string())
    }

    pub fn duplicate(&self) -> Self {
        let mut copy = self.clone();
        copy.guid = std::cell::OnceCell::new();
        copy
    }

    pub fn transform(&mut self, xform: &Xform) {
        let m = &xform.m;
        let nx = m[0] * self._x + m[4] * self._y + m[8] * self._z + m[12];
        let ny = m[1] * self._x + m[5] * self._y + m[9] * self._z + m[13];
        let nz = m[2] * self._x + m[6] * self._y + m[10] * self._z + m[14];
        self._x = nx;
        self._y = ny;
        self._z = nz;
    }

    pub fn transformed(&self, xform: &Xform) -> Self {
        let mut result = self.duplicate();
        result.transform(xform);
        result
    }
}
```

## Transformation Test (`laika_rs/src/name_test.rs`)

```rust
pub fn run_name_transformation() -> TestResult {
    MINI_TEST!("Transformation", {
        use crate::Name;
        use crate::Xform;

        let mut obj = Name::new(1.0, 2.0, 3.0);
        let xf = Xform::translation(10.0, 0.0, 0.0);

        let moved = obj.transformed(&xf);
        obj.transform(&xf);

        MINI_CHECK!(moved[0] == 11.0);
        MINI_CHECK!(obj[0] == 11.0);
    })
}
```

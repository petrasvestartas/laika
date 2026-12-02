# New Basic Class - Rust Template

## Implementation (`laika_rs/src/name.rs`)

```rust
use std::cell::OnceCell;
use std::fs;
use std::ops::Index;
use std::ops::IndexMut;
use uuid::Uuid;

#[derive(Clone)]
pub struct Name {
    guid: OnceCell<String>,
    pub name: String,
    _x: f64,
    _y: f64,
    _z: f64,
}

impl Name {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self {
            guid: OnceCell::new(),
            name: "my_name".to_string(),
            _x: x,
            _y: y,
            _z: z,
        }
    }

    pub fn guid(&self) -> &str {
        self.guid.get_or_init(|| Uuid::new_v4().to_string())
    }

    pub fn is_valid(&self) -> bool {
        self._x.is_finite() && self._y.is_finite() && self._z.is_finite()
    }

    pub fn duplicate(&self) -> Self {
        let mut copy = self.clone();
        copy.guid = OnceCell::new();
        copy
    }

    pub fn file_json_dumps(&self) -> String {
        serde_json::to_string_pretty(&serde_json::json!({
            "guid": self.guid(),
            "name": self.name,
            "type": "Name",
            "x": self._x,
            "y": self._y,
            "z": self._z,
        }))
        .unwrap()
    }

    pub fn file_json_loads(raw: &str) -> Self {
        let v: serde_json::Value = serde_json::from_str(raw).unwrap();
        let mut out = Self::new(
            v["x"].as_f64().unwrap(),
            v["y"].as_f64().unwrap(),
            v["z"].as_f64().unwrap(),
        );
        out.name = v["name"].as_str().unwrap_or("my_name").to_string();
        if let Some(g) = v["guid"].as_str().filter(|s| !s.is_empty()) {
            let _ = out.guid.set(g.to_string());
        }
        out
    }

    pub fn file_json_dump(&self, filename: &str) -> Result<(), String> {
        fs::write(filename, self.file_json_dumps()).map_err(|e| e.to_string())
    }

    pub fn file_json_load(filename: &str) -> Result<Self, String> {
        let raw = fs::read_to_string(filename).map_err(|e| e.to_string())?;
        Ok(Self::file_json_loads(&raw))
    }
}

impl Default for Name {
    fn default() -> Self {
        Self::new(0.0, 0.0, 0.0)
    }
}

impl Index<usize> for Name {
    type Output = f64;
    fn index(&self, i: usize) -> &f64 {
        match i {
            0 => &self._x,
            1 => &self._y,
            2 => &self._z,
            _ => panic!("Index out of bounds"),
        }
    }
}

impl IndexMut<usize> for Name {
    fn index_mut(&mut self, i: usize) -> &mut f64 {
        match i {
            0 => &mut self._x,
            1 => &mut self._y,
            2 => &mut self._z,
            _ => panic!("Index out of bounds"),
        }
    }
}

impl PartialEq for Name {
    fn eq(&self, other: &Self) -> bool {
        self._x == other._x && self._y == other._y && self._z == other._z
    }
}
```

## Registration (`laika_rs/src/lib.rs` & `laika_rs/src/mini_test.rs`)

```rust
pub mod name;
pub mod name_test;
pub use name::Name;
```

//! Instance arrays: one geometry drawn at `N` column-major `f64` placements (mm) with optional
//! per-copy colours, hidden flags and names.

use crate::error::{Error, Result};
use crate::theme::Rgba8;
use crate::units::{MAX_COORD_MM, ensure_bounded_mm};
use serde::{Deserialize, Serialize};

/// Most copies one array holds: `8x` the `500k`-object import guard.
pub const MAX_COPIES: usize = 1 << 22;

/// Placements of one geometry. Empty `colors`, `hidden` and `names` mean "none set", so an array
/// built from transforms alone costs `128 B` per copy.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct InstanceArray {
    transforms: Vec<[f64; 16]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    colors: Vec<Option<Rgba8>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    hidden: Vec<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    names: Vec<String>,
}

fn check_xform(m: &[f64; 16]) -> Result<()> {
    if m.iter().any(|v| !v.is_finite() || v.abs() > MAX_COORD_MM) {
        return Err(Error::non_finite("instance transform"));
    }
    ensure_bounded_mm([m[12], m[13], m[14]], "instance translation").map(|_| ())
}

impl InstanceArray {
    pub fn new(transforms: Vec<[f64; 16]>) -> Result<Self> {
        let out = Self {
            transforms,
            ..Self::default()
        };
        out.validate()?;
        Ok(out)
    }

    /// Per-copy colours (`None` keeps the object's colour); all `None` stores nothing.
    pub fn with_colors(mut self, colors: Vec<Option<Rgba8>>) -> Result<Self> {
        self.colors = self.sized(colors, Option::is_some, "colors")?;
        Ok(self)
    }

    pub fn with_hidden(mut self, hidden: Vec<bool>) -> Result<Self> {
        self.hidden = self.sized(hidden, |h| *h, "hidden")?;
        Ok(self)
    }

    /// Per-copy names that `explode` gives the plain copies; all empty stores nothing.
    pub fn with_names(mut self, names: Vec<String>) -> Result<Self> {
        self.names = self.sized(names, |n| !n.is_empty(), "names")?;
        Ok(self)
    }

    fn sized<T>(&self, v: Vec<T>, set: impl Fn(&T) -> bool, what: &str) -> Result<Vec<T>> {
        if v.len() != self.transforms.len() {
            return Err(Error::invalid(format!(
                "{what} has {} entries for {} copies",
                v.len(),
                self.transforms.len()
            )));
        }
        Ok(if v.iter().any(set) { v } else { Vec::new() })
    }

    /// Bounds-check a deserialized array: copy count, finite placements, column lengths.
    pub fn validate(&self) -> Result<()> {
        let n = self.transforms.len();
        if n > MAX_COPIES {
            return Err(Error::out_of_bounds(format!(
                "instance array has {n} copies (max {MAX_COPIES})"
            )));
        }
        for (len, what) in [
            (self.colors.len(), "colors"),
            (self.hidden.len(), "hidden"),
            (self.names.len(), "names"),
        ] {
            if len != 0 && len != n {
                return Err(Error::invalid(format!(
                    "{what} has {len} entries for {n} copies"
                )));
            }
        }
        self.transforms.iter().try_for_each(check_xform)
    }

    pub fn len(&self) -> usize {
        self.transforms.len()
    }

    pub fn is_empty(&self) -> bool {
        self.transforms.is_empty()
    }

    pub fn transforms(&self) -> &[[f64; 16]] {
        &self.transforms
    }

    pub fn xform(&self, k: usize) -> Option<&[f64; 16]> {
        self.transforms.get(k)
    }

    pub fn color(&self, k: usize) -> Option<Rgba8> {
        self.colors.get(k).copied().flatten()
    }

    pub fn is_hidden(&self, k: usize) -> bool {
        self.hidden.get(k).copied().unwrap_or(false)
    }

    pub fn name(&self, k: usize) -> Option<&str> {
        self.names
            .get(k)
            .map(String::as_str)
            .filter(|n| !n.is_empty())
    }

    fn slot(&self, k: usize) -> Result<usize> {
        (k < self.transforms.len())
            .then_some(k)
            .ok_or_else(|| Error::out_of_bounds(format!("copy {k} of {}", self.transforms.len())))
    }

    pub fn set_xform(&mut self, k: usize, m: [f64; 16]) -> Result<()> {
        let k = self.slot(k)?;
        check_xform(&m)?;
        self.transforms[k] = m;
        Ok(())
    }

    pub fn set_color(&mut self, k: usize, color: Option<Rgba8>) -> Result<()> {
        let k = self.slot(k)?;
        if self.colors.is_empty() && color.is_some() {
            self.colors = vec![None; self.transforms.len()];
        }
        if let Some(c) = self.colors.get_mut(k) {
            *c = color;
        }
        Ok(())
    }

    pub fn set_hidden(&mut self, k: usize, hidden: bool) -> Result<()> {
        let k = self.slot(k)?;
        if self.hidden.is_empty() && hidden {
            self.hidden = vec![false; self.transforms.len()];
        }
        if let Some(h) = self.hidden.get_mut(k) {
            *h = hidden;
        }
        Ok(())
    }

    /// Heap bytes held by the copy columns.
    pub fn heap_bytes(&self) -> usize {
        self.transforms.capacity() * 128
            + self.colors.capacity() * size_of::<Option<Rgba8>>()
            + self.hidden.capacity()
            + self.names.iter().map(|n| n.capacity() + 24).sum::<usize>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: [f64; 16] = [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];

    #[test]
    fn copies_validate_and_store_sparse_columns() {
        let mut a = InstanceArray::new(vec![ID; 3]).unwrap();
        assert_eq!(
            a.clone().with_colors(vec![None; 3]).unwrap().colors.len(),
            0
        );
        assert!(a.clone().with_hidden(vec![false; 2]).is_err());
        a.set_color(1, Some(Rgba8::rgb(9, 8, 7))).unwrap();
        a.set_hidden(2, true).unwrap();
        assert_eq!((a.color(0), a.color(1)), (None, Some(Rgba8::rgb(9, 8, 7))));
        assert!(a.is_hidden(2) && !a.is_hidden(0) && a.set_xform(3, ID).is_err());
        let mut bad = ID;
        bad[12] = f64::NAN;
        assert!(a.set_xform(0, bad).is_err() && InstanceArray::new(vec![bad]).is_err());
    }
}

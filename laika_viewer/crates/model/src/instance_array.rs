//! Instance arrays: one geometry drawn at `N` column-major `f64` placements (mm) with optional
//! per-copy colours, hidden flags and names.

use crate::error::{Error, Result};
use crate::theme::Rgba8;
use crate::units::MAX_COORD_MM;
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

/// Accept a placement only when all 16 numbers are finite and within `MAX_COORD_MM`.
fn check_xform(xform: &[f64; 16]) -> Result<()> {
    for value in xform {
        if !value.is_finite() || value.abs() > MAX_COORD_MM {
            return Err(Error::non_finite("instance transform"));
        }
    }
    Ok(())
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
        self.check_column(colors.len(), "colors")?;
        let mut any_set = false;
        for color in &colors {
            if color.is_some() {
                any_set = true;
            }
        }
        self.colors = if any_set { colors } else { Vec::new() };
        Ok(self)
    }

    /// Per-copy hidden flags; all `false` stores nothing.
    pub fn with_hidden(mut self, hidden: Vec<bool>) -> Result<Self> {
        self.check_column(hidden.len(), "hidden")?;
        let any_set = hidden.contains(&true);
        self.hidden = if any_set { hidden } else { Vec::new() };
        Ok(self)
    }

    /// Per-copy names that `explode` gives the plain copies; all empty stores nothing.
    pub fn with_names(mut self, names: Vec<String>) -> Result<Self> {
        self.check_column(names.len(), "names")?;
        let mut any_set = false;
        for name in &names {
            if !name.is_empty() {
                any_set = true;
            }
        }
        self.names = if any_set { names } else { Vec::new() };
        Ok(self)
    }

    /// A column must hold exactly one entry per copy.
    fn check_column(&self, len: usize, what: &str) -> Result<()> {
        let copies = self.transforms.len();
        if len != copies {
            return Err(Error::invalid(format!(
                "{what} has {len} entries for {copies} copies"
            )));
        }
        Ok(())
    }

    /// Bounds-check a deserialized array: copy count, finite placements, column lengths.
    pub fn validate(&self) -> Result<()> {
        let n = self.transforms.len();
        if n > MAX_COPIES {
            return Err(Error::out_of_bounds(format!(
                "instance array has {n} copies (max {MAX_COPIES})"
            )));
        }
        // An empty column means "none set", so only filled columns are checked.
        if !self.colors.is_empty() {
            self.check_column(self.colors.len(), "colors")?;
        }
        if !self.hidden.is_empty() {
            self.check_column(self.hidden.len(), "hidden")?;
        }
        if !self.names.is_empty() {
            self.check_column(self.names.len(), "names")?;
        }
        for xform in &self.transforms {
            check_xform(xform)?;
        }
        Ok(())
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
        match self.colors.get(k) {
            Some(color) => *color,
            None => None,
        }
    }

    pub fn is_hidden(&self, k: usize) -> bool {
        self.hidden.get(k) == Some(&true)
    }

    pub fn name(&self, k: usize) -> Option<&str> {
        match self.names.get(k) {
            Some(name) if !name.is_empty() => Some(name),
            _ => None,
        }
    }

    /// Copy `k` must exist.
    fn check_index(&self, k: usize) -> Result<()> {
        let copies = self.transforms.len();
        if k >= copies {
            return Err(Error::out_of_bounds(format!("copy {k} of {copies}")));
        }
        Ok(())
    }

    pub fn set_xform(&mut self, k: usize, xform: [f64; 16]) -> Result<()> {
        self.check_index(k)?;
        check_xform(&xform)?;
        self.transforms[k] = xform;
        Ok(())
    }

    pub fn set_color(&mut self, k: usize, color: Option<Rgba8>) -> Result<()> {
        self.check_index(k)?;
        // The first colour creates the column; clearing a colour never needs one.
        if self.colors.is_empty() && color.is_some() {
            self.colors = vec![None; self.transforms.len()];
        }
        if let Some(entry) = self.colors.get_mut(k) {
            *entry = color;
        }
        Ok(())
    }

    pub fn set_hidden(&mut self, k: usize, hidden: bool) -> Result<()> {
        self.check_index(k)?;
        if self.hidden.is_empty() && hidden {
            self.hidden = vec![false; self.transforms.len()];
        }
        if let Some(entry) = self.hidden.get_mut(k) {
            *entry = hidden;
        }
        Ok(())
    }

    /// Heap bytes held by the copy columns.
    pub fn heap_bytes(&self) -> usize {
        let transforms = self.transforms.capacity() * size_of::<[f64; 16]>();
        let colors = self.colors.capacity() * size_of::<Option<Rgba8>>();
        let hidden = self.hidden.capacity();
        let mut names = 0;
        for name in &self.names {
            names += size_of::<String>() + name.capacity();
        }
        transforms + colors + hidden + names
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[rustfmt::skip]
    const ID: [f64; 16] = [
        1.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        0.0, 0.0, 0.0, 1.0,
    ];

    #[test]
    fn copies_validate_and_store_sparse_columns() {
        let mut a = InstanceArray::new(vec![ID; 3]).unwrap();
        let uncolored = a.clone().with_colors(vec![None; 3]).unwrap();
        assert!(uncolored.colors.is_empty());
        assert!(a.clone().with_hidden(vec![false; 2]).is_err());

        a.set_color(1, Some(Rgba8::rgb(9, 8, 7))).unwrap();
        a.set_hidden(2, true).unwrap();
        assert_eq!(a.color(0), None);
        assert_eq!(a.color(1), Some(Rgba8::rgb(9, 8, 7)));
        assert!(a.is_hidden(2));
        assert!(!a.is_hidden(0));
        assert!(a.set_xform(3, ID).is_err());

        let mut bad = ID;
        bad[12] = f64::NAN;
        assert!(a.set_xform(0, bad).is_err());
        assert!(InstanceArray::new(vec![bad]).is_err());
        let mut far = ID;
        far[12] = 2.0 * MAX_COORD_MM;
        assert!(a.set_xform(0, far).is_err());

        let names = vec![String::new(), "beam".to_owned(), String::new()];
        let named = a.with_names(names).unwrap();
        assert_eq!(named.name(0), None);
        assert_eq!(named.name(1), Some("beam"));
    }
}

//! SI metres and millimetre CAD boundary types (`Z` is up) with hostile-input guards.
//!
//! Cited constants:
//! - Exact SI definition (CGPM / BIPM SI Brochure 9th ed.): `1 m = 1_000 mm`.
//! - Survey coordinate ceiling `MAX_COORD_MM = 1.0e9 mm` (`1,000 km`) prevents IEEE-754
//!   `f64` squared-distance overflow (`(1e9)^2 = 1e18 << f64::MAX`) while accommodating
//!   national geodetic grids (e.g. Swiss LV95 easting `2,600,000 m = 2.6e9 mm` -> `1.0e10 mm`).

use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};

/// Exact SI conversion factor (`1 m = 1,000 mm`, BIPM SI Brochure 9th ed.).
pub const MM_PER_METRE: f64 = 1_000.0;

/// Cubic millimetres per cubic metre (`1 m^3 = 10^9 mm^3`).
pub const MM3_PER_M3: f64 = 1.0e9;

/// Coordinate magnitude ceiling (`10,000 km = 1.0e10 mm`) keeping squared norms finite in `f64`.
pub const MAX_COORD_MM: f64 = 1.0e10;

/// Default iteration ceiling required by `AGENTS.md` for iterative numerical loops.
pub const MAX_ITERATIONS: usize = 1_024;

/// Reject `NaN` and `+-infinity` before arithmetic touches scene state.
pub fn ensure_finite(value: f64, label: &str) -> Result<f64> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(Error::non_finite(label))
    }
}

/// Reject non-finite 3D tuples.
pub fn ensure_finite3(xyz: [f64; 3], label: &str) -> Result<[f64; 3]> {
    ensure_finite(xyz[0], label)?;
    ensure_finite(xyz[1], label)?;
    ensure_finite(xyz[2], label)?;
    Ok(xyz)
}

/// Reject non-finite or out-of-range millimetre coordinates (`|c| <= MAX_COORD_MM`).
pub fn ensure_bounded_mm(xyz: [f64; 3], label: &str) -> Result<[f64; 3]> {
    let checked = ensure_finite3(xyz, label)?;
    for c in checked {
        if c.abs() > MAX_COORD_MM {
            return Err(Error::out_of_bounds(format!(
                "{label} ({c} mm) exceeds +-MAX_COORD_MM ({MAX_COORD_MM} mm)"
            )));
        }
    }
    Ok(checked)
}

/// SI length in metres (`m`), used internally by camera frusta and physical quantities.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Metres(pub f64);

/// Boundary CAD length in millimetres (`mm`, `Z` is up).
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Millimetres(pub f64);

/// SI volume in cubic metres (`m^3`).
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct VolumeM3(pub f64);

impl Millimetres {
    pub fn checked(value: f64) -> Result<Self> {
        ensure_bounded_mm([value, 0.0, 0.0], "length_mm")?;
        Ok(Self(value))
    }

    pub fn to_metres(self) -> Metres {
        Metres(self.0 / MM_PER_METRE)
    }
}

impl Metres {
    pub fn checked(value: f64) -> Result<Self> {
        ensure_finite(value, "length_m")?;
        if value.abs() * MM_PER_METRE > MAX_COORD_MM {
            return Err(Error::out_of_bounds("length_m exceeds coordinate ceiling"));
        }
        Ok(Self(value))
    }

    pub fn to_mm(self) -> Millimetres {
        Millimetres(self.0 * MM_PER_METRE)
    }
}

impl VolumeM3 {
    pub fn from_mm3(mm3: f64) -> Result<Self> {
        ensure_finite(mm3, "volume_mm3")?;
        if mm3 < 0.0 {
            return Err(Error::out_of_bounds("volume_mm3 must be non-negative"));
        }
        Ok(Self(mm3 / MM3_PER_M3))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn si_metres_and_millimetres_round_trip_and_reject_hostile_floats() {
        let span = Millimetres::checked(2_400.0).unwrap();
        assert!((span.to_metres().0 - 2.4).abs() < 1.0e-12);
        assert!((span.to_metres().to_mm().0 - 2_400.0).abs() < 1.0e-9);
        assert!(ensure_finite(f64::NAN, "x").is_err());
        assert!(ensure_bounded_mm([2.0e11, 0.0, 0.0], "p").is_err());
    }
}

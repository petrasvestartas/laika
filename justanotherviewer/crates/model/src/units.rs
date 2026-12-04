/// Exact SI conversion factor (1 m = 1,000 mm).
pub const MM_PER_METRE: f64 = 1_000.0;

/// Cubic millimetres per cubic metre (1 m^3 = 10^9 mm^3).
pub const MM3_PER_M3: f64 = 1.0e9;

/// Coordinate magnitude ceiling (10,000 km = 1.0e10 mm) keeping squared norms finite in f64.
pub const MAX_COORD_MM: f64 = 1.0e10;

/// Default iteration ceiling required by AGENTS.md for iterative numerical loops.
pub const MAX_ITERATIONS: usize = 1_024;

/// Reject NaN and +-infinity before arithmetic touches scene state.
pub fn ensure_finite(value: f64, label: &str) -> Result<f64> {
    if value.is_finite(){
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

/// Reject non-finite or out-of-range millimetre coordinates (|c| <= MAX_COORD_MM).
pub fn ensure_bounded_mm(xyz: [f64; 3], label: &str) -> Result<[f64; 3]>{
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
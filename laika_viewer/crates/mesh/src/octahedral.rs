//! Octahedral unit-normal codec (`oct32`, two signed 16-bit snorms packed into `u32`).
//!
//! Reference: Cigolle, Donow, Evangelakos, Mara, McGuire, Meyer (2014),
//! *"A Survey of Efficient Representations for Independent Unit Vectors"*, JCGT 3(2), pp. 1-30.
//! Peak angular reconstruction error across the unit sphere is `< 0.014 deg`.

/// Sentinel value indicating an unlit point marker (no surface normal).
pub const NO_NORMAL: u32 = 0x8000_8000;

/// Sentinel value indicating an unlit point-cloud splat (renders via EDL / flat colour).
pub const OCT_NORMAL_UNLIT: u32 = 0x8000_8001;

/// Pack a 3D normal into 32-bit octahedral `Snorm16x2` (`lo16 = x`, `hi16 = y`).
pub fn oct32_encode(n: [f32; 3]) -> u32 {
    let l1 = n[0].abs() + n[1].abs() + n[2].abs();
    if !l1.is_finite() || l1 <= 1.0e-12 {
        return NO_NORMAL;
    }
    let mut ox = n[0] / l1;
    let mut oy = n[1] / l1;
    if n[2] < 0.0 {
        let fx = (1.0 - oy.abs()) * if ox >= 0.0 { 1.0 } else { -1.0 };
        let fy = (1.0 - ox.abs()) * if oy >= 0.0 { 1.0 } else { -1.0 };
        ox = fx;
        oy = fy;
    }
    let qx = (ox.clamp(-1.0, 1.0) * 32_767.0).round() as i16;
    let qy = (oy.clamp(-1.0, 1.0) * 32_767.0).round() as i16;
    let packed = (u32::from(qx as u16)) | (u32::from(qy as u16) << 16);
    if packed == NO_NORMAL {
        packed ^ 1
    } else {
        packed
    }
}

/// Decode a 32-bit octahedral `Snorm16x2` back to a unit `[f32; 3]` normal (`None` for `NO_NORMAL`).
pub fn oct32_decode(packed: u32) -> Option<[f32; 3]> {
    if packed == NO_NORMAL {
        return None;
    }
    let qx = (packed & 0xFFFF) as u16 as i16;
    let qy = ((packed >> 16) & 0xFFFF) as u16 as i16;
    let mut x = (f32::from(qx) / 32_767.0).clamp(-1.0, 1.0);
    let mut y = (f32::from(qy) / 32_767.0).clamp(-1.0, 1.0);
    let z = 1.0 - x.abs() - y.abs();
    if z < 0.0 {
        let t = (-z).max(0.0);
        x += if x >= 0.0 { -t } else { t };
        y += if y >= 0.0 { -t } else { t };
    }
    let len = (x * x + y * y + z * z).sqrt().max(1.0e-12);
    Some([x / len, y / len, z / len])
}

/// Sentinel indicating a curve or open boundary stroke with no solid back-face occlusion pair.
pub const NO_FACING: u32 = 0x8080_8080;

/// Pack a unit 3D normal into 16-bit octahedral `Snorm8x2` (`lo8 = x`, `hi8 = y`).
pub fn oct16_encode(n: [f32; 3]) -> u16 {
    let l1 = n[0].abs() + n[1].abs() + n[2].abs();
    if !l1.is_finite() || l1 <= 1.0e-12 {
        return 0x8080;
    }
    let mut ox = n[0] / l1;
    let mut oy = n[1] / l1;
    if n[2] < 0.0 {
        let fx = (1.0 - oy.abs()) * if ox >= 0.0 { 1.0 } else { -1.0 };
        let fy = (1.0 - ox.abs()) * if oy >= 0.0 { 1.0 } else { -1.0 };
        ox = fx;
        oy = fy;
    }
    let qx = (ox.clamp(-1.0, 1.0) * 127.0).round() as i8;
    let qy = (oy.clamp(-1.0, 1.0) * 127.0).round() as i8;
    let packed = u16::from(qx as u8) | (u16::from(qy as u8) << 8);
    if packed == 0x8080 { packed ^ 1 } else { packed }
}

/// Pack the two adjacent outward face normals `(n0, n1)` of a solid edge into one `u32`.
pub fn pack_facing_oct16(n0: [f32; 3], n1: [f32; 3]) -> u32 {
    let a = u32::from(oct16_encode(n0));
    let b = u32::from(oct16_encode(n1));
    let packed = a | (b << 16);
    if packed == NO_FACING {
        packed ^ 1
    } else {
        packed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oct32_round_trips_sphere_directions_below_two_hundredths_of_a_degree() {
        for iz in -5..=5 {
            for iy in -5..=5 {
                for ix in -5..=5 {
                    if ix == 0 && iy == 0 && iz == 0 {
                        continue;
                    }
                    let raw = [ix as f32, iy as f32, iz as f32];
                    let len = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2]).sqrt();
                    let unit = [raw[0] / len, raw[1] / len, raw[2] / len];
                    let dec = oct32_decode(oct32_encode(unit)).unwrap();
                    let u = unit.map(f64::from);
                    let d = dec.map(f64::from);
                    let ul = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
                    let dl = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                    let dot =
                        ((u[0] * d[0] + u[1] * d[1] + u[2] * d[2]) / (ul * dl)).clamp(-1.0, 1.0);
                    assert!(dot.acos().to_degrees() < 0.014);
                }
            }
        }
        assert!(oct32_decode(NO_NORMAL).is_none());
    }
}

//! Hostile-input-bounded Stanford `.ply` (`ascii 1.0` and `binary_little_endian 1.0`)
//! point-cloud vertex/color/normal decoder (`import_ply_bytes`).

use crate::limits::validate_bytes_len;
use crate::ply_header::{PlyScalar, PlyVertexLayout};
use laika_rs::PointCloud;
use laika_viewer_model::{Error, Result, ensure_bounded_mm, ensure_finite, ensure_finite3};

/// Parse an ASCII or binary little-endian Stanford `.ply` point cloud (`<= 12,000,000` vertices).
pub fn import_ply_bytes(bytes: &[u8]) -> Result<PointCloud> {
    validate_bytes_len(bytes.len(), "PLY cloud")?;
    let layout = PlyVertexLayout::parse(bytes)?;
    let nv = layout.vertex_count;
    let body = &bytes[layout.header_end..];
    let vbuf = if layout.is_binary_le {
        let need = nv
            .checked_mul(layout.stride)
            .ok_or_else(|| Error::out_of_bounds("PLY byte length overflow"))?;
        body.get(..need)
            .ok_or_else(|| Error::out_of_bounds("PLY truncated binary vertex buffer"))?
    } else {
        &[]
    };

    let color_scalar = layout
        .rgb
        .map(|[ir, _, _]| layout.props[ir].scalar)
        .unwrap_or(PlyScalar::Uint8);
    let float_color = layout.rgb.is_some() && color_scalar.is_float();
    let is_u16_color = color_scalar == PlyScalar::Uint16;
    let cap = if layout.is_binary_le {
        nv
    } else {
        nv.min(65_536)
    };
    let mut coords = Vec::with_capacity(cap * 3);
    let mut colors = Vec::with_capacity(if layout.rgb.is_some() { cap * 4 } else { 0 });
    let mut float_cols = Vec::with_capacity(if float_color { cap } else { 0 });
    let mut normals = Vec::with_capacity(if layout.normal.is_some() { cap * 3 } else { 0 });
    let (mut u16_above_byte, mut float_in_unit_range) = (false, true);
    let mut lines = body.split(|&b| b == b'\n');
    let mut tokens = Vec::new();

    for vi in 0..nv {
        if !layout.is_binary_le {
            tokens.clear();
            while tokens.is_empty() {
                let raw = lines
                    .next()
                    .ok_or_else(|| Error::io("PLY truncated ASCII vertices"))?;
                let trimmed = core::str::from_utf8(raw)
                    .map_err(|e| Error::io(e.to_string()))?
                    .trim();
                if !trimmed.is_empty() && !trimmed.starts_with("comment") {
                    tokens.extend(trimmed.split_whitespace());
                }
            }
            if tokens.len() < layout.props.len() {
                return Err(Error::io("PLY ASCII vertex row has too few columns"));
            }
        }
        let read_prop = |prop_idx: usize| -> Result<f64> {
            let prop = layout.props[prop_idx];
            if layout.is_binary_le {
                let row = &vbuf[vi * layout.stride..(vi + 1) * layout.stride];
                Ok(prop.scalar.read_le(row, prop.offset))
            } else {
                tokens[prop_idx]
                    .parse::<f64>()
                    .map_err(|_| Error::io("PLY invalid ASCII scalar"))
            }
        };

        let [ix, iy, iz] = layout.pos;
        let xyz = [read_prop(ix)?, read_prop(iy)?, read_prop(iz)?];
        coords.extend(ensure_bounded_mm(xyz, "PLY vertex")?);

        if let Some([ir, ig, ib]) = layout.rgb {
            let alpha_val = layout.alpha.map_or(Ok(255.0), read_prop)?;
            let rgba = [read_prop(ir)?, read_prop(ig)?, read_prop(ib)?, alpha_val];
            for ch in rgba {
                ensure_finite(ch, "PLY color")?;
            }
            if float_color {
                float_in_unit_range &= rgba[..3].iter().all(|v| (0.0..=1.0).contains(v));
                float_cols.push(rgba.map(|v| v as f32));
            } else {
                let hi = if is_u16_color { 65_535.0 } else { 255.0 };
                u16_above_byte |= is_u16_color && rgba[..3].iter().any(|&v| v > 255.0);
                colors.extend(rgba.map(|v| v.round().clamp(0.0, hi) as i32));
            }
        }
        if let Some([nx, ny, nz]) = layout.normal {
            let raw_n = [read_prop(nx)?, read_prop(ny)?, read_prop(nz)?];
            let unit_n = crate::mesh_cloud::normalize_or_zero(ensure_finite3(raw_n, "PLY normal")?);
            normals.extend(unit_n);
        }
    }

    let has_alpha = layout.alpha.is_some();
    if float_color {
        let scale = if float_in_unit_range {
            255.0_f32
        } else {
            1.0_f32
        };
        for [r, g, b, a] in float_cols {
            let to_u8 = |v: f32| (v * scale).round().clamp(0.0, 255.0) as i32;
            colors.extend([
                to_u8(r),
                to_u8(g),
                to_u8(b),
                if has_alpha { to_u8(a) } else { 255 },
            ]);
        }
    } else if is_u16_color {
        for c in colors.as_chunks_mut::<4>().0 {
            for (k, v) in c.iter_mut().enumerate() {
                *v = if k == 3 && !has_alpha {
                    255
                } else if u16_above_byte {
                    *v >> 8
                } else {
                    (*v).clamp(0, 255)
                };
            }
        }
    }

    let mut cloud = PointCloud::from_coords(coords, colors, normals);
    cloud.point_size = 3.0;
    crate::potree::build_default_lod(&mut cloud);
    Ok(cloud)
}

pub(crate) fn file_stem_label(name: &str) -> String {
    match name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(name)
        .split('.')
        .next()
        .unwrap_or("")
    {
        "" => "Imported".to_owned(),
        stem => stem.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_ascii_and_binary_le_ply_with_rgb_normals_and_trailing_faces() {
        let pa = b"ply\nformat ascii 1.0\nelement vertex 1\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nproperty float nx\nproperty float ny\nproperty float nz\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n12 34 56 200 100 50 0 0 5\n3 0 0 0\n";
        let ca = import_ply_bytes(pa).unwrap();
        assert!(ca.has_lod() && ca.point_size == 3.0 && ca.coords() == [12.0, 34.0, 56.0]);
        assert!(ca.colors() == [200, 100, 50, 255] && ca.normals() == [0.0, 0.0, 1.0]);

        let mut pb = b"ply\nformat binary_little_endian 1.0\nelement vertex 1\nproperty float32 x\nproperty float32 y\nproperty float32 z\nproperty ushort r\nproperty ushort g\nproperty ushort b\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n".to_vec();
        pb.extend([10.0_f32, 20.0, 30.0].map(f32::to_le_bytes).concat());
        pb.extend([65535_u16, 32896, 0].map(u16::to_le_bytes).concat());
        pb.extend([3_u8, 0, 0, 0, 0]);
        let cb = import_ply_bytes(&pb).unwrap();
        assert!(
            cb.has_lod() && cb.coords() == [10.0, 20.0, 30.0] && cb.colors() == [255, 128, 0, 255]
        );
        assert!(import_ply_bytes(b"ply\nformat binary_big_endian 1.0\nend_header\n").is_err());
    }
}

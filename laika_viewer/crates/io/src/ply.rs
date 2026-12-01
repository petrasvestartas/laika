//! Hostile-input-bounded Stanford `.ply` (`ascii 1.0` and `binary_little_endian 1.0`)
//! point-cloud importer supporting positions, RGB/RGBA colors, and normals.

use crate::limits::validate_bytes_len;
use laika_rs::PointCloud;
use laika_viewer_model::{Error, Result, ensure_bounded_mm, ensure_finite, ensure_finite3};

const MAX_PLY_VERTICES: usize = 5_000_000;
const MAX_HEADER_LINES: usize = 1_024;
const ROLES: [&str; 10] = [
    "x", "y", "z", "nx", "ny", "nz", "red", "green", "blue", "alpha",
];

/// Parse an ASCII or binary little-endian Stanford `.ply` point cloud (`<= 5,000,000` vertices).
pub fn import_ply_bytes(bytes: &[u8]) -> Result<PointCloud> {
    validate_bytes_len(bytes.len(), "PLY cloud")?;
    let (mut pos, mut hdr_lines, mut saw_magic, mut bin_le) = (0_usize, 0_usize, false, None);
    let (mut n_verts, mut in_vert, mut stride) = (None::<usize>, false, 0_usize);
    let (mut props, mut slots) = (Vec::<(u8, usize)>::new(), [None::<usize>; 10]);

    loop {
        let rel = bytes
            .get(pos..)
            .and_then(|s| s.iter().position(|&b| b == b'\n'))
            .ok_or_else(|| Error::io("PLY missing end_header"))?;
        let nl = pos + rel;
        let line = core::str::from_utf8(&bytes[pos..nl])
            .map_err(|e| Error::io(e.to_string()))?
            .trim();
        (pos, hdr_lines) = (nl + 1, hdr_lines + 1);
        if hdr_lines > MAX_HEADER_LINES {
            return Err(Error::iteration_cap("PLY header", MAX_HEADER_LINES));
        }
        if line.is_empty() || line.starts_with("comment") || line.starts_with("obj_info") {
            continue;
        }
        if !saw_magic {
            if !line.eq_ignore_ascii_case("ply") {
                return Err(Error::io("PLY missing `ply` magic"));
            }
            saw_magic = true;
            continue;
        }
        if line == "end_header" {
            break;
        }
        let mut w = line.split_whitespace();
        match (w.next(), w.next(), w.next()) {
            (Some("format"), Some("ascii"), Some("1.0")) => bin_le = Some(false),
            (Some("format"), Some("binary_little_endian"), Some("1.0")) => bin_le = Some(true),
            (Some("format"), Some("binary_big_endian"), _) => {
                return Err(Error::not_supported("PLY binary_big_endian"));
            }
            (Some("format"), _, _) => return Err(Error::io("PLY unsupported format")),
            (Some("element"), Some("vertex"), Some(cnt)) => {
                let n = cnt
                    .parse::<usize>()
                    .map_err(|_| Error::io("PLY invalid vertex count"))?;
                if n > MAX_PLY_VERTICES {
                    return Err(Error::out_of_bounds("PLY vertex count exceeds 5,000,000"));
                }
                (n_verts, in_vert) = (Some(n), true);
            }
            (Some("element"), Some(_), _) if n_verts.is_none() => {
                return Err(Error::not_supported("PLY element before vertex"));
            }
            (Some("element"), _, _) => in_vert = false,
            (Some("property"), Some("list"), _) if in_vert => {
                return Err(Error::not_supported("PLY vertex list property"));
            }
            (Some("property"), Some(ty), Some(nm)) if in_vert => {
                let (k, sz) = ply_scalar(ty)?;
                let low = nm.to_ascii_lowercase();
                let key = match low.as_str() {
                    "r" => "red",
                    "g" => "green",
                    "b" => "blue",
                    "a" => "alpha",
                    s => s,
                };
                if let Some(r) = ROLES.iter().position(|&x| x == key) {
                    slots[r] = Some(props.len());
                }
                props.push((k, stride));
                stride = stride.saturating_add(sz);
            }
            _ => {}
        }
    }

    let (Some(is_bin), Some(nv)) = (bin_le, n_verts) else {
        return Err(Error::io("PLY incomplete header"));
    };
    if nv == 0 || stride == 0 {
        return Err(Error::io("PLY contains zero vertices"));
    }
    let (Some(ix), Some(iy), Some(iz)) = (slots[0], slots[1], slots[2]) else {
        return Err(Error::io("PLY missing x/y/z vertex properties"));
    };
    let body = &bytes[pos..];
    let vbuf = if is_bin {
        let need = nv
            .checked_mul(stride)
            .ok_or_else(|| Error::out_of_bounds("PLY byte length overflow"))?;
        body.get(..need)
            .ok_or_else(|| Error::out_of_bounds("PLY truncated binary vertex buffer"))?
    } else {
        &[]
    };

    let (has_c, has_n) = (
        slots[6..9].iter().all(Option::is_some),
        slots[3..6].iter().all(Option::is_some),
    );
    let cap = nv.min(65_536);
    let mut coords = Vec::with_capacity(cap * 3);
    let mut raw_c = Vec::with_capacity(if has_c { cap } else { 0 });
    let mut normals = Vec::with_capacity(if has_n { cap * 3 } else { 0 });
    let mut lines = body.split(|&b| b == b'\n');
    let mut toks = Vec::new();

    for vi in 0..nv {
        if !is_bin {
            toks.clear();
            while toks.is_empty() {
                let raw = lines
                    .next()
                    .ok_or_else(|| Error::io("PLY truncated ASCII vertices"))?;
                let s = core::str::from_utf8(raw).map_err(|e| Error::io(e.to_string()))?;
                let trimmed = s.trim();
                if !trimmed.is_empty() && !trimmed.starts_with("comment") {
                    toks.extend(trimmed.split_whitespace());
                }
            }
            if toks.len() < props.len() {
                return Err(Error::io("PLY ASCII vertex row has too few columns"));
            }
        }
        let get = |i: usize| -> Result<f64> {
            if is_bin {
                let row = &vbuf[vi * stride..(vi + 1) * stride];
                Ok(read_ply_le(row, props[i]))
            } else {
                toks[i]
                    .parse::<f64>()
                    .map_err(|_| Error::io("PLY invalid ASCII scalar"))
            }
        };
        let xyz = [get(ix)?, get(iy)?, get(iz)?];
        coords.extend(ensure_bounded_mm(xyz, "PLY vertex")?);
        if let (true, Some(ir), Some(ig), Some(ib)) = (has_c, slots[6], slots[7], slots[8]) {
            let av = slots[9].map_or(Ok(255.0), get)?;
            let rgba = [get(ir)?, get(ig)?, get(ib)?, av];
            for v in rgba {
                ensure_finite(v, "PLY color")?;
            }
            raw_c.push(rgba);
        }
        if let (true, Some(nx), Some(ny), Some(nz)) = (has_n, slots[3], slots[4], slots[5]) {
            let n = ensure_finite3([get(nx)?, get(ny)?, get(nz)?], "PLY normal")?;
            normals.extend(crate::mesh_cloud::normalize_or_zero(n));
        }
    }

    let mut colors = Vec::with_capacity(raw_c.len() * 4);
    if let Some(ir) = slots[6].filter(|_| has_c) {
        let ck = props[ir].0;
        let f_unit = matches!(ck, 6 | 7)
            && raw_c
                .iter()
                .all(|c| c[..3].iter().all(|v| (0.0..=1.0).contains(v)));
        let u16_hi = ck == 3 && raw_c.iter().any(|c| c[..3].iter().any(|&v| v > 255.0));
        for c in raw_c {
            for (k, v) in c.into_iter().enumerate() {
                let out = if k == 3 && slots[9].is_none() {
                    255
                } else if u16_hi {
                    ((v.clamp(0.0, 65535.0) as u16) >> 8) as i32
                } else {
                    (v * if f_unit { 255.0 } else { 1.0 })
                        .round()
                        .clamp(0.0, 255.0) as i32
                };
                colors.push(out);
            }
        }
    }
    let mut cloud = PointCloud::from_coords(coords, colors, normals);
    cloud.point_size = 3.0;
    crate::potree::build_default_lod(&mut cloud);
    Ok(cloud)
}

fn ply_scalar(ty: &str) -> Result<(u8, usize)> {
    Ok(match ty.to_ascii_lowercase().as_str() {
        "char" | "int8" => (0, 1),
        "uchar" | "uint8" => (1, 1),
        "short" | "int16" => (2, 2),
        "ushort" | "uint16" => (3, 2),
        "int" | "int32" => (4, 4),
        "uint" | "uint32" => (5, 4),
        "float" | "float32" => (6, 4),
        "double" | "float64" => (7, 8),
        _ => return Err(Error::io(format!("PLY unknown scalar `{ty}`"))),
    })
}

fn le<const N: usize>(b: &[u8], o: usize) -> [u8; N] {
    b.get(o..o + N)
        .and_then(|s| s.try_into().ok())
        .unwrap_or([0; N])
}

fn read_ply_le(r: &[u8], (k, o): (u8, usize)) -> f64 {
    match k {
        0 => f64::from(le::<1>(r, o)[0] as i8),
        1 => f64::from(le::<1>(r, o)[0]),
        2 => f64::from(i16::from_le_bytes(le(r, o))),
        3 => f64::from(u16::from_le_bytes(le(r, o))),
        4 => f64::from(i32::from_le_bytes(le(r, o))),
        5 => f64::from(u32::from_le_bytes(le(r, o))),
        6 => f64::from(f32::from_le_bytes(le(r, o))),
        _ => f64::from_le_bytes(le(r, o)),
    }
}

pub(crate) fn file_stem_label(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    match base.split('.').next().unwrap_or("") {
        "" => "Imported".to_owned(),
        s => s.to_owned(),
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn load_potree_named(p: &std::path::Path) -> Result<(PointCloud, String)> {
    let c = crate::potree::load_potree_path(p, crate::potree::PotreeOptions::default())?;
    let d = if p.is_dir() { Some(p) } else { p.parent() };
    let dn = d.and_then(|x| x.file_name()).and_then(|s| s.to_str());
    let nm = Some(c.name.as_str())
        .filter(|s| !s.is_empty() && *s != "potree")
        .or(dn)
        .unwrap_or("potree")
        .to_owned();
    Ok((c, nm))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_ascii_and_binary_le_ply_with_rgb_normals_and_trailing_faces() {
        let pa = b"ply\nformat ascii 1.0\nelement vertex 1\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nproperty float nx\nproperty float ny\nproperty float nz\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n12 34 56 200 100 50 0 0 5\n3 0 0 0\n";
        let ca = import_ply_bytes(pa).unwrap();
        assert!(ca.has_lod() && ca.point_size == 3.0);
        assert_eq!(ca.coords(), [12.0, 34.0, 56.0]);
        assert_eq!(ca.colors(), [200, 100, 50, 255]);
        assert_eq!(ca.normals(), [0.0, 0.0, 1.0]);

        let mut pb = b"ply\nformat binary_little_endian 1.0\nelement vertex 1\nproperty float32 x\nproperty float32 y\nproperty float32 z\nproperty ushort r\nproperty ushort g\nproperty ushort b\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n".to_vec();
        pb.extend([10.0_f32, 20.0, 30.0].map(f32::to_le_bytes).concat());
        pb.extend([65535_u16, 32896, 0].map(u16::to_le_bytes).concat());
        pb.extend([3_u8, 0, 0, 0, 0]); // trailing face bytes ignored cleanly
        let cb = import_ply_bytes(&pb).unwrap();
        assert!(cb.has_lod() && cb.coords() == [10.0, 20.0, 30.0]);
        assert_eq!(cb.colors(), [255, 128, 0, 255]);
        assert!(import_ply_bytes(b"ply\nformat binary_big_endian 1.0\nend_header\n").is_err());
    }
}

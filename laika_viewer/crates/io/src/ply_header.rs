//! Bounded Stanford `.ply` header parser (`PlyScalar`, `PlyProperty`, `PlyVertexLayout`).

use laika_viewer_model::{Error, Result};

pub(crate) const MAX_PLY_VERTICES: usize = 12_000_000;
const MAX_HEADER_LINES: usize = 1_024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlyScalar {
    Int8,
    Uint8,
    Int16,
    Uint16,
    Int32,
    Uint32,
    Float32,
    Float64,
}

impl PlyScalar {
    pub fn parse(ty: &str) -> Result<Self> {
        match ty.to_ascii_lowercase().as_str() {
            "char" | "int8" => Ok(Self::Int8),
            "uchar" | "uint8" => Ok(Self::Uint8),
            "short" | "int16" => Ok(Self::Int16),
            "ushort" | "uint16" => Ok(Self::Uint16),
            "int" | "int32" => Ok(Self::Int32),
            "uint" | "uint32" => Ok(Self::Uint32),
            "float" | "float32" => Ok(Self::Float32),
            "double" | "float64" => Ok(Self::Float64),
            _ => Err(Error::io(format!("PLY unknown scalar `{ty}`"))),
        }
    }

    pub const fn byte_size(self) -> usize {
        match self {
            Self::Int8 | Self::Uint8 => 1,
            Self::Int16 | Self::Uint16 => 2,
            Self::Int32 | Self::Uint32 | Self::Float32 => 4,
            Self::Float64 => 8,
        }
    }

    pub const fn is_float(self) -> bool {
        matches!(self, Self::Float32 | Self::Float64)
    }

    pub fn read_le(self, row: &[u8], offset: usize) -> f64 {
        match self {
            Self::Int8 => f64::from(le::<1>(row, offset)[0] as i8),
            Self::Uint8 => f64::from(le::<1>(row, offset)[0]),
            Self::Int16 => f64::from(i16::from_le_bytes(le(row, offset))),
            Self::Uint16 => f64::from(u16::from_le_bytes(le(row, offset))),
            Self::Int32 => f64::from(i32::from_le_bytes(le(row, offset))),
            Self::Uint32 => f64::from(u32::from_le_bytes(le(row, offset))),
            Self::Float32 => f64::from(f32::from_le_bytes(le(row, offset))),
            Self::Float64 => f64::from_le_bytes(le(row, offset)),
        }
    }
}

fn le<const N: usize>(bytes: &[u8], offset: usize) -> [u8; N] {
    match bytes.get(offset..offset + N) {
        Some(slice) => slice.try_into().unwrap_or([0; N]),
        None => [0; N],
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PlyProperty {
    pub scalar: PlyScalar,
    pub offset: usize,
}

#[derive(Clone, Debug)]
pub(crate) struct PlyVertexLayout {
    pub is_binary_le: bool,
    pub vertex_count: usize,
    pub stride: usize,
    pub header_end: usize,
    pub props: Vec<PlyProperty>,
    pub pos: [usize; 3],
    pub normal: Option<[usize; 3]>,
    pub rgb: Option<[usize; 3]>,
    pub alpha: Option<usize>,
}

impl PlyVertexLayout {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let (mut cursor, mut header_lines, mut saw_magic, mut bin_le) = (0, 0, false, None);
        let (mut n_verts, mut in_vertex, mut stride) = (None::<usize>, false, 0_usize);
        let mut props = Vec::new();
        let (mut px, mut py, mut pz) = (None, None, None);
        let (mut nx, mut ny, mut nz) = (None, None, None);
        let (mut cr, mut cg, mut cb, mut ca) = (None, None, None, None);

        loop {
            let rest = bytes.get(cursor..).unwrap_or(&[]);
            let Some(line_len) = rest.iter().position(|&b| b == b'\n') else {
                return Err(Error::io("PLY missing end_header"));
            };
            let nl = cursor + line_len;
            let line = core::str::from_utf8(&bytes[cursor..nl])
                .map_err(|e| Error::io(e.to_string()))?
                .trim();
            (cursor, header_lines) = (nl + 1, header_lines + 1);
            if header_lines > MAX_HEADER_LINES {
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
            let mut words = line.split_whitespace();
            match (words.next(), words.next(), words.next()) {
                (Some("format"), Some("ascii"), Some("1.0")) => bin_le = Some(false),
                (Some("format"), Some("binary_little_endian"), Some("1.0")) => bin_le = Some(true),
                (Some("format"), Some("binary_big_endian"), _) => {
                    return Err(Error::not_supported("PLY binary_big_endian"));
                }
                (Some("format"), _, _) => return Err(Error::io("PLY unsupported format")),
                (Some("element"), Some("vertex"), Some(cnt)) => {
                    let count = cnt
                        .parse::<usize>()
                        .map_err(|_| Error::io("PLY invalid vertex count"))?;
                    if count > MAX_PLY_VERTICES {
                        return Err(Error::out_of_bounds("PLY vertex count exceeds 12,000,000"));
                    }
                    (n_verts, in_vertex) = (Some(count), true);
                }
                (Some("element"), Some(_), _) if n_verts.is_none() => {
                    return Err(Error::not_supported("PLY element before vertex"));
                }
                (Some("element"), _, _) => in_vertex = false,
                (Some("property"), Some("list"), _) if in_vertex => {
                    return Err(Error::not_supported("PLY vertex list property"));
                }
                (Some("property"), Some(ty), Some(nm)) if in_vertex => {
                    let scalar = PlyScalar::parse(ty)?;
                    let idx = props.len();
                    match nm.to_ascii_lowercase().as_str() {
                        "x" => px = Some(idx),
                        "y" => py = Some(idx),
                        "z" => pz = Some(idx),
                        "nx" => nx = Some(idx),
                        "ny" => ny = Some(idx),
                        "nz" => nz = Some(idx),
                        "red" | "r" => cr = Some(idx),
                        "green" | "g" => cg = Some(idx),
                        "blue" | "b" => cb = Some(idx),
                        "alpha" | "a" => ca = Some(idx),
                        _ => {}
                    }
                    props.push(PlyProperty {
                        scalar,
                        offset: stride,
                    });
                    stride = stride.saturating_add(scalar.byte_size());
                }
                _ => {}
            }
        }

        let (Some(is_binary_le), Some(vertex_count)) = (bin_le, n_verts) else {
            return Err(Error::io("PLY incomplete header"));
        };
        if vertex_count == 0 || stride == 0 {
            return Err(Error::io("PLY contains zero vertices"));
        }
        let (Some(ix), Some(iy), Some(iz)) = (px, py, pz) else {
            return Err(Error::io("PLY missing x/y/z vertex properties"));
        };
        let normal = match (nx, ny, nz) {
            (Some(a), Some(b), Some(c)) => Some([a, b, c]),
            _ => None,
        };
        let rgb = match (cr, cg, cb) {
            (Some(r), Some(g), Some(b)) => Some([r, g, b]),
            _ => None,
        };
        Ok(Self {
            is_binary_le,
            vertex_count,
            stride,
            header_end: cursor,
            props,
            pos: [ix, iy, iz],
            normal,
            rgb,
            alpha: ca,
        })
    }
}

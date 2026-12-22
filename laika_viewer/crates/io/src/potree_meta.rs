//! Potree 2.0 metadata schema (`metadata.json`), binary point-record layout parser,
//! sibling file path helpers, and single-pass default octree LOD builder.

use laika_rs::{PointCloud, proto::PointCloud as ProtoCloud};
use laika_viewer_model::{Error, Result, ensure_bounded_mm, ensure_finite3};
use serde::Deserialize;

pub(crate) fn positive_or(value: f64, default: f64) -> f64 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        default
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PotreeOptions {
    pub unit_scale: f64,
    pub max_points: usize,
    pub max_nodes: usize,
    pub point_size: f64,
}

impl Default for PotreeOptions {
    fn default() -> Self {
        Self {
            unit_scale: 1_000.0,
            max_points: 12_000_000,
            max_nodes: 500_000,
            point_size: 3.0,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PotreeHierarchy {
    pub first_chunk_size: u64,
    pub step_size: u32,
    pub depth: u32,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct PotreeBoundingBox {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PotreeAttribute {
    pub name: String,
    pub size: usize,
    pub num_elements: usize,
    pub element_size: usize,
    #[serde(rename = "type")]
    pub r#type: String,
    pub min: Vec<f64>,
    pub max: Vec<f64>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PotreeMetadata {
    pub version: String,
    pub name: String,
    pub points: u64,
    pub hierarchy: PotreeHierarchy,
    pub offset: [f64; 3],
    pub scale: [f64; 3],
    pub spacing: f64,
    pub bounding_box: PotreeBoundingBox,
    pub encoding: String,
    pub attributes: Vec<PotreeAttribute>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScalarVec3Kind {
    Int32,
    Float32,
    Float64,
    Int8Unit,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ColorLayout {
    pub offset: usize,
    pub channels: usize,
    pub is_u16: bool,
    pub shift_high_byte: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct PotreeLayout {
    pub stride: usize,
    pub pos_offset: usize,
    pub pos_kind: ScalarVec3Kind,
    pub scale: [f64; 3],
    pub offset: [f64; 3],
    pub root_min_mm: [f64; 3],
    pub root_size_mm: f64,
    pub root_spacing_mm: f64,
    pub color: Option<ColorLayout>,
    pub normal: Option<(usize, ScalarVec3Kind)>,
}

impl PotreeLayout {
    pub fn alloc_proto(&self, meta: &PotreeMetadata, max_pts: usize, oct_len: usize) -> ProtoCloud {
        let est = usize::try_from(meta.points)
            .unwrap_or(max_pts)
            .min(max_pts)
            .min(oct_len / self.stride.max(1));
        ProtoCloud {
            coords: Vec::with_capacity(est * 3),
            colors: Vec::with_capacity(if self.color.is_some() { est * 4 } else { 0 }),
            normals: Vec::with_capacity(if self.normal.is_some() { est * 3 } else { 0 }),
            ..ProtoCloud::default()
        }
    }

    pub fn from_metadata(meta: &PotreeMetadata, unit_scale: f64) -> Result<Self> {
        let encoding = meta.encoding.trim();
        if !encoding.is_empty() && !encoding.eq_ignore_ascii_case("DEFAULT") {
            return Err(Error::not_supported("Potree compressed encoding"));
        }
        let scale = if meta.scale != [0.0; 3] {
            meta.scale
        } else {
            [1.0; 3]
        };
        ensure_finite3(meta.offset, "Potree offset")?;
        ensure_finite3(scale, "Potree scale")?;

        let root_min_mm =
            ensure_bounded_mm(meta.bounding_box.min.map(|v| v * unit_scale), "bbox min")?;
        let root_max_mm =
            ensure_bounded_mm(meta.bounding_box.max.map(|v| v * unit_scale), "bbox max")?;
        if (0..3).any(|k| root_max_mm[k] < root_min_mm[k]) {
            return Err(Error::io("Potree boundingBox max < min"));
        }
        let mut root_size_mm = 1e-6_f64;
        for k in 0..3 {
            root_size_mm = root_size_mm.max(root_max_mm[k] - root_min_mm[k]);
        }
        let root_spacing_mm =
            positive_or(meta.spacing * unit_scale, (root_size_mm / 128.0).max(1e-6));

        let (mut stride, mut position, mut color, mut normal) = (0_usize, None, None, None);
        for attr in &meta.attributes {
            let offset = stride;
            let name = attr.name.trim().to_ascii_lowercase();
            let kind = attr.r#type.trim().to_ascii_lowercase();
            stride = stride.saturating_add(attr.size);
            let channels = 3 + usize::from(attr.num_elements == 4 || name == "rgba");
            let max_above_byte = attr.max.iter().take(channels).any(|&v| v > 255.0);
            let known = matches!(
                name.as_str(),
                "position" | "position_cartesian" | "rgb" | "rgba" | "normal" | "normals"
            );
            match (name.as_str(), kind.as_str(), attr.size) {
                ("position" | "position_cartesian", "int32" | "int", 12..) => {
                    position = Some((offset, ScalarVec3Kind::Int32));
                }
                ("position" | "position_cartesian", "float" | "float32", 12..) => {
                    position = Some((offset, ScalarVec3Kind::Float32));
                }
                ("position" | "position_cartesian", "double" | "float64", 24..) => {
                    position = Some((offset, ScalarVec3Kind::Float64));
                }
                ("rgb" | "rgba", "uint16" | "ushort", sz) if sz >= channels * 2 => {
                    color = Some(ColorLayout {
                        offset,
                        channels,
                        is_u16: true,
                        shift_high_byte: max_above_byte,
                    });
                }
                ("rgb" | "rgba", "uint8" | "uchar", sz) if sz >= channels => {
                    color = Some(ColorLayout {
                        offset,
                        channels,
                        is_u16: false,
                        shift_high_byte: false,
                    });
                }
                ("normal" | "normals", "float" | "float32", 12..) => {
                    normal = Some((offset, ScalarVec3Kind::Float32));
                }
                ("normal" | "normals", "int8" | "char", 3..) => {
                    normal = Some((offset, ScalarVec3Kind::Int8Unit));
                }
                _ if known => return Err(Error::not_supported("Potree attribute format")),
                _ => {}
            }
        }
        if stride == 0 || stride > 4_096 {
            return Err(Error::io("Potree invalid point byte stride"));
        }
        let (pos_offset, pos_kind) =
            position.ok_or_else(|| Error::io("Potree missing position attribute"))?;
        Ok(Self {
            stride,
            pos_offset,
            pos_kind,
            scale,
            offset: meta.offset,
            root_min_mm,
            root_size_mm,
            root_spacing_mm,
            color,
            normal,
        })
    }
}

pub fn is_potree2_metadata_path(path: &str) -> bool {
    path.trim()
        .rsplit(['/', '\\'])
        .next()
        .is_some_and(|file| file.eq_ignore_ascii_case("metadata.json"))
}

pub fn potree2_sibling_paths(entry: &str) -> Option<(String, String)> {
    let trimmed = entry.trim();
    let dir = trimmed.rfind(['/', '\\']).map_or("", |i| &trimmed[..=i]);
    if !is_potree2_metadata_path(trimmed) {
        return None;
    }
    Some((format!("{dir}hierarchy.bin"), format!("{dir}octree.bin")))
}

pub fn build_default_lod(cloud: &mut PointCloud) {
    if !cloud.is_empty() && !cloud.has_lod() {
        let (mut mn, mut mx) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for c in cloud.coords().as_chunks::<3>().0 {
            mn = [mn[0].min(c[0]), mn[1].min(c[1]), mn[2].min(c[2])];
            mx = [mx[0].max(c[0]), mx[1].max(c[1]), mx[2].max(c[2])];
        }
        let span = (mx[0] - mn[0]).max(mx[1] - mn[1]).max(mx[2] - mn[2]);
        cloud.build_lod((span / 128.0).max(1e-6), 4_096);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn load_potree_named(path: &std::path::Path) -> Result<(PointCloud, String)> {
    let cloud = crate::potree::load_potree_path(path, PotreeOptions::default())?;
    let dir = if path.is_dir() {
        Some(path)
    } else {
        path.parent()
    };
    // "potree" is the decoder's name for an unnamed cloud; the folder name says more.
    let label = if !cloud.name.is_empty() && cloud.name != "potree" {
        cloud.name.as_str()
    } else if let Some(dir) = dir
        && let Some(folder) = dir.file_name()
        && let Some(folder_name) = folder.to_str()
    {
        folder_name
    } else {
        "potree"
    };
    let label = label.to_owned();
    Ok((cloud, label))
}

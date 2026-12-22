//! Bounded Potree 2.0 (`metadata.json` + `hierarchy.bin` + `octree.bin`) octree decoder.

use crate::limits::validate_bytes_len;
pub use crate::potree_meta::{
    PotreeAttribute, PotreeBoundingBox, PotreeHierarchy, PotreeMetadata, PotreeOptions,
    build_default_lod, is_potree2_metadata_path, potree2_sibling_paths,
};
use crate::potree_meta::{PotreeLayout, ScalarVec3Kind, positive_or};
use laika_rs::PointCloud;
use laika_viewer_model::{Error, Result, ensure_bounded_mm, ensure_finite, ensure_finite3};
use std::collections::{BTreeSet, VecDeque};

const RECORD_BYTES: usize = 22;
const MAX_OCTREE_DEPTH: i32 = 24;

#[derive(Clone, Copy)]
struct HierarchySlot {
    min_mm: [f64; 3],
    size_mm: f64,
    level: i32,
    parent_idx: Option<usize>,
    allowed: bool,
}

struct HierarchyChunk {
    byte_offset: u64,
    byte_size: u64,
    root: HierarchySlot,
}

fn read_le<const N: usize>(bytes: &[u8], offset: usize) -> [u8; N] {
    match bytes.get(offset..offset + N) {
        Some(slice) => slice.try_into().unwrap_or([0; N]),
        None => [0; N],
    }
}

fn checked_slice(bytes: &[u8], offset: u64, len: u64, align: usize) -> Result<&[u8]> {
    // A number too large for `usize` becomes `usize::MAX`, which `get` below always refuses.
    let start = usize::try_from(offset).unwrap_or(usize::MAX);
    let count = usize::try_from(len).unwrap_or(usize::MAX);
    let Some(slice) = bytes.get(start..start.saturating_add(count)) else {
        return Err(Error::out_of_bounds("Potree byte slice out of bounds"));
    };
    if align != 0 && (slice.is_empty() || !slice.len().is_multiple_of(align)) {
        return Err(Error::io("Potree misaligned hierarchy chunk"));
    }
    Ok(slice)
}

fn read_vec3_le(point: &[u8], offset: usize, kind: ScalarVec3Kind) -> [f64; 3] {
    [0, 1, 2].map(|k| match kind {
        ScalarVec3Kind::Int32 => f64::from(i32::from_le_bytes(read_le(point, offset + k * 4))),
        ScalarVec3Kind::Float32 => f64::from(f32::from_le_bytes(read_le(point, offset + k * 4))),
        ScalarVec3Kind::Float64 => f64::from_le_bytes(read_le(point, offset + k * 8)),
        ScalarVec3Kind::Int8Unit => f64::from(read_le::<1>(point, offset + k)[0] as i8) / 127.0,
    })
}

pub fn decode_potree2(
    metadata_json: &str,
    hierarchy: &[u8],
    octree: &[u8],
    options: PotreeOptions,
) -> Result<PointCloud> {
    validate_bytes_len(
        metadata_json.len().max(hierarchy.len()).max(octree.len()),
        "Potree",
    )?;
    let unit_scale = ensure_finite(options.unit_scale, "unit_scale")?;
    if unit_scale <= 0.0 {
        return Err(Error::io("Potree unit_scale must be positive"));
    }
    let meta: PotreeMetadata =
        serde_json::from_str(metadata_json).map_err(|e| Error::io(e.to_string()))?;
    let layout = PotreeLayout::from_metadata(&meta, unit_scale)?;
    let mut proto = layout.alloc_proto(&meta, options.max_points, octree.len());
    let mut visited_chunks = BTreeSet::from([0_u64]);
    let mut saw_high_u16_color = layout.color.is_some_and(|c| c.shift_high_byte);
    let mut chunks = VecDeque::from([HierarchyChunk {
        byte_offset: 0,
        byte_size: meta.hierarchy.first_chunk_size,
        root: HierarchySlot {
            min_mm: layout.root_min_mm,
            size_mm: layout.root_size_mm,
            level: 0,
            parent_idx: None,
            allowed: true,
        },
    }]);

    while let Some(chunk) = chunks.pop_front() {
        let bytes = checked_slice(hierarchy, chunk.byte_offset, chunk.byte_size, RECORD_BYTES)?;
        let record_count = bytes.len() / RECORD_BYTES;
        let mut local_queue = vec![chunk.root];

        for (record_idx, rec) in bytes.as_chunks::<RECORD_BYTES>().0.iter().enumerate() {
            let slot = *local_queue
                .get(record_idx)
                .ok_or_else(|| Error::io("Potree disconnected hierarchy record"))?;
            let (node_type, child_mask) = (rec[0], rec[1]);
            let point_count = u32::from_le_bytes(read_le(rec, 2));
            let byte_offset = u64::from_le_bytes(read_le(rec, 6));
            let byte_size = u64::from_le_bytes(read_le(rec, 14));
            let has_room = slot.allowed
                && slot.level <= MAX_OCTREE_DEPTH
                && proto.lod_size.len() < options.max_nodes;

            if node_type == 2 {
                checked_slice(hierarchy, byte_offset, byte_size, RECORD_BYTES)?;
                if !visited_chunks.insert(byte_offset) {
                    return Err(Error::io("Potree proxy chunk cycle"));
                }
                if has_room && proto.coords.len() / 3 < options.max_points {
                    chunks.push_back(HierarchyChunk {
                        byte_offset,
                        byte_size,
                        root: HierarchySlot {
                            allowed: true,
                            ..slot
                        },
                    });
                }
                continue;
            }
            if node_type > 1 || byte_size != u64::from(point_count) * layout.stride as u64 {
                return Err(Error::io("Potree invalid octree node record"));
            }
            let node_bytes = checked_slice(octree, byte_offset, byte_size, 0)?;
            let loaded_points = proto.coords.len() / 3;
            let mut emitted_idx = None;

            if has_room && (point_count == 0 || loaded_points < options.max_points) {
                let node_idx = proto.lod_size.len();
                let take = (point_count as usize).min(options.max_points - loaded_points);
                let pos_scale = if layout.pos_kind == ScalarVec3Kind::Int32 {
                    layout.scale
                } else {
                    [1.0; 3]
                };
                for pt in node_bytes[..take * layout.stride].chunks_exact(layout.stride) {
                    let raw_pos = read_vec3_le(pt, layout.pos_offset, layout.pos_kind);
                    let xyz_mm = [0, 1, 2]
                        .map(|k| (raw_pos[k] * pos_scale[k] + layout.offset[k]) * unit_scale);
                    proto
                        .coords
                        .extend(ensure_bounded_mm(xyz_mm, "Potree point")?);

                    if let Some(col) = layout.color {
                        let rgba = [0, 1, 2, 3].map(|k| match (k < col.channels, col.is_u16) {
                            (false, _) => 255,
                            (true, true) => {
                                u32::from(u16::from_le_bytes(read_le(pt, col.offset + k * 2)))
                            }
                            (true, false) => u32::from(pt[col.offset + k]),
                        });
                        saw_high_u16_color |=
                            col.is_u16 && rgba[..col.channels].iter().any(|&v| v > 255);
                        proto.colors.extend(rgba);
                    }
                    if let Some((norm_offset, norm_kind)) = layout.normal {
                        let n = read_vec3_le(pt, norm_offset, norm_kind);
                        proto.normals.extend(ensure_finite3(n, "Potree normal")?);
                    }
                }
                proto.lod_min.extend(slot.min_mm);
                proto.lod_size.push(slot.size_mm);
                proto
                    .lod_spacing
                    .push(layout.root_spacing_mm * 0.5_f64.powi(slot.level));
                proto.lod_level.push(slot.level);
                proto.lod_first.push(loaded_points as i32);
                proto.lod_count.push(take as i32);
                proto.lod_children.extend([-1; 8]);
                if let Some(parent) = slot.parent_idx
                    && let Some(dst) = proto.lod_children[parent * 8..][..8]
                        .iter_mut()
                        .find(|s| **s < 0)
                {
                    *dst = node_idx as i32;
                }
                emitted_idx = Some(node_idx);
            }

            let half = slot.size_mm * 0.5;
            for octant in (0..8_u8).filter(|o| child_mask & (1 << o) != 0) {
                if local_queue.len() >= record_count {
                    return Err(Error::io("Potree child_mask exceeds chunk records"));
                }
                let child_min = [0, 1, 2]
                    .map(|k| slot.min_mm[k] + if octant & (4 >> k) != 0 { half } else { 0.0 });
                local_queue.push(HierarchySlot {
                    min_mm: child_min,
                    size_mm: half,
                    level: slot.level + 1,
                    parent_idx: emitted_idx,
                    allowed: emitted_idx.is_some() && slot.level < MAX_OCTREE_DEPTH,
                });
            }
        }
        if local_queue.len() != record_count {
            return Err(Error::io("Potree trailing unreferenced hierarchy records"));
        }
    }
    if proto.coords.is_empty() {
        return Err(Error::io("Potree cloud contains zero points"));
    }
    if saw_high_u16_color && let Some(col) = layout.color {
        for rgba in proto.colors.as_chunks_mut::<4>().0 {
            for chan in &mut rgba[..col.channels] {
                *chan >>= 8;
            }
        }
    }
    proto.name = if meta.name.is_empty() {
        "potree".into()
    } else {
        meta.name
    };
    proto.point_size = positive_or(options.point_size, 3.0);
    Ok(PointCloud::from_proto(proto))
}

pub fn load_potree2_with<F>(
    entry_path: &str,
    metadata_bytes: &[u8],
    options: PotreeOptions,
    mut read_sibling: F,
) -> Result<PointCloud>
where
    F: FnMut(&str) -> Result<Vec<u8>>,
{
    validate_bytes_len(metadata_bytes.len(), entry_path)?;
    let metadata_json =
        core::str::from_utf8(metadata_bytes).map_err(|e| Error::io(e.to_string()))?;
    let (hier_path, oct_path) =
        potree2_sibling_paths(entry_path).ok_or_else(|| Error::invalid(entry_path))?;
    decode_potree2(
        metadata_json,
        &read_sibling(&hier_path)?,
        &read_sibling(&oct_path)?,
        options,
    )
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_potree_path(path: &std::path::Path, options: PotreeOptions) -> Result<PointCloud> {
    let joined = path.join("metadata.json");
    let meta_path = if path.is_dir() { &joined } else { path };
    let dir = meta_path.parent().unwrap_or_else(|| ".".as_ref());
    let meta_bytes = std::fs::read(meta_path).map_err(|e| Error::io(e.to_string()))?;
    let read_sibling =
        |rel: &str| std::fs::read(dir.join(rel)).map_err(|e| Error::io(e.to_string()));
    load_potree2_with("metadata.json", &meta_bytes, options, read_sibling)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_potree2_proxy_octree_mm_rgb_and_rejects_bad_offsets() {
        let meta = r#"{"version":"2.0","name":"scan","points":2,"hierarchy":{"firstChunkSize":44,"stepSize":1,"depth":1},"offset":[1,2,3],"scale":[0.001,0.001,0.001],"spacing":0.5,"boundingBox":{"min":[1,2,3],"max":[3,4,5]},"encoding":"DEFAULT","attributes":[{"name":"position","size":12,"numElements":3,"elementSize":4,"type":"int32"},{"name":"rgb","size":6,"numElements":3,"elementSize":2,"type":"uint16","max":[65535,65535,65535]}]}"#;
        let mut hier = vec![0_u8; 66];
        (hier[0], hier[1], hier[2], hier[14]) = (0, 0x80, 1, 18);
        (hier[22], hier[24], hier[28], hier[36]) = (2, 1, 44, 22);
        (hier[44], hier[46], hier[50], hier[58]) = (1, 1, 18, 18);
        let mut oct = [500_i32, 0, 0].map(i32::to_le_bytes).concat();
        oct.extend([255_u8, 255, 128, 128, 0, 1]);
        oct.extend([1500_i32, 1000, 2000].map(i32::to_le_bytes).concat());
        oct.extend([0_u8, 0, 255, 255, 0, 0]);
        let cloud = decode_potree2(meta, &hier, &oct, PotreeOptions::default()).unwrap();
        assert!(cloud.has_lod() && cloud.lod_node_count() == 2 && cloud.lod_children(0)[0] == 1);
        assert_eq!(cloud.coords(), [1500., 2000., 3000., 2500., 3000., 5000.]);
        assert_eq!(cloud.colors(), [255, 128, 1, 255, 0, 255, 0, 255]);
        hier[6..14].copy_from_slice(&999_u64.to_le_bytes());
        assert!(decode_potree2(meta, &hier, &oct, PotreeOptions::default()).is_err());
    }
}

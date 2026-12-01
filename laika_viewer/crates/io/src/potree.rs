//! Bounded Potree 2.0 (`metadata.json` + `hierarchy.bin` + `octree.bin`) octree decoder.

use crate::limits::validate_bytes_len;
use laika_rs::{PointCloud, proto::PointCloud as ProtoCloud};
use laika_viewer_model::{Error, Result, ensure_bounded_mm, ensure_finite, ensure_finite3};
use serde::Deserialize;
use std::collections::{BTreeSet, VecDeque};

const REC_LEN: usize = 22;
const MAX_DEPTH: i32 = 24;
fn pos_or(v: f64, d: f64) -> f64 {
    if v.is_finite() && v > 0.0 { v } else { d }
}
fn req(ok: bool, msg: &str) -> Result<()> {
    ok.then_some(()).ok_or_else(|| Error::io(msg))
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
            max_points: 5_000_000,
            max_nodes: 250_000,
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

pub fn is_potree2_metadata_path(path: &str) -> bool {
    let f = path.trim().rsplit(['/', '\\']).next();
    f.is_some_and(|s| s.eq_ignore_ascii_case("metadata.json"))
}
pub fn potree2_sibling_paths(entry: &str) -> Option<(String, String)> {
    let t = entry.trim();
    let d = t.rfind(['/', '\\']).map_or("", |i| &t[..=i]);
    is_potree2_metadata_path(t).then(|| (format!("{d}hierarchy.bin"), format!("{d}octree.bin")))
}
pub fn build_default_lod(cloud: &mut PointCloud) {
    if !cloud.is_empty() && !cloud.has_lod() {
        let mut d = 1e-6_f64;
        for k in 0..3 {
            let it = || cloud.coords().iter().skip(k).step_by(3).copied();
            d = d.max((it().fold(f64::MIN, f64::max) - it().fold(f64::MAX, f64::min)) / 128.0);
        }
        cloud.build_lod(d, 4_096);
    }
}

fn le<const N: usize>(b: &[u8], o: usize) -> [u8; N] {
    let s = b.get(o..o + N);
    s.and_then(|x| x.try_into().ok()).unwrap_or([0; N])
}
fn sub(b: &[u8], o: u64, n: u64, step: usize) -> Result<&[u8]> {
    let (i, l) = (usize::try_from(o).ok(), usize::try_from(n).ok());
    let s = i.zip(l).and_then(|(i, l)| b.get(i..i.checked_add(l)?));
    let s = s.ok_or_else(|| Error::out_of_bounds("Potree slice"))?;
    let ok = step == 0 || (!s.is_empty() && s.len().is_multiple_of(step));
    req(ok, "bad chunk").map(|()| s)
}
fn vec3_le(pt: &[u8], o: usize, kind: u8) -> [f64; 3] {
    [0, 1, 2].map(|k| match kind {
        0 => f64::from(i32::from_le_bytes(le(pt, o + k * 4))),
        1 => f64::from(f32::from_le_bytes(le(pt, o + k * 4))),
        2 => f64::from_le_bytes(le(pt, o + k * 8)),
        _ => f64::from(le::<1>(pt, o + k)[0] as i8) / 127.0,
    })
}

pub fn decode_potree2(js: &str, hier: &[u8], oct: &[u8], opt: PotreeOptions) -> Result<PointCloud> {
    validate_bytes_len(js.len().max(hier.len()).max(oct.len()), "Potree")?;
    let u = ensure_finite(opt.unit_scale, "unit_scale")?;
    req(u > 0.0, "unit_scale <= 0")?;
    let m: PotreeMetadata = serde_json::from_str(js).map_err(|e| Error::io(e.to_string()))?;
    if !m.encoding.trim().is_empty() && !m.encoding.trim().eq_ignore_ascii_case("DEFAULT") {
        return Err(Error::not_supported("Potree compressed encoding"));
    }
    let msc = if m.scale != [0.0; 3] {
        m.scale
    } else {
        [1.0; 3]
    };
    ensure_finite3(m.offset, "off").and(ensure_finite3(msc, "sc"))?;
    let rmin = ensure_bounded_mm(m.bounding_box.min.map(|v| v * u), "min")?;
    let rmax = ensure_bounded_mm(m.bounding_box.max.map(|v| v * u), "max")?;
    req((0..3).all(|k| rmax[k] >= rmin[k]), "bbox max < min")?;
    let rsz = (0..3).fold(1e-6_f64, |a, k| a.max(rmax[k] - rmin[k]));
    let rsp = pos_or(m.spacing * u, (rsz / 128.0).max(1e-6));
    let (mut bpp, mut pos, mut rgb, mut norm) = (0_usize, None, None, None);
    let (mut hi, mut u16_ch) = (false, 0_usize);
    for a in &m.attributes {
        let (off, nm) = (bpp, a.name.trim().to_ascii_lowercase());
        let ty = a.r#type.trim().to_ascii_lowercase();
        bpp = bpp.saturating_add(a.size);
        let ch = 3 + usize::from(a.num_elements == 4 || nm == "rgba");
        let mx = a.max.iter().take(ch).any(|&v| v > 255.0);
        let known = matches!(
            nm.as_str(),
            "position" | "position_cartesian" | "rgb" | "rgba" | "normal" | "normals"
        );
        match (nm.as_str(), ty.as_str(), a.size) {
            ("position" | "position_cartesian", "int32" | "int", 12..) => pos = Some((off, 0_u8)),
            ("position" | "position_cartesian", "float" | "float32", 12..) => pos = Some((off, 1)),
            ("position" | "position_cartesian", "double" | "float64", 24..) => pos = Some((off, 2)),
            ("rgb" | "rgba", "uint16" | "ushort", s) if s >= ch * 2 => {
                (rgb, u16_ch, hi) = (Some((off, ch, true)), ch, mx)
            }
            ("rgb" | "rgba", "uint8" | "uchar", s) if s >= ch => {
                (rgb, u16_ch, hi) = (Some((off, ch, false)), 0, false)
            }
            ("normal" | "normals", "float" | "float32", 12..) => norm = Some((off, 1_u8)),
            ("normal" | "normals", "int8" | "char", 3..) => norm = Some((off, 3)),
            _ if known => return Err(Error::not_supported("Potree attribute")),
            _ => {}
        }
    }
    req(bpp > 0 && bpp <= 4096, "bad stride")?;
    let (po, pk) = pos.ok_or_else(|| Error::io("missing position"))?;
    let (mut pb, mut seen) = (ProtoCloud::default(), BTreeSet::from([0_u64]));
    let mut q = VecDeque::from([(0, m.hierarchy.first_chunk_size, rmin, rsz, 0, None, true)]);
    while let Some((co, cl, m0, s0, lv0, p0, al0)) = q.pop_front() {
        let ch = sub(hier, co, cl, REC_LEN)?;
        let (n_rec, mut loc) = (ch.len() / REC_LEN, vec![(m0, s0, lv0, p0, al0)]);
        for (ri, r) in ch.as_chunks::<REC_LEN>().0.iter().enumerate() {
            let &(mn, sz, lv, par, al) = loc.get(ri).ok_or_else(|| Error::io("disconnected"))?;
            let (nt, mask, np) = (r[0], r[1], u32::from_le_bytes(le(r, 2)));
            let (bo, bs) = (u64::from_le_bytes(le(r, 6)), u64::from_le_bytes(le(r, 14)));
            let room = al && lv <= MAX_DEPTH && pb.lod_size.len() < opt.max_nodes;
            if nt == 2 {
                sub(hier, bo, bs, REC_LEN)?;
                req(seen.insert(bo), "proxy cycle")?;
                if room && pb.coords.len() / 3 < opt.max_points {
                    q.push_back((bo, bs, mn, sz, lv, par, true));
                }
                continue;
            }
            req(nt <= 1 && bs == u64::from(np) * bpp as u64, "node")?;
            let (s_oct, cp, mut em) = (sub(oct, bo, bs, 0)?, pb.coords.len() / 3, None);
            if room && (np == 0 || cp < opt.max_points) {
                let idx = pb.lod_size.len();
                let tk = (np as usize).min(opt.max_points.saturating_sub(cp));
                for pt in s_oct[..tk * bpp].chunks_exact(bpp) {
                    let sc = if pk == 0 { msc } else { [1.0; 3] };
                    let d = vec3_le(pt, po, pk);
                    let xyz = [0, 1, 2].map(|k| (d[k] * sc[k] + m.offset[k]) * u);
                    pb.coords.extend(ensure_bounded_mm(xyz, "pt")?);
                    if let Some((ro, c, u16c)) = rgb {
                        let px = [0, 1, 2, 3].map(|k| match (k < c, u16c) {
                            (false, _) => 255,
                            (true, true) => u32::from(u16::from_le_bytes(le(pt, ro + k * 2))),
                            (true, false) => u32::from(pt[ro + k]),
                        });
                        hi |= u16c && px[..c].iter().any(|&v| v > 255);
                        pb.colors.extend(px);
                    }
                    if let Some((no, nk)) = norm {
                        pb.normals.extend(ensure_finite3(vec3_le(pt, no, nk), "n")?);
                    }
                }
                pb.lod_min.extend(mn);
                pb.lod_size.push(sz);
                pb.lod_spacing.push(rsp * 0.5_f64.powi(lv));
                pb.lod_level.push(lv);
                pb.lod_first.push(cp as i32);
                pb.lod_count.push(tk as i32);
                pb.lod_children.extend([-1; 8]);
                let slot =
                    par.and_then(|p| pb.lod_children[p * 8..][..8].iter_mut().find(|s| **s < 0));
                if let Some(s) = slot {
                    *s = idx as i32;
                }
                em = Some(idx);
            }
            let h = sz * 0.5;
            for o in (0..8_u8).filter(|o| mask & (1 << o) != 0) {
                req(loc.len() < n_rec, "child_mask overflow")?;
                let cm = [0, 1, 2].map(|k| mn[k] + if o & (4 >> k) != 0 { h } else { 0.0 });
                let ok = em.is_some() && lv < MAX_DEPTH;
                loc.push((cm, h, lv + 1, em, ok));
            }
        }
        req(loc.len() == n_rec, "trailing records")?;
    }
    req(!pb.coords.is_empty(), "empty Potree cloud")?;
    if hi {
        for c in pb.colors.as_chunks_mut::<4>().0 {
            c[..u16_ch].iter_mut().for_each(|v| *v >>= 8);
        }
    }
    let n = m.name;
    pb.name = if n.is_empty() { "potree".into() } else { n };
    pb.point_size = pos_or(opt.point_size, 3.0);
    Ok(PointCloud::from_proto(pb))
}

pub fn load_potree2_with<F>(e: &str, mb: &[u8], o: PotreeOptions, mut rd: F) -> Result<PointCloud>
where
    F: FnMut(&str) -> Result<Vec<u8>>,
{
    validate_bytes_len(mb.len(), e)?;
    let ms = core::str::from_utf8(mb).map_err(|x| Error::io(x.to_string()))?;
    let (hp, op) = potree2_sibling_paths(e).ok_or_else(|| Error::invalid(e))?;
    decode_potree2(ms, &rd(&hp)?, &rd(&op)?, o)
}
#[cfg(not(target_arch = "wasm32"))]
pub fn load_potree_path(p: &std::path::Path, opts: PotreeOptions) -> Result<PointCloud> {
    let j = p.join("metadata.json");
    let mp = if p.is_dir() { &j } else { p };
    let d = mp.parent().unwrap_or_else(|| ".".as_ref());
    let mb = std::fs::read(mp).map_err(|e| Error::io(e.to_string()))?;
    let rd = |r: &str| std::fs::read(d.join(r)).map_err(|e| Error::io(e.to_string()));
    load_potree2_with("metadata.json", &mb, opts, rd)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decodes_potree2_proxy_octree_mm_rgb_and_rejects_bad_offsets() {
        let meta = r#"{"version":"2.0","name":"scan","points":2,"hierarchy":{"firstChunkSize":44,"stepSize":1,"depth":1},"offset":[1,2,3],"scale":[0.001,0.001,0.001],"spacing":0.5,"boundingBox":{"min":[1,2,3],"max":[3,4,5]},"encoding":"DEFAULT","attributes":[{"name":"position","size":12,"numElements":3,"elementSize":4,"type":"int32"},{"name":"rgb","size":6,"numElements":3,"elementSize":2,"type":"uint16","max":[65535,65535,65535]}]}"#;
        let mut h = vec![0_u8; 66];
        (h[0], h[1], h[2], h[14]) = (0, 0x80, 1, 18);
        (h[22], h[24], h[28], h[36]) = (2, 1, 44, 22);
        (h[44], h[46], h[50], h[58]) = (1, 1, 18, 18);
        let mut o = [500_i32, 0, 0].map(i32::to_le_bytes).concat();
        o.extend([255_u8, 255, 128, 128, 0, 1]);
        o.extend([1500_i32, 1000, 2000].map(i32::to_le_bytes).concat());
        o.extend([0_u8, 0, 255, 255, 0, 0]);
        let c = decode_potree2(meta, &h, &o, PotreeOptions::default()).unwrap();
        assert!(c.has_lod() && c.lod_node_count() == 2 && c.lod_children(0)[0] == 1);
        assert_eq!(c.coords(), [1500., 2000., 3000., 2500., 3000., 5000.]);
        assert_eq!(c.colors(), [255, 128, 1, 255, 0, 255, 0, 255]);
        h[6..14].copy_from_slice(&999_u64.to_le_bytes());
        assert!(decode_potree2(meta, &h, &o, PotreeOptions::default()).is_err());
    }
}

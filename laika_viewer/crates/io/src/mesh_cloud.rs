//! Bounded Wavefront `.obj` mesh and `.xyz` (`x y z [r g b [nx ny nz]]`) point-cloud IO.

use crate::limits::validate_bytes_len;
use core::fmt::Write;
use laika_rs::{Geometry, Mesh, Point, PointCloud, Session, element::ElementGeometry};
use laika_viewer_doc::Document;
use laika_viewer_model::{Error, Result, ensure_bounded_mm, ensure_finite3};

const MAX_TEXT_LINES: usize = 15_000_000;
const MAX_FACE_VERTS: usize = 256;

/// Parse a Wavefront `.obj` string directly into `Mesh` without intermediate vertex/face vectors.
pub fn import_obj_str(text: &str) -> Result<Mesh> {
    validate_bytes_len(text.len(), "OBJ mesh")?;
    let mut mesh = Mesh::new();
    let mut proto_pt = Point::with_name(0.0, 0.0, 0.0, "");
    proto_pt.pointcolor.name = String::new();
    let (mut n_verts, mut n_faces) = (0_usize, 0_usize);
    for (line_no, raw) in text.lines().enumerate() {
        if line_no >= MAX_TEXT_LINES {
            return Err(Error::iteration_cap("OBJ line parser", MAX_TEXT_LINES));
        }
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut w = line.split_whitespace();
        match w.next() {
            Some("v") => {
                let [x, y, z] =
                    ensure_bounded_mm(parse_triple(&mut w, "OBJ vertex")?, "OBJ vertex")?;
                let mut pt = proto_pt.clone();
                pt[0] = x;
                pt[1] = y;
                pt[2] = z;
                mesh.add_vertex(pt, None);
                n_verts += 1;
            }
            Some("f") => {
                let mut face = Vec::with_capacity(4);
                for tok in w {
                    if face.len() >= MAX_FACE_VERTS {
                        return Err(Error::iteration_cap("OBJ polygon arity", MAX_FACE_VERTS));
                    }
                    let head = tok.split('/').next().unwrap_or("");
                    let idx = head
                        .parse::<i64>()
                        .map_err(|_| Error::io(format!("OBJ invalid face index `{tok}`")))?;
                    if idx == 0 {
                        return Err(Error::io("OBJ face index cannot be 0"));
                    }
                    let resolved = if idx > 0 {
                        idx - 1
                    } else {
                        (n_verts as i64) + idx
                    };
                    let vi = usize::try_from(resolved)
                        .ok()
                        .filter(|&i| i < n_verts)
                        .ok_or_else(|| Error::out_of_bounds("OBJ face index out of range"))?;
                    face.push(vi);
                }
                if face.len() >= 3 && mesh.add_face(face, None).is_some() {
                    n_faces += 1;
                }
            }
            _ => {}
        }
    }
    if n_faces == 0 {
        return Err(Error::io("OBJ contains no valid polygon faces"));
    }
    Ok(mesh)
}

/// Export all mesh/BRep/surface geometry in `Document` as a merged Wavefront `.obj` string.
pub fn export_document_obj(doc: &Document) -> String {
    let mut out = String::with_capacity(doc.records.len().saturating_mul(256).max(64));
    out.push_str("# Exported by Laika Viewer\n");
    let mut vertex_offset = 1_usize;

    for rec in &doc.records {
        let mesh_opt = match doc.session.get_object(&rec.guid) {
            Some(Geometry::Mesh(m)) => Some((**m).clone()),
            Some(Geometry::BRep(b)) => Some(b.mesh()),
            Some(Geometry::NurbsSurface(s)) => Some(s.mesh()),
            Some(Geometry::Element(e)) => match e.geometry() {
                ElementGeometry::Mesh(m) => Some(m.clone()),
                ElementGeometry::BRep(b) => Some(b.mesh()),
                ElementGeometry::None => None,
            },
            _ => None,
        };
        let Some(m0) = mesh_opt else {
            continue;
        };
        for (name, xf) in doc.placements(rec.id) {
            let mut m = m0.clone();
            m.transform(&xf);
            let (verts, faces) = m.to_vertices_and_faces();
            if faces.is_empty() {
                continue;
            }
            out.reserve(verts.len() * 32 + faces.len() * 24);
            let _ = writeln!(out, "o {name}");
            for p in &verts {
                let _ = writeln!(out, "v {} {} {}", p[0], p[1], p[2]);
            }
            for f in faces.iter().filter(|f| f.len() >= 3) {
                out.push('f');
                for &vi in f {
                    let _ = write!(out, " {}", vertex_offset + vi);
                }
                out.push('\n');
            }
            vertex_offset += verts.len();
        }
    }
    out
}

/// Parse an ASCII `.xyz` (`x y z [r g b [nx ny nz]]`) point cloud with LOD & bounds checks.
pub fn import_xyz_str(text: &str) -> Result<PointCloud> {
    validate_bytes_len(text.len(), "XYZ cloud")?;
    let est = (text.len() / 24).clamp(16, 262_144);
    let mut coords = Vec::with_capacity(est * 3);
    let (mut colors, mut normals) = (Vec::new(), Vec::new());
    for (line_no, raw) in text.lines().enumerate() {
        if line_no >= MAX_TEXT_LINES || coords.len() / 3 >= MAX_TEXT_LINES {
            return Err(Error::iteration_cap("XYZ line parser", MAX_TEXT_LINES));
        }
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut it = line.split_whitespace();
        let xyz = parse_triple(&mut it, "XYZ point")?;
        coords.extend(ensure_bounded_mm(xyz, "XYZ point")?);
        if let Some(rs) = it.next() {
            let (Some(gs), Some(bs)) = (it.next(), it.next()) else {
                return Err(Error::io(format!(
                    "XYZ line {}: incomplete RGB",
                    line_no + 1
                )));
            };
            let rgb = ensure_finite3(
                [
                    parse_num(rs, "r")?,
                    parse_num(gs, "g")?,
                    parse_num(bs, "b")?,
                ],
                "XYZ rgb",
            )?;
            let unit_rgb = (rs.contains('.') || gs.contains('.') || bs.contains('.'))
                && rgb.iter().all(|v| (0.0..=1.0).contains(v));
            let scale = if unit_rgb { 255.0 } else { 1.0 };
            let [r, g, b] = rgb.map(|v| (v * scale).round().clamp(0.0, 255.0) as i32);
            colors.extend([r, g, b, 255]);
            if let Some(nxs) = it.next() {
                let (Some(nys), Some(nzs)) = (it.next(), it.next()) else {
                    return Err(Error::io(format!(
                        "XYZ line {}: incomplete normal",
                        line_no + 1
                    )));
                };
                let n = ensure_finite3(
                    [
                        parse_num(nxs, "nx")?,
                        parse_num(nys, "ny")?,
                        parse_num(nzs, "nz")?,
                    ],
                    "XYZ normal",
                )?;
                normals.extend(normalize_or_zero(n));
            }
        }
    }
    let n_pts = coords.len() / 3;
    if n_pts == 0 {
        return Err(Error::io("XYZ file contains zero points"));
    }
    if colors.len() != n_pts * 4 {
        colors.clear();
    }
    if normals.len() != n_pts * 3 {
        normals.clear();
    }
    let mut cloud = PointCloud::from_coords(coords, colors, normals);
    cloud.point_size = 3.0;
    crate::potree::build_default_lod(&mut cloud);
    Ok(cloud)
}

/// Export a `PointCloud` to ASCII `.xyz` lines.
pub fn export_pointcloud_xyz(cloud: &PointCloud) -> String {
    laika_rs::file_xyz::write_xyz_to_string(cloud)
}

pub(crate) fn normalize_or_zero([x, y, z]: [f64; 3]) -> [f64; 3] {
    let len = (x * x + y * y + z * z).sqrt();
    if len > 1.0e-9 {
        [x / len, y / len, z / len]
    } else {
        [0.0, 0.0, 0.0]
    }
}

pub(crate) fn cloud_into_session(
    mut cloud: PointCloud,
    custom: Option<&str>,
    stem: &str,
    point_size: Option<f64>,
) -> Result<Session> {
    if let Some(n) = custom {
        cloud.name = n.to_owned();
    } else if !stem.is_empty() && (cloud.name.is_empty() || cloud.name == "my_pointcloud") {
        cloud.name = stem.to_owned();
    }
    if let Some(ps) = point_size.filter(|p| p.is_finite() && *p > 0.0) {
        cloud.point_size = ps;
    }
    let mut s = Session::new(stem);
    s.add_pointcloud(cloud, None)
        .ok_or_else(|| Error::invalid("point cloud is empty"))?;
    Ok(s)
}

pub(crate) fn apply_point_size(part: &mut Session, point_size: Option<f64>) {
    if let Some(ps) = point_size.filter(|p| p.is_finite() && *p > 0.0) {
        for geo in part.lookup.values_mut() {
            if let Geometry::PointCloud(rc) = geo
                && (rc.point_size - ps).abs() > 1.0e-9
            {
                std::rc::Rc::make_mut(rc).point_size = ps;
            }
        }
    }
}

fn parse_triple<'a>(it: &mut impl Iterator<Item = &'a str>, label: &str) -> Result<[f64; 3]> {
    let (Some(xs), Some(ys), Some(zs)) = (it.next(), it.next(), it.next()) else {
        return Err(Error::io(format!("{label}: expected 3 numbers")));
    };
    Ok([
        parse_num(xs, label)?,
        parse_num(ys, label)?,
        parse_num(zs, label)?,
    ])
}

fn parse_num(s: &str, name: &str) -> Result<f64> {
    s.parse::<f64>()
        .map_err(|_| Error::io(format!("invalid float `{s}` in {name}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obj_parser_rejects_out_of_range_face_indices_without_panicking() {
        assert!(import_obj_str("v 0 0 0\nv 10 0 0\nv 0 10 0\nf 1 2 99\n").is_err());
        let m = import_obj_str("v\t0 0 0\nv 100 0 0\nv 0 100 0\nf 1 2 3\n").unwrap();
        assert_eq!(m.number_of_faces(), 1);
    }

    #[test]
    fn xyz_parser_decodes_unit_and_byte_rgb_normals_and_builds_lod() {
        let unit =
            import_xyz_str("10 20 30 1.0 0.5 0.0 0 0 4\n40 50 60 0.0 1.0 0.0 0 2 0\n").unwrap();
        assert!(unit.has_lod() && unit.point_count() == 2 && unit.point_size == 3.0);
        assert_eq!(unit.colors().len(), 8);
        assert_eq!(unit.normals().len(), 6);
        let byte = import_xyz_str("1 2 3 200 100 50\n").unwrap();
        assert_eq!(byte.colors(), [200, 100, 50, 255]);
    }
}

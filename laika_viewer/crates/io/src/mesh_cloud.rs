//! Bounded Wavefront `.obj` mesh and `.xyz` (`x y z [r g b [nx ny nz]]`) point-cloud IO.

use crate::limits::validate_bytes_len;
use laika_rs::{Geometry, Mesh, Point, PointCloud, Session, element::ElementGeometry};
use laika_viewer_doc::Document;
use laika_viewer_model::{Error, Result, ensure_bounded_mm, ensure_finite3};

const MAX_TEXT_LINES: usize = 5_000_000;

/// Parse a Wavefront `.obj` string with hostile-index & finiteness checks (never panicking).
pub fn import_obj_str(text: &str) -> Result<Mesh> {
    validate_bytes_len(text.len(), "OBJ mesh")?;
    let (mut verts, mut faces) = (Vec::new(), Vec::new());
    for (line_no, raw) in text.lines().enumerate() {
        if line_no >= MAX_TEXT_LINES {
            return Err(Error::iteration_cap("OBJ line parser", MAX_TEXT_LINES));
        }
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("v ") {
            let [x, y, z] = ensure_bounded_mm(
                parse_triple(&mut rest.split_whitespace(), "OBJ vertex")?,
                "OBJ vertex",
            )?;
            verts.push(Point::new(x, y, z));
        } else if let Some(rest) = line.strip_prefix("f ") {
            let mut face = Vec::new();
            for tok in rest.split_whitespace() {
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
                    (verts.len() as i64) + idx
                };
                let vi = usize::try_from(resolved)
                    .ok()
                    .filter(|&i| i < verts.len())
                    .ok_or_else(|| Error::out_of_bounds("OBJ face index out of range"))?;
                face.push(vi);
            }
            if face.len() >= 3 {
                faces.push(face);
            }
        }
    }
    if faces.is_empty() {
        return Err(Error::io("OBJ contains no valid polygon faces"));
    }
    Ok(Mesh::from_vertices_and_faces(verts, faces))
}

/// Export all mesh/BRep/surface geometry in `Document` as a merged Wavefront `.obj` string.
pub fn export_document_obj(doc: &Document) -> String {
    let mut out = String::from("# Exported by Laika Viewer\n");
    let mut vertex_offset = 1_usize;
    let world = doc.session.world_xforms();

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
        let Some(mut m) = mesh_opt else {
            continue;
        };
        if let Some(xf) = world.get(&rec.guid) {
            m.transform(xf);
        }
        let (verts, faces) = m.to_vertices_and_faces();
        if faces.is_empty() {
            continue;
        }
        out.push_str(&format!("o {}\n", rec.name));
        for p in &verts {
            out.push_str(&format!("v {} {} {}\n", p[0], p[1], p[2]));
        }
        for f in faces.iter().filter(|f| f.len() >= 3) {
            out.push('f');
            for &vi in f {
                out.push_str(&format!(" {}", vertex_offset + vi));
            }
            out.push('\n');
        }
        vertex_offset += verts.len();
    }
    out
}

/// Parse an ASCII `.xyz` (`x y z [r g b [nx ny nz]]`) point cloud with LOD & bounds checks.
pub fn import_xyz_str(text: &str) -> Result<PointCloud> {
    validate_bytes_len(text.len(), "XYZ cloud")?;
    let (mut coords, mut colors, mut normals) = (Vec::new(), Vec::new(), Vec::new());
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
        let m = import_obj_str("v 0 0 0\nv 100 0 0\nv 0 100 0\nf 1 2 3\n").unwrap();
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

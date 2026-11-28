//! Bounded Wavefront `.obj` mesh and `.xyz` point-cloud import/export helpers.

use crate::limits::validate_bytes_len;
use laika_rs::{Geometry, Mesh, Point, PointCloud};
use laika_viewer_doc::Document;
use laika_viewer_model::{Error, Result, ensure_bounded_mm};

const MAX_TEXT_LINES: usize = 5_000_000;

/// Parse a Wavefront `.obj` string with hostile-index & finiteness checks (never panicking).
pub fn import_obj_str(text: &str) -> Result<Mesh> {
    validate_bytes_len(text.len(), "OBJ mesh")?;
    let mut verts: Vec<Point> = Vec::new();
    let mut faces: Vec<Vec<usize>> = Vec::new();

    for (line_no, raw) in text.lines().enumerate() {
        if line_no >= MAX_TEXT_LINES {
            return Err(Error::iteration_cap("OBJ line parser", MAX_TEXT_LINES));
        }
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("v ") {
            let mut it = rest.split_whitespace();
            let (Some(xs), Some(ys), Some(zs)) = (it.next(), it.next(), it.next()) else {
                return Err(Error::io(format!(
                    "OBJ line {}: incomplete vertex",
                    line_no + 1
                )));
            };
            let x = parse_num(xs, "OBJ v.x")?;
            let y = parse_num(ys, "OBJ v.y")?;
            let z = parse_num(zs, "OBJ v.z")?;
            let [x, y, z] = ensure_bounded_mm([x, y, z], "OBJ vertex")?;
            verts.push(Point::new(x, y, z));
        } else if let Some(rest) = line.strip_prefix("f ") {
            let mut face = Vec::new();
            for tok in rest.split_whitespace() {
                let head = tok.split('/').next().unwrap_or("");
                let idx = head
                    .parse::<i64>()
                    .map_err(|_| Error::io(format!("OBJ invalid face index `{tok}`")))?;
                let resolved = if idx > 0 {
                    (idx - 1) as isize
                } else if idx < 0 {
                    (verts.len() as isize) + (idx as isize)
                } else {
                    return Err(Error::io("OBJ face index cannot be 0"));
                };
                if resolved < 0 || (resolved as usize) >= verts.len() {
                    return Err(Error::out_of_bounds(format!(
                        "OBJ face index {idx} out of vertex range {}",
                        verts.len()
                    )));
                }
                face.push(resolved as usize);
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
        let Some(geo) = doc.session.get_object(&rec.guid) else {
            continue;
        };
        let mesh_opt = match geo {
            Geometry::Mesh(m) => Some((**m).clone()),
            Geometry::BRep(b) => Some(b.mesh()),
            Geometry::NurbsSurface(s) => Some(s.mesh()),
            Geometry::Element(e) => match e.geometry() {
                laika_rs::element::ElementGeometry::Mesh(m) => Some(m.clone()),
                laika_rs::element::ElementGeometry::BRep(b) => Some(b.mesh()),
                laika_rs::element::ElementGeometry::None => None,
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
        for f in &faces {
            if f.len() >= 3 {
                out.push('f');
                for &vi in f {
                    out.push_str(&format!(" {}", vertex_offset + vi));
                }
                out.push('\n');
            }
        }
        vertex_offset += verts.len();
    }
    out
}

/// Parse an ASCII `.xyz` (`x y z [r g b]`) point cloud with hostile-input bounds checks.
pub fn import_xyz_str(text: &str) -> Result<PointCloud> {
    validate_bytes_len(text.len(), "XYZ cloud")?;
    let mut pts = Vec::new();
    for (line_no, raw) in text.lines().enumerate() {
        if line_no >= MAX_TEXT_LINES {
            return Err(Error::iteration_cap("XYZ line parser", MAX_TEXT_LINES));
        }
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut it = line.split_whitespace();
        let (Some(xs), Some(ys), Some(zs)) = (it.next(), it.next(), it.next()) else {
            return Err(Error::io(format!(
                "XYZ line {}: expected x y z",
                line_no + 1
            )));
        };
        let [x, y, z] = ensure_bounded_mm(
            [
                parse_num(xs, "x")?,
                parse_num(ys, "y")?,
                parse_num(zs, "z")?,
            ],
            "XYZ point",
        )?;
        pts.push(Point::new(x, y, z));
    }
    if pts.is_empty() {
        return Err(Error::io("XYZ file contains zero points"));
    }
    let mut cloud = PointCloud::default();
    for p in &pts {
        cloud.add_point(p);
    }
    Ok(cloud)
}

/// Export a `PointCloud` to ASCII `.xyz` lines.
pub fn export_pointcloud_xyz(cloud: &PointCloud) -> String {
    laika_rs::file_xyz::write_xyz_to_string(cloud)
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
        let bad = "v 0 0 0\nv 10 0 0\nv 0 10 0\nf 1 2 99\n";
        assert!(import_obj_str(bad).is_err());

        let ok = "v 0 0 0\nv 100 0 0\nv 0 100 0\nf 1 2 3\n";
        let m = import_obj_str(ok).unwrap();
        assert_eq!(m.number_of_faces(), 1);
    }
}

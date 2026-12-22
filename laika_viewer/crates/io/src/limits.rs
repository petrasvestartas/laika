//! Hostile-input byte, object-count, and coordinate finiteness gates (`AGENTS.md`).

use laika_rs::element::ElementGeometry;
use laika_rs::{BRep, Geometry, NurbsSurface, Session};
use laika_viewer_model::{Error, MAX_COORD_MM, Result, ensure_bounded_mm};

/// Maximum input payload accepted by `laika-viewer-io` (`512 MiB`).
pub const MAX_FILE_BYTES: usize = 512 * 1024 * 1024;

/// Maximum live object count accepted in a single decoded `Session`.
pub const MAX_SCENE_OBJECTS: usize = 500_000;

/// Reject payloads larger than `MAX_FILE_BYTES` before allocating decode structures.
pub fn validate_bytes_len(len: usize, label: &str) -> Result<()> {
    if len > MAX_FILE_BYTES {
        return Err(Error::out_of_bounds(format!(
            "{label} ({len} bytes) exceeds MAX_FILE_BYTES ({MAX_FILE_BYTES})"
        )));
    }
    Ok(())
}

/// Validate object count, world transforms, and inner geometry coordinates on a decoded `Session`.
pub fn validate_session(session: &Session) -> Result<()> {
    let guids = session.order();
    if guids.len() > MAX_SCENE_OBJECTS {
        return Err(Error::out_of_bounds(format!(
            "session object count ({}) exceeds cap ({MAX_SCENE_OBJECTS})",
            guids.len()
        )));
    }
    for (_, xf) in session.world_xforms() {
        for v in xf.m {
            if !v.is_finite() || v.abs() > MAX_COORD_MM * 10.0 {
                return Err(Error::non_finite("Session world transform entry"));
            }
        }
    }
    for geo in session.lookup.values() {
        validate_geometry(geo)?;
    }
    Ok(())
}

fn validate_geometry(geo: &Geometry) -> Result<()> {
    let chk = |xyz: [f64; 3]| -> Result<()> {
        ensure_bounded_mm(xyz, "Session geometry")?;
        Ok(())
    };
    match geo {
        Geometry::Point(p) => chk([p[0], p[1], p[2]])?,
        Geometry::Line(l) => {
            let (s, e) = (l.start(), l.end());
            chk([s[0], s[1], s[2]])?;
            chk([e[0], e[1], e[2]])?;
        }
        Geometry::Polyline(pl) => {
            for &c in pl.coords.as_chunks::<3>().0 {
                chk(c)?;
            }
        }
        Geometry::Mesh(m) => {
            for p in m.vertex.values() {
                chk([p.x, p.y, p.z])?;
            }
        }
        Geometry::PointCloud(pc) => {
            let raw = pc.coords();
            // Sample a huge cloud evenly instead of testing every point.
            let step = ((raw.len() / 3) / 65_536).max(1);
            for &c in raw.as_chunks::<3>().0.iter().step_by(step) {
                chk(c)?;
            }
        }
        Geometry::NurbsCurve(nc) => {
            for i in 0..nc.cv_count() {
                if let Some((wx, wy, wz, w)) = nc.get_cv_4d(i) {
                    if !w.is_finite() {
                        return Err(Error::non_finite("NURBS curve weight"));
                    }
                    let iw = if w.abs() > 1.0e-12 { 1.0 / w } else { 1.0 };
                    chk([wx * iw, wy * iw, wz * iw])?;
                }
            }
        }
        Geometry::NurbsSurface(ns) => validate_srf(ns)?,
        Geometry::BRep(br) => validate_brep(br)?,
        Geometry::Element(el) => match el.geometry() {
            ElementGeometry::Mesh(m) => {
                for p in m.vertex.values() {
                    chk([p.x, p.y, p.z])?;
                }
            }
            ElementGeometry::BRep(br) => validate_brep(br)?,
            ElementGeometry::None => {}
        },
        Geometry::Plane(pl) => {
            let o = pl.origin();
            chk([o[0], o[1], o[2]])?;
        }
        Geometry::OBB(obb) => chk([obb.center[0], obb.center[1], obb.center[2]])?,
    }
    Ok(())
}

fn validate_srf(ns: &NurbsSurface) -> Result<()> {
    for i in 0..ns.cv_count(0) {
        for j in 0..ns.cv_count(1) {
            if let Some((wx, wy, wz, w)) = ns.get_cv_4d(i, j) {
                if !w.is_finite() {
                    return Err(Error::non_finite("NURBS surface weight"));
                }
                let iw = if w.abs() > 1.0e-12 { 1.0 / w } else { 1.0 };
                ensure_bounded_mm([wx * iw, wy * iw, wz * iw], "NURBS surface CV")?;
            }
        }
    }
    Ok(())
}

fn validate_brep(br: &BRep) -> Result<()> {
    for v in &br.m_vertices {
        ensure_bounded_mm([v.point[0], v.point[1], v.point[2]], "BRep vertex")?;
    }
    for s in &br.m_surfaces {
        validate_srf(s)?;
    }
    Ok(())
}

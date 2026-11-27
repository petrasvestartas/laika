//! CAD coordinate expression parser supporting `CPlane`-local (`100,200,0`), world
//! (`w100,200,0`), relative (`@50,-20,0`), and polar (`@120<45`) entry.

use crate::cplane::CPlane;
use laika_viewer_model::{Error, Result, ensure_bounded_mm, ensure_finite};

/// Parsed CAD coordinate token before resolving against the active `CPlane` and last point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CoordInput {
    Local([f64; 3]),
    World([f64; 3]),
    Relative([f64; 3]),
    Polar {
        radius_mm: f64,
        angle_deg: f64,
        z_mm: f64,
    },
}

/// Parse a compact CAD coordinate token (`x,y[,z]`, `wx,y[,z]`, `@dx,dy[,dz]`, `[@]r<deg[,z]`).
pub fn parse_coord(token: &str) -> Result<CoordInput> {
    let s = token.trim();
    if s.is_empty() {
        return Err(Error::invalid("empty coordinate expression"));
    }
    let (relative, body) = if let Some(rest) = s.strip_prefix('@') {
        (true, rest)
    } else {
        (false, s)
    };
    let (world, body) = if !relative {
        if let Some(rest) = body.strip_prefix('w').or_else(|| body.strip_prefix('W')) {
            (true, rest)
        } else {
            (false, body)
        }
    } else {
        (false, body)
    };

    if let Some((r_str, rest)) = body.split_once('<') {
        let radius_mm = parse_f64(r_str, "polar radius")?;
        let (ang_str, z_mm) = match rest.split_once(',') {
            Some((a, z)) => (a, parse_f64(z, "polar z")?),
            None => (rest, 0.0),
        };
        let angle_deg = parse_f64(ang_str, "polar angle")?;
        return Ok(CoordInput::Polar {
            radius_mm,
            angle_deg,
            z_mm,
        });
    }

    let parts: Vec<&str> = body.split(',').collect();
    if !(2..=3).contains(&parts.len()) {
        return Err(Error::invalid(format!(
            "coordinate `{token}` must be x,y[,z] or r<deg"
        )));
    }
    let x = parse_f64(parts[0], "x")?;
    let y = parse_f64(parts[1], "y")?;
    let z = if parts.len() == 3 {
        parse_f64(parts[2], "z")?
    } else {
        0.0
    };
    let xyz = ensure_bounded_mm([x, y, z], "coord")?;
    if relative {
        Ok(CoordInput::Relative(xyz))
    } else if world {
        Ok(CoordInput::World(xyz))
    } else {
        Ok(CoordInput::Local(xyz))
    }
}

/// Evaluate `CoordInput` into world millimetres using `cplane` and optional `last_world_mm`.
pub fn resolve_coord(
    input: CoordInput,
    cplane: &CPlane,
    last_world_mm: Option<[f64; 3]>,
) -> Result<[f64; 3]> {
    let base = last_world_mm.unwrap_or(cplane.origin_mm);
    let world = match input {
        CoordInput::World(w) => w,
        CoordInput::Local(uvw) => cplane.local_to_world(uvw),
        CoordInput::Relative(duvw) => {
            let local_base = cplane.world_to_local(base);
            cplane.local_to_world([
                local_base[0] + duvw[0],
                local_base[1] + duvw[1],
                local_base[2] + duvw[2],
            ])
        }
        CoordInput::Polar {
            radius_mm,
            angle_deg,
            z_mm,
        } => {
            let (s, c) = angle_deg.to_radians().sin_cos();
            let local_base = if last_world_mm.is_some() {
                cplane.world_to_local(base)
            } else {
                [0.0; 3]
            };
            cplane.local_to_world([
                local_base[0] + radius_mm * c,
                local_base[1] + radius_mm * s,
                local_base[2] + z_mm,
            ])
        }
    };
    ensure_bounded_mm(world, "resolved_coord")
}

fn parse_f64(raw: &str, name: &str) -> Result<f64> {
    let val = raw
        .trim()
        .parse::<f64>()
        .map_err(|_| Error::invalid(format!("invalid number `{raw}` for {name}")))?;
    ensure_finite(val, name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_world_relative_and_polar_coordinates_accurately() {
        let mut cp = CPlane::world_xy();
        cp.origin_mm = [1_000.0, 2_000.0, 0.0];

        let w = resolve_coord(parse_coord("w50,60,70").unwrap(), &cp, None).unwrap();
        assert_eq!(w, [50.0, 60.0, 70.0]);

        let loc = resolve_coord(parse_coord("100,50").unwrap(), &cp, None).unwrap();
        assert_eq!(loc, [1_100.0, 2_050.0, 0.0]);

        let pol = resolve_coord(parse_coord("@100<90").unwrap(), &cp, Some(loc)).unwrap();
        assert!((pol[0] - 1_100.0).abs() < 1.0e-9);
        assert!((pol[1] - 2_150.0).abs() < 1.0e-9);
    }
}

//! Pure `laika_rs` NURBS surfacing algorithms (`align_and_loft`, `sweep1`, `sweep2`,
//! Coons/Gordon `network_surface`, and finite-CV validation).

use laika_rs::{NurbsCurve, NurbsSurface, Point, Primitives, Vector, Xform};
use laika_viewer_model::{Error, Result};

fn has_finite_cvs(srf: &NurbsSurface) -> bool {
    for i in 0..srf.cv_count(0) {
        for j in 0..srf.cv_count(1) {
            let Some(cv) = srf.get_cv(i, j) else {
                return false;
            };
            if !cv[0].is_finite() || !cv[1].is_finite() || !cv[2].is_finite() {
                return false;
            }
        }
    }
    true
}

pub fn check_valid_surface(srf: NurbsSurface, what: &str) -> Result<NurbsSurface> {
    let has_cvs = srf.is_valid() && srf.cv_count(0) > 0 && srf.cv_count(1) > 0;
    if !has_cvs || !has_finite_cvs(&srf) {
        let message = format!("could not build valid `{what}` NURBS surface");
        return Err(Error::invalid(message));
    }
    Ok(srf)
}

pub fn align_and_loft(
    raw_sections: &[NurbsCurve],
    closed: bool,
    degree: usize,
) -> Result<NurbsSurface> {
    if raw_sections.len() < 2 || (closed && raw_sections.len() < 3) {
        return Err(Error::invalid(
            "loft requires >= 2 curves (>= 3 when closed)",
        ));
    }
    let mut sections = raw_sections.to_vec();
    let is_closed = sections[0].is_closed();
    if sections.iter().any(|c| c.is_closed() != is_closed) {
        return Err(Error::invalid("loft curves must be all open or all closed"));
    }
    for idx in 1..sections.len() {
        let (before, after) = sections.split_at_mut(idx);
        let (prev, cur) = (&before[idx - 1], &mut after[0]);
        if is_closed {
            if let (Some(a), Some(b)) = (
                loop_normal(&prev.divide_by_count(32, false).0),
                loop_normal(&cur.divide_by_count(32, false).0),
            ) && a.dot(&b) < 0.0
            {
                let _ = cur.reverse();
            }
            let _ = cur.change_closed_curve_seam(cur.closest_parameter(&prev.point_at_start()));
        } else {
            let (s0, e0) = (prev.point_at_start(), prev.point_at_end());
            let (s1, e1) = (cur.point_at_start(), cur.point_at_end());
            if s1.distance(&e0, None) + e1.distance(&s0, None)
                < s1.distance(&s0, None) + e1.distance(&e0, None)
            {
                let _ = cur.reverse();
            }
        }
        cur.set_domain(0.0, 1.0);
    }
    if closed {
        sections.push(sections[0].clone());
    }
    let deg = degree.clamp(1, (sections.len() - 1).min(5));
    check_valid_surface(Primitives::create_loft(&sections, deg), "loft")
}

pub fn sweep1(rail: &NurbsCurve, profiles: &[NurbsCurve]) -> Result<NurbsSurface> {
    if profiles.is_empty() {
        return Err(Error::invalid("sweep1 requires 1 rail and >= 1 profile"));
    }
    let mut placed = Vec::with_capacity(profiles.len());
    for prof in profiles {
        let mut pts = prof.divide_by_count(32, true).0;
        if prof.is_closed() {
            pts.pop();
        }
        let n = pts.len().max(1) as f64;
        let (mut sx, mut sy, mut sz) = (0.0, 0.0, 0.0);
        for p in &pts {
            (sx, sy, sz) = (sx + p[0], sy + p[1], sz + p[2]);
        }
        let t = rail.closest_parameter(&Point::new(sx / n, sy / n, sz / n));
        let fr = rail.perpendicular_plane_at(t, false);
        let loc = Xform::world_to_frame(&fr.origin(), &fr.x_axis(), &fr.y_axis(), &fr.z_axis());
        placed.push((t, prof.transformed(&loc)));
    }
    placed.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (stations, locals): (Vec<f64>, Vec<NurbsCurve>) = placed.into_iter().unzip();
    let shared = if locals.len() == 1 {
        locals
    } else {
        // Reading the rows back from a loft gives every profile the same degree and knots.
        let loft = Primitives::create_loft(&locals, 1);
        let mut rows = Vec::with_capacity(locals.len());
        for v in loft.get_nurbsknots(1).iter().take(locals.len()) {
            if let Some(row) = loft.iso_curve(0, *v) {
                rows.push(row);
            }
        }
        if rows.len() != locals.len() {
            return Err(Error::invalid("sweep1 profiles incompatible"));
        }
        rows
    };
    let cnt = (rail.span_count() * 2 + 1).clamp(5, 160);
    let mut params = rail.divide_by_count(cnt + 1, true).1;
    let (t0, t1) = rail.domain();
    let near = 1.0e-6 * (t1 - t0).abs().max(1.0);
    params.retain(|t| stations.iter().all(|s| (t - s).abs() > near));
    params.extend_from_slice(&stations);
    params.sort_by(f64::total_cmp);
    params.dedup_by(|a, b| (*a - *b).abs() <= near);
    let mut sections = Vec::with_capacity(params.len());
    for t in params {
        let up = stations.partition_point(|s| *s < t);
        let mut sec = match up {
            0 => shared[0].clone(),
            n if n >= stations.len() => shared[stations.len() - 1].clone(),
            n => {
                let gap = (stations[n] - stations[n - 1]).max(1.0e-12);
                blend_curves(&shared[n - 1], &shared[n], (t - stations[n - 1]) / gap)
            }
        };
        sec.transform(&Xform::to_frame(&rail.perpendicular_plane_at(t, false)));
        sections.push(sec);
    }
    check_valid_surface(
        Primitives::create_loft(&sections, 3.min(sections.len() - 1)),
        "sweep1",
    )
}

pub fn sweep2(
    rail1: &NurbsCurve,
    rail2: &NurbsCurve,
    shapes: &[NurbsCurve],
) -> Result<NurbsSurface> {
    if shapes.is_empty() {
        return Err(Error::invalid("sweep2 requires 2 rails and >= 1 shape"));
    }
    let mut r2 = rail2.clone();
    if r2.point_at_start().distance(&rail1.point_at_end(), None)
        < r2.point_at_start().distance(&rail1.point_at_start(), None)
    {
        let _ = r2.reverse();
    }
    let dist_to = |pt: &Point, rail: &NurbsCurve| {
        pt.distance(&rail.point_at(rail.closest_parameter(pt)), None)
    };
    let mut oriented = shapes.to_vec();
    for shape in &mut oriented {
        let start = shape.point_at_start();
        if dist_to(&start, &r2) < dist_to(&start, rail1) {
            let _ = shape.reverse();
        }
    }
    check_valid_surface(Primitives::create_sweep2(rail1, &r2, &oriented), "sweep2")
}

pub fn network_surface(input: &[NurbsCurve]) -> Result<NurbsSurface> {
    if !(4..=32).contains(&input.len()) {
        return Err(Error::invalid("network surface requires 4..=32 curves"));
    }
    if input.len() == 4 {
        let coons = Primitives::create_edge(&input[0], &input[1], &input[2], &input[3]);
        if coons.is_valid() && coons.cv_count(0) >= 2 && coons.cv_count(1) >= 2 {
            return check_valid_surface(coons, "network");
        }
    }
    let mut all_pts = Vec::new();
    for curve in input {
        all_pts.extend((0..curve.cv_count()).filter_map(|i| curve.get_cv(i)));
    }
    let (tol, n) = (1.0e-3 * pts_diag(&all_pts), input.len());
    let mut cross = vec![vec![None; n]; n];
    for i in 0..n {
        for j in (i + 1)..n {
            let (s, t) = input[i].closest_parameters_curve(&input[j]);
            if input[i].point_at(s).distance(&input[j].point_at(t), None) <= tol {
                cross[i][j] = Some(s);
                cross[j][i] = Some(t);
            }
        }
    }
    let mut side: Vec<Option<bool>> = vec![None; n];
    side[0] = Some(false);
    let mut q = vec![0_usize];
    while let Some(i) = q.pop() {
        for j in (0..n).filter(|&j| cross[i][j].is_some()) {
            match side[j] {
                None => {
                    side[j] = side[i].map(|b| !b);
                    q.push(j);
                }
                Some(b) if Some(b) == side[i] => {
                    return Err(Error::invalid("same-family curves cross"));
                }
                _ => {}
            }
        }
    }
    if side.iter().any(Option::is_none) {
        return Err(Error::invalid("network curves need 2 directions"));
    }
    let mut us: Vec<usize> = (0..n).filter(|&i| side[i] == Some(false)).collect();
    let vs: Vec<usize> = (0..n).filter(|&i| side[i] == Some(true)).collect();
    let mut all_cross = us.len() >= 2 && vs.len() >= 2;
    for &i in &us {
        for &j in &vs {
            all_cross &= cross[i][j].is_some();
        }
    }
    if !all_cross {
        return Err(Error::invalid("every U curve must intersect every V curve"));
    }
    let v0 = vs[0];
    us.sort_by(|&a, &b| {
        cross[v0][a]
            .unwrap_or(0.0)
            .total_cmp(&cross[v0][b].unwrap_or(0.0))
    });
    let u_crvs: Vec<NurbsCurve> = us.iter().map(|&i| input[i].clone()).collect();
    align_and_loft(&u_crvs, false, 3)
}

fn blend_curves(a: &NurbsCurve, b: &NurbsCurve, s: f64) -> NurbsCurve {
    let mut out = a.clone();
    for i in 0..a.cv_count() {
        if let (Some(p), Some(q)) = (a.get_cv_4d(i), b.get_cv_4d(i)) {
            let m = |x: f64, y: f64| x + (y - x) * s;
            out.set_cv_4d(i, m(p.0, q.0), m(p.1, q.1), m(p.2, q.2), m(p.3, q.3));
        }
    }
    out
}

fn loop_normal(pts: &[Point]) -> Option<Vector> {
    let mut sum = [0.0; 3];
    for (i, a) in pts.iter().enumerate() {
        let b = &pts[(i + 1) % pts.len()];
        sum[0] += (a[1] - b[1]) * (a[2] + b[2]);
        sum[1] += (a[2] - b[2]) * (a[0] + b[0]);
        sum[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let (len, d) = (
        (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt(),
        pts_diag(pts),
    );
    let encloses_area = len > 1.0e-12 * d * d;
    if !encloses_area {
        return None;
    }
    Some(Vector::new(sum[0] / len, sum[1] / len, sum[2] / len))
}

fn pts_diag(pts: &[Point]) -> f64 {
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for p in pts {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    ((hi[0] - lo[0]).powi(2) + (hi[1] - lo[1]).powi(2) + (hi[2] - lo[2]).powi(2))
        .sqrt()
        .max(1.0)
}

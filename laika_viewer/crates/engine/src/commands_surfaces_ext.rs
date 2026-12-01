//! Extended NURBS surface commands (`surface.loft`, `surface.sweep1`, `surface.sweep2`,
//! `surface.network`, `surface.four_points`, and selected-curve `surface.revolve`).

use crate::commands_edit::target_ids;
use crate::commands_nurbs;
use crate::commands_solids::{opt_vec3, req_vec3};
use crate::spec::{CommandOutput, ParamSpec};
use crate::surfacing_ext::{align_and_loft, check_valid_surface, network_surface, sweep1, sweep2};
use laika_rs::{NurbsCurve, NurbsSurface, Point, Primitives};
use laika_viewer_doc::Document;
use laika_viewer_model::{Error, Result, ensure_finite};
use serde_json::{Value, json};

pub const P_LOFT: &[ParamSpec] = &[
    ParamSpec::opt("style", "string", "smooth | straight | open | closed"),
    ParamSpec::opt("degree", "u64", "V-direction degree (1..=5, default 3)"),
    ParamSpec::opt(
        "closed",
        "bool",
        "Close loft smoothly back to first section",
    ),
];

pub const P_FOUR_PTS: &[ParamSpec] = &[
    ParamSpec::req("p0", "vec3", "Corner 1 [x,y,z] mm"),
    ParamSpec::req("p1", "vec3", "Corner 2 [x,y,z] mm"),
    ParamSpec::req("p2", "vec3", "Corner 3 [x,y,z] mm"),
    ParamSpec::req("p3", "vec3", "Corner 4 [x,y,z] mm"),
];

pub const P_REVOLVE_EXT: &[ParamSpec] = &[
    ParamSpec::opt("origin", "vec3", "Axis start or base center [x,y,z] mm"),
    ParamSpec::opt(
        "axis_end",
        "vec3",
        "Axis end [x,y,z] mm (for selected curves)",
    ),
    ParamSpec::opt(
        "radius",
        "f64",
        "Outer profile radius (mm, when no curve selected)",
    ),
    ParamSpec::opt(
        "height",
        "f64",
        "Height along Z (mm, when no curve selected)",
    ),
    ParamSpec::opt("angle_deg", "f64", "Revolution angle in degrees (0, 360]"),
];

pub fn cmd_surface_loft(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let curves = selected_curves(doc, args, 2, "surface.loft")?;
    let style = args
        .get("style")
        .and_then(Value::as_str)
        .unwrap_or("smooth")
        .to_ascii_lowercase();
    let closed = args
        .get("closed")
        .and_then(Value::as_bool)
        .unwrap_or(style == "closed");
    let deg = match style.as_str() {
        "straight" => 1,
        "smooth" | "open" | "closed" => {
            args.get("degree").and_then(Value::as_u64).unwrap_or(3) as usize
        }
        other => return Err(Error::invalid(format!("unknown loft style `{other}`"))),
    };
    let srf = align_and_loft(&curves, closed, deg)?;
    let id = doc.add_nurbs_surface(srf, "LoftSurface")?;
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "surface.loft".to_owned(),
        message: format!(
            "Lofted {} curves into NURBS Surface #{}",
            curves.len(),
            id.0
        ),
        created: vec![id],
        data: json!({ "id": id.0, "sections": curves.len(), "closed": closed }),
    })
}

pub fn cmd_surface_sweep1(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let curves = selected_curves(doc, args, 2, "surface.sweep1")?;
    let srf = sweep1(&curves[0], &curves[1..])?;
    let id = doc.add_nurbs_surface(srf, "Sweep1Surface")?;
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "surface.sweep1".to_owned(),
        message: format!(
            "Swept {} profile(s) along rail into #{}",
            curves.len() - 1,
            id.0
        ),
        created: vec![id],
        data: json!({ "id": id.0, "profiles": curves.len() - 1 }),
    })
}

pub fn cmd_surface_sweep2(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let curves = selected_curves(doc, args, 3, "surface.sweep2")?;
    let srf = sweep2(&curves[0], &curves[1], &curves[2..])?;
    let id = doc.add_nurbs_surface(srf, "Sweep2Surface")?;
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "surface.sweep2".to_owned(),
        message: format!(
            "Swept {} shape(s) along 2 rails into #{}",
            curves.len() - 2,
            id.0
        ),
        created: vec![id],
        data: json!({ "id": id.0, "shapes": curves.len() - 2 }),
    })
}

pub fn cmd_surface_network(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let curves = selected_curves(doc, args, 4, "surface.network")?;
    let srf = network_surface(&curves)?;
    let id = doc.add_nurbs_surface(srf, "NetworkSurface")?;
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "surface.network".to_owned(),
        message: format!(
            "Built NURBS Network Surface #{} from {} curves",
            id.0,
            curves.len()
        ),
        created: vec![id],
        data: json!({ "id": id.0, "curves": curves.len() }),
    })
}

pub fn cmd_surface_four_points(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let corners = [
        req_vec3(args, "p0")?,
        req_vec3(args, "p1")?,
        req_vec3(args, "p2")?,
        req_vec3(args, "p3")?,
    ]
    .map(|v| Point::new(v[0], v[1], v[2]));
    let [a, b, c, d] = &corners;
    let area2 = (c - a).cross(&(d - b)).magnitude();
    let size = [b, c, d]
        .iter()
        .map(|p| p.distance(a, None))
        .fold(1.0_f64, f64::max);
    if area2 <= 1.0e-12 * size * size {
        return Err(Error::invalid("the 4 corner points enclose zero area"));
    }
    let pts = [a.clone(), d.clone(), b.clone(), c.clone()];
    let raw = NurbsSurface::create(false, false, 1, 1, 2, 2, &pts)
        .map_err(|e| Error::invalid(format!("4-point patch failed: {e}")))?;
    let srf = check_valid_surface(raw, "four_points")?;
    let id = doc.add_nurbs_surface(srf, "Patch4Pt")?;
    doc.selection.select_single(id, None);
    Ok(CommandOutput {
        command_id: "surface.four_points".to_owned(),
        message: format!("Created 4-Point NURBS Surface #{}", id.0),
        created: vec![id],
        data: json!({ "id": id.0 }),
    })
}

pub fn cmd_surface_revolve_ext(doc: &mut Document, args: &Value) -> Result<CommandOutput> {
    let profiles: Vec<NurbsCurve> = target_ids(doc, args)
        .into_iter()
        .filter_map(|id| doc.world_nurbs_curve(id))
        .collect();
    if profiles.is_empty() && args.get("radius").is_some() && args.get("height").is_some() {
        return commands_nurbs::cmd_surface_revolve(doc, args);
    }
    if profiles.is_empty() {
        return Err(Error::invalid(
            "select a profile curve (or pass `radius` and `height`) for `surface.revolve`",
        ));
    }
    let a0 = opt_vec3(args, "origin", [0.0, 0.0, 0.0])?;
    let a1 = opt_vec3(args, "axis_end", [a0[0], a0[1], a0[2] + 100.0])?;
    let start = Point::new(a0[0], a0[1], a0[2]);
    let axis = &Point::new(a1[0], a1[1], a1[2]) - &start;
    if axis.magnitude() <= 1.0e-9 {
        return Err(Error::invalid("revolve axis start and end must differ"));
    }
    let deg = args
        .get("angle_deg")
        .or_else(|| args.get("radius"))
        .and_then(Value::as_f64)
        .unwrap_or(360.0);
    ensure_finite(deg, "angle_deg")?;
    if !(deg > 0.0 && deg <= 360.0) {
        return Err(Error::out_of_bounds(
            "revolve `angle_deg` must be in (0, 360]",
        ));
    }
    let mut created = Vec::with_capacity(profiles.len());
    for prof in &profiles {
        let raw = Primitives::create_revolve(prof, &start, &axis, deg.to_radians());
        let srf = check_valid_surface(raw, "revolve")?;
        created.push(doc.add_nurbs_surface(srf, "RevolvedSurface")?);
    }
    doc.selection.selected.clone_from(&created);
    Ok(CommandOutput {
        command_id: "surface.revolve".to_owned(),
        message: format!("Revolved {} profile(s) by {deg} deg", created.len()),
        created,
        data: json!({ "angle_deg": deg }),
    })
}

fn selected_curves(
    doc: &Document,
    args: &Value,
    min_count: usize,
    cmd_name: &str,
) -> Result<Vec<NurbsCurve>> {
    let curves: Vec<NurbsCurve> = target_ids(doc, args)
        .into_iter()
        .filter_map(|id| doc.world_nurbs_curve(id))
        .collect();
    if curves.len() < min_count {
        return Err(Error::invalid(format!(
            "`{cmd_name}` requires at least {min_count} selected curves ({} found)",
            curves.len()
        )));
    }
    Ok(curves)
}

//! Embedded WGSL shader sources validated by `naga` on every test run.

pub const MESH_WGSL: &str = include_str!("shaders/mesh.wgsl");
pub const RIBBON_WGSL: &str = include_str!("shaders/ribbon.wgsl");
pub const POINT_WGSL: &str = include_str!("shaders/point.wgsl");
pub const GRID_WGSL: &str = include_str!("shaders/grid.wgsl");
pub const GIZMO_WGSL: &str = include_str!("shaders/gizmo.wgsl");
pub const PICK_WGSL: &str = include_str!("shaders/pick.wgsl");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_six_wgsl_shaders_parse_cleanly_under_naga() {
        for (name, src) in [
            ("mesh.wgsl", MESH_WGSL),
            ("ribbon.wgsl", RIBBON_WGSL),
            ("point.wgsl", POINT_WGSL),
            ("grid.wgsl", GRID_WGSL),
            ("gizmo.wgsl", GIZMO_WGSL),
            ("pick.wgsl", PICK_WGSL),
        ] {
            let module = naga::front::wgsl::parse_str(src)
                .unwrap_or_else(|e| panic!("{name} failed WGSL parse: {}", e.emit_to_string(src)));
            assert!(
                !module.entry_points.is_empty(),
                "{name} has no entry points"
            );
        }
    }
}

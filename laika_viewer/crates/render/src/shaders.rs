//! Embedded WGSL shader sources composed from shared headers (`common.wgsl`, `ribbon_aa.wgsl`)
//! and validated against `naga` across all studio passes.

pub const MESH_WGSL: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/pull.wgsl"),
    include_str!("shaders/mesh.wgsl"),
);
pub const RIBBON_WGSL: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/ribbon_aa.wgsl"),
    include_str!("shaders/ribbon.wgsl"),
);
pub const POINT_WGSL: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/point.wgsl"),
);
pub const GRID_WGSL: &str = include_str!("shaders/grid.wgsl");
pub const GIZMO_WGSL: &str = include_str!("shaders/gizmo.wgsl");
pub const SSAO_WGSL: &str = include_str!("shaders/ssao.wgsl");
pub const CLIP_WGSL: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/pull.wgsl"),
    include_str!("shaders/clip.wgsl"),
);
pub const SCENE2_WGSL: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/scene2.wgsl"),
    include_str!("shaders/scene2_cull.wgsl"),
    include_str!("shaders/scene2_occl.wgsl"),
);
pub const CULL_WGSL: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/cull.wgsl"),
    include_str!("shaders/occlusion.wgsl"),
);
pub const OVERLAY_CULL_WGSL: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/cull.wgsl"),
    include_str!("shaders/overlay_cull.wgsl"),
);
pub const HZB_WGSL: &str = include_str!("shaders/hzb.wgsl");
pub const NURBS_SURF_WGSL: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/nurbs_surf.wgsl"),
);
pub const IBL_WGSL: &str = include_str!("shaders/ibl.wgsl");
pub const REALISTIC_WGSL: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/pull.wgsl"),
    include_str!("shaders/mesh.wgsl"),
    include_str!("shaders/shadow.wgsl"),
    include_str!("shaders/pbr.wgsl"),
);
pub const POINTS_CS32_WGSL: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/point.wgsl"),
    include_str!("shaders/points_box.wgsl"),
    include_str!("shaders/points_raster.wgsl"),
    include_str!("shaders/points_cs32.wgsl"),
);
/// Needs `SHADER_INT64` and `SHADER_INT64_ATOMIC_MIN_MAX`; built only on devices with both.
pub const POINTS_CS64_WGSL: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/point.wgsl"),
    include_str!("shaders/points_box.wgsl"),
    include_str!("shaders/points_raster.wgsl"),
    include_str!("shaders/points_cs64.wgsl"),
);
pub const POINTS_COMPACT_WGSL: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/points_box.wgsl"),
    include_str!("shaders/points_compact.wgsl"),
);
pub const POINTS_LOD_WGSL: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/points_box.wgsl"),
    include_str!("shaders/points_lod.wgsl"),
);
pub const POINTS_RESOLVE_WGSL: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/point.wgsl"),
    include_str!("shaders/points_resolve.wgsl"),
);
pub const NURBS_CURVE_WGSL: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/ribbon_aa.wgsl"),
    include_str!("shaders/nurbs_curve.wgsl"),
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_studio_wgsl_shaders_parse_cleanly_under_naga() {
        for (name, src) in [
            ("mesh.wgsl", MESH_WGSL),
            ("ribbon.wgsl", RIBBON_WGSL),
            ("point.wgsl", POINT_WGSL),
            ("grid.wgsl", GRID_WGSL),
            ("gizmo.wgsl", GIZMO_WGSL),
            ("ssao.wgsl", SSAO_WGSL),
            ("clip.wgsl", CLIP_WGSL),
            ("cull.wgsl", CULL_WGSL),
            ("hzb.wgsl", HZB_WGSL),
            ("scene2.wgsl", SCENE2_WGSL),
            ("overlay_cull.wgsl", OVERLAY_CULL_WGSL),
            ("nurbs_surf.wgsl", NURBS_SURF_WGSL),
            ("nurbs_curve.wgsl", NURBS_CURVE_WGSL),
            ("ibl.wgsl", IBL_WGSL),
            ("realistic.wgsl", REALISTIC_WGSL),
            ("points_cs32.wgsl", POINTS_CS32_WGSL),
            ("points_compact.wgsl", POINTS_COMPACT_WGSL),
            ("points_lod.wgsl", POINTS_LOD_WGSL),
            ("points_resolve.wgsl", POINTS_RESOLVE_WGSL),
            ("points_cs64.wgsl", POINTS_CS64_WGSL),
        ] {
            let module = naga::front::wgsl::parse_str(src)
                .unwrap_or_else(|e| panic!("{name} failed WGSL parse: {e}"));
            let caps = if name == "points_cs64.wgsl" {
                naga::valid::Capabilities::SHADER_INT64
                    | naga::valid::Capabilities::SHADER_INT64_ATOMIC_MIN_MAX
            } else {
                naga::valid::Capabilities::empty()
            };
            let mut validator =
                naga::valid::Validator::new(naga::valid::ValidationFlags::all(), caps);
            validator
                .validate(&module)
                .unwrap_or_else(|e| panic!("{name} failed WGSL validation: {e}"));
            assert!(
                !module.entry_points.is_empty(),
                "{name} has no entry points"
            );
        }
    }
}

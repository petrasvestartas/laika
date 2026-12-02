//! Viewport pointer-ray unprojection, world-to-viewport projection, and re-exported
//! `L3` `laika_viewer_doc::ray_pick` primitives (`ray_pick_packet`, `ray_hits_aabb`, ...).

use eframe::egui;
use laika_viewer_doc::Document;
pub use laika_viewer_doc::ray_pick::{
    ray_hits_aabb, ray_pick_packet, ray_segment_hit, ray_triangle_t, to_world_mm as to_world,
};

pub(crate) fn pointer_ray(
    doc: &Document,
    r: &egui::Rect,
    p: egui::Pos2,
    vw: f64,
    vh: f64,
) -> ([f64; 3], [f64; 3]) {
    let nx = (f64::from(p.x - r.left()) / vw) * 2.0 - 1.0;
    let ny = 1.0 - (f64::from(p.y - r.top()) / vh) * 2.0;
    doc.camera.screen_ray_mm(nx, ny, vw / vh)
}

pub(crate) fn project_world_to_viewport(
    doc: &Document,
    r: &egui::Rect,
    w_mm: [f64; 3],
) -> Option<egui::Pos2> {
    let (vw, vh) = (
        f64::from(r.width().max(1.0)),
        f64::from(r.height().max(1.0)),
    );
    let anc = doc.camera.target_mm();
    let m = doc.camera.view_proj_anchored(vw / vh, anc).map(f64::from);
    let p = [w_mm[0] - anc[0], w_mm[1] - anc[1], w_mm[2] - anc[2]];
    let c = [0, 1, 2, 3].map(|i| m[i] * p[0] + m[4 + i] * p[1] + m[8 + i] * p[2] + m[12 + i]);
    (c[3] > 1.0e-3).then(|| {
        egui::pos2(
            r.left() + ((c[0] / c[3] * 0.5 + 0.5) * vw) as f32,
            r.top() + ((0.5 - c[1] / c[3] * 0.5) * vh) as f32,
        )
    })
}

pub(crate) fn section_ok(sec: Option<[f64; 4]>, p: [f64; 3]) -> bool {
    sec.is_none_or(|s| s[0] * p[0] + s[1] * p[1] + s[2] * p[2] + s[3] >= 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_viewer_geometry::laika_rs::{BRep, Primitives};

    #[test]
    fn exact_packet_picker_sees_through_brep_hole_and_respects_section_plane() {
        let (mut doc, dn) = (Document::new(), [0.0, 0.0, -1.0]);
        let hole = BRep::create_block_with_hole(240.0, 240.0, 80.0, 60.0);
        let id = doc.add_brep(hole, "Perf").unwrap();
        let cid = doc
            .add_nurbs_curve(Primitives::circle(500.0, 0.0, 0.0, 80.0), "Ring")
            .unwrap();
        let (pkt, _, _) = doc.build_scene_packet().unwrap();
        assert_eq!(
            ray_pick_packet(&doc, &pkt, [0.0, 0.0, 500.0], dn, 4.0),
            None
        );
        assert_eq!(
            ray_pick_packet(&doc, &pkt, [90.0, 0.0, 500.0], dn, 4.0),
            Some(id)
        );
        assert_eq!(
            ray_pick_packet(&doc, &pkt, [580.0, 0.0, 500.0], dn, 4.0),
            Some(cid)
        );
        doc.display.section_plane = Some([0.0, 0.0, -1.0, -100.0]);
        assert_eq!(
            ray_pick_packet(&doc, &pkt, [90.0, 0.0, 500.0], dn, 4.0),
            None
        );
    }
}

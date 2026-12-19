//! Freehand closed-polygon `LassoState` (`select.lasso` / `Select Lasso` / `lasso`),
//! rendering an `egui` polyline loop and selecting via AABB-culled even-odd point-in-polygon.

use crate::box_select::apply_selection_set;
pub(crate) use crate::packet_cull::paint_sub_target_edge;
use crate::packet_cull::{MarqueePrim, project_row_screen_aabb, visit_nurbs_marquee};
use crate::picking::{section_ok, to_world};
use eframe::egui;
use laika_viewer_doc::Document;
use laika_viewer_geometry::project_anchored_pixels;
use laika_viewer_mesh::FLAG_HIDDEN;
use laika_viewer_model::PickTarget;
use laika_viewer_render::ScenePacket;

const MIN_SPACING_PT: f32 = 2.0;
const MAX_LASSO_POINTS: usize = 4_096;

/// Interactive freehand lasso loop state inside the viewport.
#[derive(Clone, Debug, Default)]
pub struct LassoState {
    points: Vec<egui::Pos2>,
    spacing: f32,
    dragging: bool,
}

impl LassoState {
    pub fn cancel(&mut self) {
        self.points.clear();
        self.dragging = false;
    }

    fn follow(&mut self, at: egui::Pos2) -> bool {
        let Some(&last) = self.points.last() else {
            return false;
        };
        let min_d = self.spacing.max(MIN_SPACING_PT);
        if at.distance(last) < min_d {
            return false;
        }
        if self.points.len() >= MAX_LASSO_POINTS {
            let mut idx = 0_usize;
            self.points.retain(|_| {
                idx += 1;
                idx % 2 == 1
            });
            self.spacing = 2.0 * min_d;
        }
        self.points.push(at);
        true
    }

    /// Drive freehand lasso drag while `doc.selection.lasso_armed` is active.
    pub fn handle_input(
        &mut self,
        response: &egui::Response,
        vp_rect: egui::Rect,
        doc: &mut Document,
        pkt: &ScenePacket,
        shift: bool,
        ctrl: bool,
    ) -> Option<String> {
        if !doc.selection.lasso_armed {
            self.cancel();
            return None;
        }
        if response.drag_started_by(egui::PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.points.clear();
            self.points.push(pos.clamp(vp_rect.min, vp_rect.max));
            self.spacing = MIN_SPACING_PT;
            self.dragging = true;
            return None;
        }
        if self.dragging
            && response.dragged_by(egui::PointerButton::Primary)
            && let Some(pos) = response.interact_pointer_pos()
        {
            self.follow(pos.clamp(vp_rect.min, vp_rect.max));
            return None;
        }
        if self.dragging && response.drag_stopped() {
            self.dragging = false;
            let pts = core::mem::take(&mut self.points);
            if pts.len() < 3 {
                return None;
            }
            let poly: Vec<[f64; 2]> = pts
                .iter()
                .map(|p| {
                    [
                        f64::from(p.x - vp_rect.left()),
                        f64::from(p.y - vp_rect.top()),
                    ]
                })
                .collect();
            let found = select_entities_in_lasso(doc, pkt, vp_rect, &poly);
            let count = found.len();
            let total = apply_selection_set(&mut doc.selection, &found, shift, ctrl);
            doc.selection.lasso_armed = false;
            doc.touch_flags();
            return Some(format!("{count} inside lasso · {total} selected"));
        }
        None
    }

    /// Paint the live closed freehand polyline loop onto the viewport.
    pub fn paint(&self, painter: &egui::Painter) {
        if self.points.len() < 2 {
            return;
        }
        let mut closed = self.points.clone();
        let pen = egui::Stroke::new(1.6_f32, egui::Color32::from_rgb(30, 110, 170));
        if let Some(&first) = self.points.first() {
            closed.push(first);
            let sq = egui::Rect::from_center_size(first, egui::vec2(7.0, 7.0));
            painter.rect_stroke(sq, 0.0, pen, egui::StrokeKind::Middle);
        }
        painter.line(closed, pen);
    }
}

/// Exact even-odd horizontal ray-crossing test for an arbitrary simple or self-crossing polygon.
pub fn point_in_polygon_even_odd(pt: [f64; 2], poly: &[[f64; 2]]) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let (x, y) = (pt[0], pt[1]);
    let mut inside = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if ((a[1] <= y && y < b[1]) || (b[1] <= y && y < a[1]))
            && a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1]) < x
        {
            inside = !inside;
        }
    }
    inside
}

fn select_entities_in_lasso(
    doc: &Document,
    pkt: &ScenePacket,
    vp_rect: egui::Rect,
    poly: &[[f64; 2]],
) -> Vec<PickTarget> {
    let (vw, vh) = (
        f64::from(vp_rect.width().max(1.0)),
        f64::from(vp_rect.height().max(1.0)),
    );
    let anchor = doc.camera.target_mm();
    let mvp = doc.camera.view_proj_anchored(vw / vh, anchor);
    let (mut l_min, mut l_max) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for p in poly {
        l_min = [l_min[0].min(p[0]), l_min[1].min(p[1])];
        l_max = [l_max[0].max(p[0]), l_max[1].max(p[1])];
    }
    let (sec, vis_map, lock_map) = (
        doc.display.section_plane,
        doc.layer_visibility_map(),
        doc.layer_lock_map(),
    );
    let (has_spans, mut out) = (pkt.row_spans.len() == pkt.instances.len(), Vec::new());

    for (row, inst) in pkt.instances.iter().enumerate() {
        if (inst.flags & FLAG_HIDDEN) != 0 || !has_spans {
            continue;
        }
        let Some(id) = pkt.pick_target(inst.entity_slot) else {
            continue;
        };
        let Some(rec) = doc.record(id.entity) else {
            continue;
        };
        if !rec.visible
            || !vis_map.get(&rec.layer).copied().unwrap_or(true)
            || lock_map.get(&rec.layer).copied().unwrap_or(false)
        {
            continue;
        }
        if let Some((b_lo, b_hi)) = project_row_screen_aabb(pkt, row, anchor, &mvp, vw, vh)
            && (b_lo[0] < l_min[0]
                || b_hi[0] > l_max[0]
                || b_lo[1] < l_min[1]
                || b_hi[1] > l_max[1])
        {
            continue;
        }
        let wt = pkt
            .world_translations_mm
            .get(row)
            .copied()
            .unwrap_or([0.0; 3]);
        let (mut has_sample, mut all_in) = (false, true);
        let mut check = |local: [f32; 3]| {
            has_sample = true;
            if all_in {
                let w = to_world(&inst.model, wt, local);
                if section_ok(sec, w)
                    && !project_anchored_pixels(w, anchor, &mvp, vw, vh)
                        .is_some_and(|s| point_in_polygon_even_odd(s, poly))
                {
                    all_in = false;
                }
            }
        };
        let sp = pkt.row_spans[row];
        for v in &pkt.vertices[sp.vertices()] {
            check(v.position);
        }
        for m in &pkt.markers[sp.markers()] {
            check(m.position);
        }
        for s in &pkt.strokes[sp.strokes()] {
            check(s.p0);
            check(s.p1);
        }
        visit_nurbs_marquee(pkt, sp, |prim| match prim {
            MarqueePrim::Pt(p) => check(p),
            MarqueePrim::Seg(a, b) => {
                check(a);
                check(b);
            }
        });
        if has_sample && all_in {
            out.push(id);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn even_odd_lasso_test_handles_concave_u_notch_bowtie_and_thinning() {
        let u = [
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 30.0],
            [20.0, 30.0],
            [20.0, 0.0],
            [30.0, 0.0],
            [30.0, 40.0],
            [0.0, 40.0],
        ];
        assert!(!point_in_polygon_even_odd([15.0, 10.0], &u));
        assert!(
            point_in_polygon_even_odd([5.0, 10.0], &u)
                && point_in_polygon_even_odd([15.0, 35.0], &u)
        );
        let bowtie = [[0.0, 0.0], [10.0, 10.0], [10.0, 0.0], [0.0, 10.0]];
        assert!(
            point_in_polygon_even_odd([2.0, 5.0], &bowtie)
                && point_in_polygon_even_odd([8.0, 5.0], &bowtie)
        );
        assert!(!point_in_polygon_even_odd([5.0, 2.0], &bowtie));
        let mut lasso = LassoState::default();
        lasso.points.push(egui::pos2(0.0, 0.0));
        assert!(!lasso.follow(egui::pos2(1.0, 0.0)) && lasso.follow(egui::pos2(5.0, 0.0)));
        for i in 0..9_000 {
            lasso.follow(egui::pos2(8.0 + i as f32 * 3.0, 0.0));
        }
        assert!(lasso.points.len() <= MAX_LASSO_POINTS);
    }
}

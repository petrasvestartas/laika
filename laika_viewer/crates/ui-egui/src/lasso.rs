//! Freehand closed-polygon `LassoState` (`select.lasso` / `Select Lasso` / `lasso`),
//! rendering an `egui` polyline loop and selecting via even-odd point-in-polygon testing.

use crate::box_select::apply_selection_set;
use crate::picking::{section_ok, to_world};
use eframe::egui;
use laika_viewer_doc::Document;
use laika_viewer_geometry::project_anchored_pixels;
use laika_viewer_mesh::FLAG_HIDDEN;
use laika_viewer_model::EntityId;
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
            doc.bump_instance_revision();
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

/// Highlight the active `SubTarget::Edge` stroke segments on the viewport overlay.
pub(crate) fn paint_sub_target_edge(
    painter: &egui::Painter,
    doc: &Document,
    pkt: &ScenePacket,
    vp_rect: egui::Rect,
) {
    let (Some(primary), Some(laika_viewer_doc::SubTarget::Edge(edge_id))) =
        (doc.selection.primary(), doc.selection.sub_target)
    else {
        return;
    };
    let (vw, vh) = (
        f64::from(vp_rect.width().max(1.0)),
        f64::from(vp_rect.height().max(1.0)),
    );
    let anchor = doc.camera.target_mm();
    let mvp = doc.camera.view_proj_anchored(vw / vh, anchor);
    let pen = egui::Stroke::new(3.0_f32, egui::Color32::from_rgb(250, 184, 20));
    for s in &pkt.strokes {
        let r = s.object_row as usize;
        let Some(inst) = pkt.instances.get(r) else {
            continue;
        };
        if EntityId::from_pick_slot(inst.entity_slot) != Some(primary) || s.sub_id != edge_id {
            continue;
        }
        let wt = pkt.world_translations_mm[r];
        if let (Some(a), Some(b)) = (
            project_anchored_pixels(to_world(&inst.model, wt, s.p0), anchor, &mvp, vw, vh),
            project_anchored_pixels(to_world(&inst.model, wt, s.p1), anchor, &mvp, vw, vh),
        ) {
            let pa = egui::pos2(vp_rect.left() + a[0] as f32, vp_rect.top() + a[1] as f32);
            let pb = egui::pos2(vp_rect.left() + b[0] as f32, vp_rect.top() + b[1] as f32);
            painter.line_segment([pa, pb], pen);
        }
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
) -> Vec<EntityId> {
    let (vw, vh) = (
        f64::from(vp_rect.width().max(1.0)),
        f64::from(vp_rect.height().max(1.0)),
    );
    let anchor = doc.camera.target_mm();
    let mvp = doc.camera.view_proj_anchored(vw / vh, anchor);
    let (sec, n_rows) = (doc.display.section_plane, pkt.instances.len());
    let (mut has_sample, mut all_in) = (vec![false; n_rows], vec![true; n_rows]);

    let mut check = |row: usize, local: [f32; 3]| {
        if row >= n_rows {
            return;
        }
        has_sample[row] = true;
        if !all_in[row] {
            return;
        }
        let (Some(inst), Some(&wt)) = (pkt.instances.get(row), pkt.world_translations_mm.get(row))
        else {
            all_in[row] = false;
            return;
        };
        let w = to_world(&inst.model, wt, local);
        if section_ok(sec, w)
            && !project_anchored_pixels(w, anchor, &mvp, vw, vh)
                .is_some_and(|s| point_in_polygon_even_odd(s, poly))
        {
            all_in[row] = false;
        }
    };

    for v in &pkt.vertices {
        check(v.object_row as usize, v.position);
    }
    for m in &pkt.markers {
        check(m.object_row as usize, m.position);
    }
    for s in &pkt.strokes {
        check(s.object_row as usize, s.p0);
        check(s.object_row as usize, s.p1);
    }

    pkt.instances
        .iter()
        .enumerate()
        .filter_map(|(row, inst)| {
            if (inst.flags & FLAG_HIDDEN) != 0 || !has_sample[row] || !all_in[row] {
                return None;
            }
            let id = EntityId::from_pick_slot(inst.entity_slot)?;
            let rec = doc.record(id)?;
            (rec.visible && doc.is_layer_visible(rec.layer) && !doc.is_layer_locked(rec.layer))
                .then_some(id)
        })
        .collect()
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
        assert!(point_in_polygon_even_odd([5.0, 10.0], &u));
        assert!(point_in_polygon_even_odd([15.0, 35.0], &u));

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

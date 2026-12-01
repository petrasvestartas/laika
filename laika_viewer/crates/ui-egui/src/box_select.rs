//! Window (left-to-right, solid border + translucent fill) and Crossing (right-to-left,
//! dashed border) rectangular viewport selection with Liang–Barsky segment clipping.

use crate::picking::{section_ok, to_world};
use eframe::egui::{self, PointerButton};
use laika_viewer_doc::{Document, SelectionState};
use laika_viewer_geometry::project_anchored_pixels;
use laika_viewer_mesh::FLAG_HIDDEN;
use laika_viewer_model::EntityId;
use laika_viewer_render::ScenePacket;

/// Drag-direction selection rule matching Rhino3D and Session Viewer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxMode {
    Window,
    Crossing,
}

/// Live viewport selection rectangle state.
#[derive(Clone, Debug, Default)]
pub struct BoxSelectState {
    down: Option<egui::Pos2>,
    cursor: egui::Pos2,
}

impl BoxSelectState {
    pub fn is_active(&self) -> bool {
        self.down.is_some()
    }

    pub fn cancel(&mut self) {
        self.down = None;
    }

    pub fn mode(&self) -> Option<BoxMode> {
        let d = self.down?;
        Some(if self.cursor.x >= d.x { BoxMode::Window } else { BoxMode::Crossing })
    }

    pub fn start(&mut self, down: egui::Pos2, cursor: egui::Pos2) {
        (self.down, self.cursor) = (Some(down), cursor);
    }

    pub fn handle_active(
        &mut self,
        resp: &egui::Response,
        vp_rect: egui::Rect,
        doc: &mut Document,
        pkt: &ScenePacket,
        shift: bool,
        ctrl: bool,
    ) -> Option<String> {
        if resp.dragged_by(PointerButton::Primary)
            && let Some(pos) = resp.interact_pointer_pos()
        {
            self.cursor = pos;
        }
        resp.drag_stopped().then(|| self.finish(doc, pkt, vp_rect, shift, ctrl)).flatten()
    }

    pub fn finish(
        &mut self,
        doc: &mut Document,
        pkt: &ScenePacket,
        vp_rect: egui::Rect,
        shift: bool,
        ctrl: bool,
    ) -> Option<String> {
        let (mode, down) = (self.mode()?, self.down.take()?);
        let sel_rect = egui::Rect::from_two_pos(down, self.cursor);
        if sel_rect.width() < 2.0 && sel_rect.height() < 2.0 {
            return None;
        }
        let found = select_entities_in_box(doc, pkt, vp_rect, sel_rect, mode);
        let hits = found.len();
        let total = apply_selection_set(&mut doc.selection, &found, shift, ctrl);
        doc.bump_revision();
        let verb = if mode == BoxMode::Window { "inside window" } else { "crossed" };
        Some(format!("{hits} {verb} · {total} selected"))
    }

    /// Paint Window (solid border + wash) or Crossing (dashed border + wash) overlay.
    pub fn paint(&self, painter: &egui::Painter) {
        let (Some(down), Some(mode)) = (self.down, self.mode()) else { return };
        let r = egui::Rect::from_two_pos(down, self.cursor);
        let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
        match mode {
            BoxMode::Window => {
                let fill = egui::Color32::from_rgba_unmultiplied(70, 130, 190, 44);
                painter.rect_filled(r, 0.0, fill);
                let pen = egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(42, 96, 156));
                painter.line(pts.to_vec(), pen);
            }
            BoxMode::Crossing => {
                let fill = egui::Color32::from_rgba_unmultiplied(120, 130, 135, 36);
                painter.rect_filled(r, 0.0, fill);
                let pen = egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(76, 82, 88));
                painter.extend(egui::Shape::dashed_line(&pts, pen, 8.0, 5.0));
            }
        }
    }
}

/// Apply `found` IDs to `SelectionState` (`Shift` adds, `Ctrl` removes, plain replaces).
pub fn apply_selection_set(
    sel: &mut SelectionState,
    found: &[EntityId],
    shift: bool,
    ctrl: bool,
) -> usize {
    if ctrl {
        sel.selected.retain(|id| !found.contains(id));
    } else if shift {
        for &id in found {
            if !sel.selected.contains(&id) {
                sel.selected.push(id);
            }
        }
    } else {
        sel.selected = found.to_vec();
    }
    (sel.sub_target, sel.active_sub_id) = (None, None);
    sel.selected.len()
}

/// Liang–Barsky parametric segment-vs-AABB clipping (`true` if segment `a..=b` meets `min..=max`).
pub fn segment_intersects_rect(a: [f64; 2], b: [f64; 2], min: [f64; 2], max: [f64; 2]) -> bool {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    let edges = [(-dx, a[0] - min[0]), (dx, max[0] - a[0]), (-dy, a[1] - min[1]), (dy, max[1] - a[1])];
    for (p, q) in edges {
        if p.abs() <= 1.0e-12 {
            if q < 0.0 {
                return false;
            }
            continue;
        }
        let t = q / p;
        if p < 0.0 { t0 = t0.max(t) } else { t1 = t1.min(t) }
        if t0 > t1 {
            return false;
        }
    }
    t0 <= t1
}

fn in_rect(p: [f64; 2], min: [f64; 2], max: [f64; 2]) -> bool {
    (min[0]..=max[0]).contains(&p[0]) && (min[1]..=max[1]).contains(&p[1])
}

fn in_tri(p: [f64; 2], a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> bool {
    let e = |u: [f64; 2], v: [f64; 2]| (p[0] - v[0]) * (u[1] - v[1]) - (u[0] - v[0]) * (p[1] - v[1]);
    let (d0, d1, d2) = (e(a, b), e(b, c), e(c, a));
    !((d0 < 0.0 || d1 < 0.0 || d2 < 0.0) && (d0 > 0.0 || d1 > 0.0 || d2 > 0.0))
}

pub(crate) fn select_entities_in_box(
    doc: &Document,
    pkt: &ScenePacket,
    vp: egui::Rect,
    sel: egui::Rect,
    mode: BoxMode,
) -> Vec<EntityId> {
    let vw = f64::from(vp.width().max(1.0));
    let vh = f64::from(vp.height().max(1.0));
    let anchor = doc.camera.target_mm();
    let mvp = doc.camera.view_proj_anchored(vw / vh, anchor);
    let min = [f64::from(sel.left() - vp.left()), f64::from(sel.top() - vp.top())];
    let max = [f64::from(sel.right() - vp.left()), f64::from(sel.bottom() - vp.top())];
    let ctr = [0.5 * (min[0] + max[0]), 0.5 * (min[1] + max[1])];
    let (sec, n) = (doc.display.section_plane, pkt.instances.len());
    let (mut has, mut all_in, mut hit) = (vec![false; n], vec![true; n], vec![false; n]);

    let proj = |r: usize, p: [f32; 3]| -> Option<[f64; 2]> {
        let w = to_world(&pkt.instances.get(r)?.model, *pkt.world_translations_mm.get(r)?, p);
        section_ok(sec, w).then(|| project_anchored_pixels(w, anchor, &mvp, vw, vh))?
    };

    let v_iter = pkt.vertices.iter().map(|v| (v.object_row as usize, v.position));
    let m_iter = pkt.markers.iter().map(|m| (m.object_row as usize, m.position));
    for (r, pos) in v_iter.chain(m_iter) {
        if r < n {
            has[r] = true;
            if proj(r, pos).is_some_and(|s| in_rect(s, min, max)) {
                hit[r] = true;
            } else {
                all_in[r] = false;
            }
        }
    }
    for s in &pkt.strokes {
        let r = s.object_row as usize;
        if r < n {
            has[r] = true;
            let (p0, p1) = (proj(r, s.p0), proj(r, s.p1));
            all_in[r] &= p0.is_some_and(|q| in_rect(q, min, max))
                && p1.is_some_and(|q| in_rect(q, min, max));
            hit[r] |= p0.zip(p1).is_some_and(|(a, b)| segment_intersects_rect(a, b, min, max));
        }
    }
    if mode == BoxMode::Crossing {
        let seg = |u, v| segment_intersects_rect(u, v, min, max);
        for tri in pkt.indices.as_chunks::<3>().0 {
            let Some(v0) = pkt.vertices.get(tri[0] as usize) else { continue };
            let r = v0.object_row as usize;
            if r >= n || hit[r] {
                continue;
            }
            let (Some(v1), Some(v2)) =
                (pkt.vertices.get(tri[1] as usize), pkt.vertices.get(tri[2] as usize))
            else {
                continue;
            };
            if let (Some(a), Some(b), Some(c)) =
                (proj(r, v0.position), proj(r, v1.position), proj(r, v2.position))
            {
                hit[r] = seg(a, b) || seg(b, c) || seg(c, a) || in_tri(ctr, a, b, c);
            }
        }
    }

    pkt.instances
        .iter()
        .enumerate()
        .filter_map(|(r, inst)| {
            let id = EntityId::from_pick_slot(inst.entity_slot)?;
            let rec = doc.record(id)?;
            let vis = (inst.flags & FLAG_HIDDEN) == 0 && has[r] && rec.visible;
            let matched = if mode == BoxMode::Window { all_in[r] } else { hit[r] };
            (vis && doc.is_layer_visible(rec.layer) && !doc.is_layer_locked(rec.layer) && matched)
                .then_some(id)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_viewer_geometry::StandardView;
    use laika_viewer_geometry::laika_rs::{Line, Point};

    #[test]
    fn window_vs_crossing_and_liang_barsky_clipping_classify_objects_accurately() {
        let (r0, r1) = ([10.0, 10.0], [50.0, 50.0]);
        assert!(segment_intersects_rect([0.0, 30.0], [80.0, 30.0], r0, r1));
        assert!(segment_intersects_rect([20.0, 20.0], [30.0, 30.0], r0, r1));
        assert!(!segment_intersects_rect([0.0, 5.0], [80.0, 5.0], r0, r1));

        let mut doc = Document::new();
        doc.camera.set_standard_view(StandardView::Top);
        (doc.camera.orthographic, doc.camera.target_m, doc.camera.distance_m) = (true, [0.0; 3], 1.0);
        let inside = doc.add_line(Line::from_points(&Point::new(-40.0, -40.0, 0.0), &Point::new(40.0, 40.0, 0.0)), "in");
        let across = doc.add_line(Line::from_points(&Point::new(-400.0, 0.0, 0.0), &Point::new(400.0, 0.0, 0.0)), "sp");
        let (pkt, _, _) = doc.build_scene_packet().unwrap();
        let vp = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
        let b = egui::Rect::from_min_max(egui::pos2(300.0, 200.0), egui::pos2(500.0, 400.0));
        assert_eq!(select_entities_in_box(&doc, &pkt, vp, b, BoxMode::Window), vec![inside]);
        assert_eq!(select_entities_in_box(&doc, &pkt, vp, b, BoxMode::Crossing), vec![inside, across]);
    }
}

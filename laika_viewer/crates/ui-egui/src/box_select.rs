//! Window (left-to-right, solid hairline border) and Crossing (right-to-left, dashed border)
//! rectangular viewport selection with `O(1)` 8-corner AABB trivial accept/reject + Liang–Barsky.

pub use crate::controls::apply_selection_set;
use crate::packet_cull::{MarqueePrim, project_row_screen_aabb, visit_nurbs_marquee};
use crate::picking::{section_ok, to_world};
use eframe::egui::{self, PointerButton};
use laika_viewer_doc::Document;
use laika_viewer_geometry::project_anchored_pixels;
use laika_viewer_mesh::FLAG_HIDDEN;
use laika_viewer_model::PickTarget;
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
    pub fn start(&mut self, down: egui::Pos2, cursor: egui::Pos2) {
        (self.down, self.cursor) = (Some(down), cursor);
    }

    pub fn mode(&self) -> Option<BoxMode> {
        let d = self.down?;
        Some(if self.cursor.x >= d.x {
            BoxMode::Window
        } else {
            BoxMode::Crossing
        })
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
        resp.drag_stopped()
            .then(|| self.finish(doc, pkt, vp_rect, shift, ctrl))
            .flatten()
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
        doc.touch_flags();
        let verb = if mode == BoxMode::Window {
            "inside window"
        } else {
            "crossed"
        };
        Some(format!("{hits} {verb} · {total} selected"))
    }

    /// Paint Window (solid hairline border) or Crossing (dashed hairline border) marquee.
    pub fn paint(&self, painter: &egui::Painter) {
        let (Some(down), Some(mode)) = (self.down, self.mode()) else {
            return;
        };
        let r = egui::Rect::from_two_pos(down, self.cursor);
        let pts = [
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
            r.left_top(),
        ];
        if mode == BoxMode::Window {
            painter.line(
                pts.to_vec(),
                egui::Stroke::new(1.4_f32, egui::Color32::from_rgb(22, 24, 26)),
            );
        } else {
            let pen = egui::Stroke::new(1.4_f32, egui::Color32::from_rgb(93, 95, 88));
            painter.extend(egui::Shape::dashed_line(&pts, pen, 7.0, 5.0));
        }
    }
}

/// Liang–Barsky parametric segment-vs-AABB clipping (`true` if segment `a..=b` meets `min..=max`).
pub fn segment_intersects_rect(a: [f64; 2], b: [f64; 2], min: [f64; 2], max: [f64; 2]) -> bool {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (p, q) in [
        (-dx, a[0] - min[0]),
        (dx, max[0] - a[0]),
        (-dy, a[1] - min[1]),
        (dy, max[1] - a[1]),
    ] {
        if p.abs() <= 1.0e-12 {
            if q < 0.0 {
                return false;
            }
            continue;
        }
        let t = q / p;
        if p < 0.0 {
            t0 = t0.max(t);
        } else {
            t1 = t1.min(t);
        }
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
    let e =
        |u: [f64; 2], v: [f64; 2]| (p[0] - v[0]) * (u[1] - v[1]) - (u[0] - v[0]) * (p[1] - v[1]);
    let (d0, d1, d2) = (e(a, b), e(b, c), e(c, a));
    !((d0 < 0.0 || d1 < 0.0 || d2 < 0.0) && (d0 > 0.0 || d1 > 0.0 || d2 > 0.0))
}

pub(crate) fn select_entities_in_box(
    doc: &Document,
    pkt: &ScenePacket,
    vp: egui::Rect,
    sel: egui::Rect,
    mode: BoxMode,
) -> Vec<PickTarget> {
    let (vw, vh) = (
        f64::from(vp.width().max(1.0)),
        f64::from(vp.height().max(1.0)),
    );
    let anchor = doc.camera.target_mm();
    let mvp = doc.camera.view_proj_anchored(vw / vh, anchor);
    let min = [
        f64::from(sel.left() - vp.left()),
        f64::from(sel.top() - vp.top()),
    ];
    let max = [
        f64::from(sel.right() - vp.left()),
        f64::from(sel.bottom() - vp.top()),
    ];
    let ctr = [0.5 * (min[0] + max[0]), 0.5 * (min[1] + max[1])];
    let (sec, vis_map, lock_map) = (
        doc.display.section_plane,
        doc.layer_visibility_map(),
        doc.layer_lock_map(),
    );
    let has_spans = pkt.row_spans.len() == pkt.instances.len();
    let mut out = Vec::new();

    for (r, inst) in pkt.instances.iter().enumerate() {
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
        if let Some((b_lo, b_hi)) = project_row_screen_aabb(pkt, r, anchor, &mvp, vw, vh) {
            if b_hi[0] < min[0] || b_lo[0] > max[0] || b_hi[1] < min[1] || b_lo[1] > max[1] {
                continue;
            }
            if sec.is_none() && in_rect(b_lo, min, max) && in_rect(b_hi, min, max) {
                out.push(id);
                continue;
            }
        }
        let wt = pkt
            .world_translations_mm
            .get(r)
            .copied()
            .unwrap_or([0.0; 3]);
        let proj = |p: [f32; 3]| -> Option<[f64; 2]> {
            let w = to_world(&inst.model, wt, p);
            section_ok(sec, w).then(|| project_anchored_pixels(w, anchor, &mvp, vw, vh))?
        };
        let sp = pkt.row_spans[r];
        let (mut has, mut all_in, mut hit) = (false, true, false);
        let mut on_prim = |prim: MarqueePrim| match prim {
            MarqueePrim::Pt(p) => {
                has = true;
                if proj(p).is_some_and(|s| in_rect(s, min, max)) {
                    hit = true;
                } else {
                    all_in = false;
                }
            }
            MarqueePrim::Seg(a0, b0) => {
                has = true;
                let (p0, p1) = (proj(a0), proj(b0));
                all_in &= p0.is_some_and(|q| in_rect(q, min, max))
                    && p1.is_some_and(|q| in_rect(q, min, max));
                hit |= p0
                    .zip(p1)
                    .is_some_and(|(a, b)| segment_intersects_rect(a, b, min, max));
            }
        };
        for v in &pkt.vertices[sp.vertices()] {
            on_prim(MarqueePrim::Pt(v.position));
        }
        for mk in &pkt.markers[sp.markers()] {
            on_prim(MarqueePrim::Pt(mk.position));
        }
        for s in &pkt.strokes[sp.strokes()] {
            on_prim(MarqueePrim::Seg(s.p0, s.p1));
        }
        visit_nurbs_marquee(pkt, sp, on_prim);
        if mode == BoxMode::Crossing && !hit {
            let seg = |u, v| segment_intersects_rect(u, v, min, max);
            for tri in pkt.indices[sp.indices()].as_chunks::<3>().0 {
                let (Some(v0), Some(v1), Some(v2)) = (
                    pkt.vertices.get(tri[0] as usize),
                    pkt.vertices.get(tri[1] as usize),
                    pkt.vertices.get(tri[2] as usize),
                ) else {
                    continue;
                };
                if let (Some(a), Some(b), Some(c)) =
                    (proj(v0.position), proj(v1.position), proj(v2.position))
                    && (seg(a, b) || seg(b, c) || seg(c, a) || in_tri(ctr, a, b, c))
                {
                    hit = true;
                    break;
                }
            }
        }
        if has && if mode == BoxMode::Window { all_in } else { hit } {
            out.push(id);
        }
    }
    out
}

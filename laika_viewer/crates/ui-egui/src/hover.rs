//! Rate-limited (`>= 50 ms`, zero stationary redraws) cyan hover pre-selection controller,
//! 6-tier `OSnap` candidate collector, and crisp `OSnap` marker badge painter.

use crate::controls::is_selectable;
use crate::picking::{pointer_ray, ray_segment_hit, section_ok, to_world};
use eframe::egui;
use laika_viewer_doc::Document;
use laika_viewer_geometry::{
    SnapCandidate, SnapConfig, SnapKind, project_anchored_pixels, snap_point,
};
use laika_viewer_mesh::FLAG_HIDDEN;
use laika_viewer_model::EntityId;
use laika_viewer_render::{AsyncPicker, PickHit, RenderDevice, SceneGpu, ScenePacket};

/// Minimum interval (`50 ms` = `20 Hz` max) between hover GPU ID passes.
pub const HOVER_MIN_INTERVAL_MS: f64 = 50.0;

/// Viewport hover pre-selection and live `OSnap` preview state.
#[derive(Clone, Debug, Default)]
pub struct HoverState {
    last_query_ms: f64,
    last_pos: Option<egui::Pos2>,
    pub active_osnap: Option<(egui::Pos2, SnapKind)>,
}

impl HoverState {
    pub fn clear(
        &mut self,
        doc: &mut Document,
        pkt: &mut ScenePacket,
        rd: &RenderDevice,
        gpu: &SceneGpu,
    ) {
        (self.active_osnap, self.last_pos) = (None, None);
        if doc.selection.hovered.take().is_some() {
            doc.refresh_packet_flags(pkt);
            gpu.write_instances(rd, &pkt.instances);
        }
    }

    /// Rate-limited hover query (`>= 50 ms`, zero GPU work when pointer is stationary).
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        pos: Option<egui::Pos2>,
        now_ms: f64,
        vp: egui::Rect,
        ppp: f32,
        doc: &mut Document,
        pkt: &mut ScenePacket,
        rd: &RenderDevice,
        gpu: &SceneGpu,
        picker: &mut AsyncPicker,
    ) {
        let Some(pos) = pos.filter(|p| vp.contains(*p)) else {
            return self.clear(doc, pkt, rd, gpu);
        };
        if self
            .last_pos
            .is_some_and(|prev| pos.distance_sq(prev) < 0.25)
        {
            return;
        }
        self.active_osnap = doc
            .snap
            .enabled
            .then(|| hover_object_osnap(doc, pkt, vp, pos))
            .flatten();
        if self.should_issue_query(pos, now_ms) && !doc.records.is_empty() {
            let px = ((pos.x - vp.left()).max(0.0) * ppp).round() as u32;
            let py = ((pos.y - vp.top()).max(0.0) * ppp).round() as u32;
            if picker.request_hover([px, py]) {
                (self.last_query_ms, self.last_pos) = (now_ms, Some(pos));
            }
        }
    }

    pub fn should_issue_query(&self, pos: egui::Pos2, now_ms: f64) -> bool {
        let moved = self
            .last_pos
            .is_none_or(|prev| pos.distance_sq(prev) >= 0.25);
        moved && (self.last_query_ms == 0.0 || now_ms - self.last_query_ms >= HOVER_MIN_INTERVAL_MS)
    }
}

/// Apply a harvested GPU hover pick to `doc.selection.hovered` and update `InstanceRow` flags.
pub fn apply_harvested_hover(
    doc: &mut Document,
    pkt: &mut ScenePacket,
    rd: &RenderDevice,
    gpu: &SceneGpu,
    hit: Option<PickHit>,
) -> bool {
    let next = hit
        .map(|h| h.entity)
        .filter(|&id| !doc.selection.contains(id) && is_selectable(doc, id));
    if next == doc.selection.hovered {
        return false;
    }
    doc.selection.hovered = next;
    doc.refresh_packet_flags(pkt);
    gpu.write_instances(rd, &pkt.instances);
    true
}

fn hover_object_osnap(
    doc: &Document,
    pkt: &ScenePacket,
    vp: egui::Rect,
    pos: egui::Pos2,
) -> Option<(egui::Pos2, SnapKind)> {
    let vw = f64::from(vp.width().max(1.0));
    let vh = f64::from(vp.height().max(1.0));
    let ray = pointer_ray(doc, &vp, pos, vw, vh);
    let tol_mm = ((2.0 * doc.camera.ortho_half_height_mm()) / vh) * doc.snap.aperture_px;
    let cands = collect_packet_snaps(doc, pkt, false, Some(ray), tol_mm);
    let cfg = SnapConfig {
        enabled: true,
        grid_snap: false,
        aperture_px: doc.snap.aperture_px,
    };
    let cur = [f64::from(pos.x - vp.left()), f64::from(pos.y - vp.top())];
    let hit = snap_point(cur, [vw, vh], &doc.camera, &doc.cplane, cfg, &cands)?;
    if hit.kind == SnapKind::Nearest
        && !cands
            .iter()
            .any(|c| c.kind == SnapKind::Nearest && c.point_mm == hit.point_mm)
    {
        return None;
    }
    let anc = doc.camera.target_mm();
    let mvp = doc.camera.view_proj_anchored(vw / vh, anc);
    let sp = project_anchored_pixels(hit.point_mm, anc, &mvp, vw, vh)?;
    Some((
        egui::pos2(vp.left() + sp[0] as f32, vp.top() + sp[1] as f32),
        hit.kind,
    ))
}

/// Collect `End`, `Vtx`, `Mid`, `Cen`, and dynamic `Near` snap points from visible `ScenePacket` rows.
pub(crate) fn collect_packet_snaps(
    doc: &Document,
    pkt: &ScenePacket,
    exclude_sel: bool,
    ray: Option<([f64; 3], [f64; 3])>,
    tol_mm: f64,
) -> Vec<SnapCandidate> {
    let sec = doc.display.section_plane;
    let mut out = Vec::with_capacity(512);
    let row_ok = |r: usize| -> bool {
        pkt.instances.get(r).is_some_and(|i| {
            (i.flags & FLAG_HIDDEN) == 0
                && EntityId::from_pick_slot(i.entity_slot)
                    .is_some_and(|id| !(exclude_sel && doc.selection.contains(id)))
        })
    };
    let mut push = |kind: SnapKind, p: [f64; 3]| {
        if section_ok(sec, p) && out.len() < 4_096 {
            out.push(SnapCandidate { kind, point_mm: p });
        }
    };
    for (r, &wt) in pkt.world_translations_mm.iter().enumerate() {
        if row_ok(r) {
            push(SnapKind::Center, wt);
        }
    }
    for s in pkt.strokes.iter().take(2_048) {
        let r = s.object_row as usize;
        if row_ok(r) {
            let (m, wt) = (&pkt.instances[r].model, pkt.world_translations_mm[r]);
            let (a, b) = (to_world(m, wt, s.p0), to_world(m, wt, s.p1));
            push(SnapKind::Endpoint, a);
            push(SnapKind::Endpoint, b);
            push(
                SnapKind::Midpoint,
                [
                    0.5 * (a[0] + b[0]),
                    0.5 * (a[1] + b[1]),
                    0.5 * (a[2] + b[2]),
                ],
            );
            if let Some((ro, rd)) = ray
                && let Some((_, near_pt)) = ray_segment_hit(ro, rd, a, b, tol_mm)
            {
                push(SnapKind::Nearest, near_pt);
            }
        }
    }
    let step = (pkt.vertices.len() / 1_024).max(1);
    let v_iter = pkt
        .vertices
        .iter()
        .step_by(step)
        .map(|v| (v.object_row as usize, v.position));
    let m_iter = pkt
        .markers
        .iter()
        .take(512)
        .map(|m| (m.object_row as usize, m.position));
    for (r, pos) in v_iter.chain(m_iter) {
        if row_ok(r) {
            push(
                SnapKind::Vertex,
                to_world(&pkt.instances[r].model, pkt.world_translations_mm[r], pos),
            );
        }
    }
    out
}

/// Paint a crisp CAD `OSnap` square marker and dark pill badge (`End`, `Mid`, `Cen`, `Vtx`, `Near`, `Grid`).
pub fn paint_osnap_badge(painter: &egui::Painter, at: egui::Pos2, kind: SnapKind) {
    let sq = egui::Rect::from_center_size(at, egui::vec2(9.0, 9.0));
    let (amber, mid) = (
        egui::Color32::from_rgb(224, 128, 12),
        egui::StrokeKind::Middle,
    );
    painter.rect_stroke(
        sq,
        0.0,
        egui::Stroke::new(3.0_f32, egui::Color32::WHITE),
        mid,
    );
    painter.rect_stroke(sq, 0.0, egui::Stroke::new(1.6_f32, amber), mid);
    painter.circle_filled(at, 1.8, amber);

    let font = egui::FontId::proportional(12.5);
    let galley = painter.layout_no_wrap(kind.badge_label().into(), font, egui::Color32::WHITE);
    let (w, h) = (galley.size().x + 12.0, galley.size().y + 6.0);
    let pill =
        egui::Rect::from_center_size(at + egui::vec2(10.0 + w * 0.5, -14.0), egui::vec2(w, h));
    painter.rect_filled(
        pill,
        h * 0.5,
        egui::Color32::from_rgba_unmultiplied(18, 22, 26, 232),
    );
    painter.galley(
        pill.center() - galley.size() * 0.5,
        galley,
        egui::Color32::WHITE,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_rate_limiter_enforces_50ms_cooldown_and_stationary_suppression() {
        let mut h = HoverState::default();
        assert!(h.should_issue_query(egui::pos2(100.0, 100.0), 10.0));
        (h.last_query_ms, h.last_pos) = (10.0, Some(egui::pos2(100.0, 100.0)));
        assert!(!h.should_issue_query(egui::pos2(100.0, 100.0), 120.0));
        assert!(!h.should_issue_query(egui::pos2(120.0, 100.0), 45.0));
        assert!(h.should_issue_query(egui::pos2(120.0, 100.0), 61.0));
    }
}

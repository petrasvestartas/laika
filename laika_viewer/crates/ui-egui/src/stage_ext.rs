//! Decoupled `StageIntegration` extension trait (`show_stage`, `paint_cad_text`,
//! `try_command`, `extra_verbs`) and fallback 3D CAD text painter (`paint_fallback_cad_text`).

use crate::state::UiState;
use crate::theme::to_color32;
use eframe::egui::{self, Align2, FontId};
use laika_viewer_doc::Document;
use laika_viewer_render::ScenePacket;

const MAX_FALLBACK_LABELS: usize = 256;

/// `(verb_name, &[(chip_label, command_line)])` descriptor contributed by `StageIntegration`.
pub type ExtraVerb = (&'static str, &'static [(&'static str, &'static str)]);

/// Optional L6 bridge attached by `laika_viewer` (`StageHost`) without coupling `ui-egui` to `stage`.
pub trait StageIntegration {
    /// Render the full-window 3D-Left / 2D-Right Stage presentation; returns `true` while animating.
    fn show_stage(
        &mut self,
        ui: &mut egui::Ui,
        frame: &mut eframe::Frame,
        state: &mut UiState,
    ) -> bool;

    /// Paint 3D `Text` annotations (`$TeX$` & prose) and `View Names` over the CAD viewport.
    fn paint_cad_text(
        &mut self,
        painter: &egui::Painter,
        rect: egui::Rect,
        doc: &Document,
        pkt: Option<&ScenePacket>,
    );

    /// Intercept extension-owned prompt commands (e.g. `Stage <deck> [chapter] [step]`).
    fn try_command(&mut self, _trimmed: &str, _state: &mut UiState) -> Option<String> {
        None
    }

    /// Extra command verbs and clickable option chips advertised in the Command Dock.
    fn extra_verbs(&self) -> &'static [ExtraVerb] {
        &[]
    }
}

/// Fallback 3D `Text` & `View Names` overlay when `StageHost` is not attached (e.g. Stage 09 binary).
pub fn paint_fallback_cad_text(
    painter: &egui::Painter,
    rect: egui::Rect,
    doc: &Document,
    pkt: Option<&ScenePacket>,
) {
    let (ink, halo) = (
        to_color32(doc.theme.ink_primary),
        to_color32(doc.theme.panel_bg),
    );
    let vis_layers = doc.layer_visibility_map();
    let mut drawn = 0_usize;
    for rec in &doc.records {
        if !rec.visible || !vis_layers.get(&rec.layer).copied().unwrap_or(true) {
            continue;
        }
        let Some(txt) = rec
            .text
            .as_deref()
            .or_else(|| doc.display.view_names.then_some(rec.name.as_str()))
        else {
            continue;
        };
        let Some(anchor_mm) = entity_label_anchor_mm(doc, pkt, rec.id) else {
            continue;
        };
        let Some(pt) = project_mm_to_rect(doc, rect, anchor_mm) else {
            continue;
        };
        let font = FontId::proportional(rec.text_size_pt.unwrap_or(13.5));
        for [dx, dy] in [[-1.0_f32, 0.0], [1.0, 0.0], [0.0, -1.0], [0.0, 1.0]] {
            let at = pt + egui::vec2(dx, dy);
            painter.text(at, Align2::CENTER_CENTER, txt, font.clone(), halo);
        }
        painter.text(pt, Align2::CENTER_CENTER, txt, font, ink);
        drawn += 1;
        if drawn >= MAX_FALLBACK_LABELS {
            break;
        }
    }
}

/// Project a world-space `[x, y, z]` mm coordinate onto `rect` in logical `egui` points.
pub fn project_mm_to_rect(doc: &Document, rect: egui::Rect, p_mm: [f64; 3]) -> Option<egui::Pos2> {
    let (vw, vh) = (
        f64::from(rect.width().max(1.0)),
        f64::from(rect.height().max(1.0)),
    );
    let anc = doc.camera.target_mm();
    let mvp = doc.camera.view_proj_anchored(vw / vh, anc);
    let [sx, sy] = laika_viewer_geometry::project_anchored_pixels(p_mm, anc, &mvp, vw, vh)?;
    let pt = egui::pos2(rect.left() + sx as f32, rect.top() + sy as f32);
    rect.contains(pt).then_some(pt)
}

/// `O(1)` world-space `[x, y, z]` mm anchor for an entity's 3D `Text` or `View Names` label.
pub fn entity_label_anchor_mm(
    doc: &Document,
    pkt: Option<&ScenePacket>,
    id: laika_viewer_model::EntityId,
) -> Option<[f64; 3]> {
    if let (Some(p), Some(row)) = (pkt, doc.row_of(id))
        && let Some((lo, hi)) = p.row_world_bounds(row)
    {
        return Some([0, 1, 2].map(|k| 0.5 * (lo[k] + hi[k])));
    }
    let wb = doc.entity_world_bounds(id)?;
    let c = wb.center();
    Some([c[0], c[1], c[2]])
}

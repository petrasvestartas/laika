//! OpenType `MATH` (`NewCM` + `swash`) 3D viewport `Text` & `View Names` overlay painter
//! for CAD scenes (`text.add` `$F_{ji} = q_{ij}\ell_{ij}$` equations and `view.names`).

use laika_viewer_doc::Document;
use laika_viewer_render::{DisplayStyle, ScenePacket};
use laika_viewer_stage::deck::default_palette;
use laika_viewer_stage::tex::{Expr, Rgba, prose, typeset};
use laika_viewer_stage::{Atlas, Fonts, paint_expr_at};
use laika_viewer_ui_egui::{entity_label_anchor_mm, project_mm_to_rect};
use std::collections::HashMap;
use std::rc::Rc;

const MAX_EXPR_CACHE: usize = 512;
const MAX_DRAWN_LABELS: usize = 256;

/// Cached `NewCM` OpenType `MATH` + `swash` rasterizer painting 3D CAD `Text` and `View Names`.
pub struct CadTextPainter {
    fonts: Rc<Fonts>,
    atlas: Atlas,
    palette: HashMap<String, Rgba>,
    cache: HashMap<String, Expr>,
}

impl CadTextPainter {
    pub fn try_new() -> Option<Self> {
        let fonts = Rc::new(Fonts::embedded().ok()?);
        let atlas = Atlas::new(&fonts);
        Some(Self {
            fonts,
            atlas,
            palette: default_palette(),
            cache: HashMap::new(),
        })
    }

    pub fn paint(
        &mut self,
        painter: &egui::Painter,
        rect: egui::Rect,
        doc: &Document,
        pkt: Option<&ScenePacket>,
    ) {
        let single_sel = (doc.selection.selected.len() == 1).then(|| doc.selection.selected[0]);
        let has_any = doc.display.view_names
            || single_sel.is_some()
            || doc.records.iter().any(|r| r.text.is_some());
        if !has_any {
            return;
        }
        let bg = if doc.display.style == DisplayStyle::Arctic {
            [0.949, 0.949, 0.941, 1.0]
        } else {
            doc.theme.viewport_bg.to_f32_array()
        };
        let default_ink = doc.theme.ink_primary.to_f32_array();
        let clipped = painter.with_clip_rect(rect);
        let vis_layers = doc.layer_visibility_map();
        let mut drawn = 0_usize;

        for rec in &doc.records {
            if !rec.visible || !vis_layers.get(&rec.layer).copied().unwrap_or(true) {
                continue;
            }
            if single_sel == Some(rec.id) && rec.text.is_none() && !doc.display.view_names {
                if let Some(anc) = entity_label_anchor_mm(doc, pkt, rec.id)
                    && let Some(pt) = project_mm_to_rect(doc, rect, anc)
                {
                    paint_nameplate_pill(&clipped, pt, &rec.name);
                }
                continue;
            }
            let raw = rec
                .text
                .as_deref()
                .or_else(|| doc.display.view_names.then_some(rec.name.as_str()));
            let Some(src) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
                continue;
            };
            let Some(anchor_mm) = entity_label_anchor_mm(doc, pkt, rec.id) else {
                continue;
            };
            let Some(pt) = project_mm_to_rect(doc, rect, anchor_mm) else {
                continue;
            };
            let color = rec.face_color.map_or(default_ink, |[r, g, b, a]| {
                [
                    f32::from(r) / 255.0,
                    f32::from(g) / 255.0,
                    f32::from(b) / 255.0,
                    (f32::from(a) / 255.0).max(0.2),
                ]
            });
            let size = rec.text_size_pt.unwrap_or(14.5).clamp(6.0, 96.0);
            let expr = self.layout_expr(src).clone();
            paint_expr_at(&clipped, &mut self.atlas, &expr, pt, size, color, Some(bg));
            drawn += 1;
            if drawn >= MAX_DRAWN_LABELS {
                break;
            }
        }
    }

    fn layout_expr(&mut self, src: &str) -> &Expr {
        if !self.cache.contains_key(src) {
            if self.cache.len() >= MAX_EXPR_CACHE
                && let Some(evict) = self.cache.keys().next().cloned()
            {
                self.cache.remove(&evict);
            }
            let pure_math = src.starts_with('$')
                && src.ends_with('$')
                && src.len() >= 2
                && !src[1..src.len() - 1].contains('$');
            let expr = if pure_math {
                typeset(&self.fonts, &src[1..src.len() - 1], &self.palette, false)
            } else {
                prose(&self.fonts, src, &self.palette, 48.0, true)
            };
            self.cache.insert(src.to_owned(), expr);
        }
        match self.cache.get(src) {
            Some(e) => e,
            None => {
                static EMPTY: Expr = Expr {
                    prims: Vec::new(),
                    w: 0.0,
                    h: 0.0,
                    d: 0.0,
                    align: None,
                    parts: Vec::new(),
                    unknown: Vec::new(),
                };
                &EMPTY
            }
        }
    }
}

/// Paint the square single-selection nameplate badge using `Noto Sans` (zero `NewCM` dependency).
pub fn paint_selection_pill(
    painter: &egui::Painter,
    rect: egui::Rect,
    doc: &Document,
    pkt: Option<&ScenePacket>,
) {
    if doc.display.view_names || doc.selection.selected.len() != 1 {
        return;
    }
    let id = doc.selection.selected[0];
    let Some(rec) = doc.record(id) else { return };
    if !rec.visible || !doc.is_layer_visible(rec.layer) || rec.text.is_some() {
        return;
    }
    if let Some(anc) = entity_label_anchor_mm(doc, pkt, id)
        && let Some(pt) = project_mm_to_rect(doc, rect, anc)
    {
        paint_nameplate_pill(&painter.with_clip_rect(rect), pt, &rec.name);
    }
}

fn paint_nameplate_pill(painter: &egui::Painter, at: egui::Pos2, name: &str) {
    let label = name.trim();
    if label.is_empty() {
        return;
    }
    let ink = egui::Color32::from_rgb(22, 24, 26);
    let font = egui::FontId::proportional(13.0);
    let galley = painter.layout_no_wrap(label.to_owned(), font, ink);
    let pad = egui::vec2(8.0, 3.0);
    let rect = egui::Rect::from_center_size(at, galley.size() + pad * 2.0);
    painter.rect(
        rect,
        0.0,
        egui::Color32::WHITE,
        egui::Stroke::new(1.0_f32, ink),
        egui::StrokeKind::Inside,
    );
    painter.galley(rect.min + pad, galley, ink);
}

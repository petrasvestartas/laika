//! Vector-painted Session Viewer layer row icons (disclosure triangle, independent
//! visibility lamp bulb, padlock, and 9-swatch + RGB colour picker popup) styled
//! strictly from `ThemeTokens`.

use crate::theme::to_color32;
use eframe::egui::{
    self, Color32, Popup, PopupCloseBehavior, Rect, Response, Sense, Shape, Stroke, Vec2,
};
use laika_viewer_model::{LayerId, Rgba8, ThemeTokens};

const SWATCH_GRID: [[(&str, [u8; 3]); 3]; 3] = [
    [
        ("Red", [230, 65, 55]),
        ("Orange", [240, 145, 45]),
        ("Yellow", [240, 210, 60]),
    ],
    [
        ("Green", [60, 170, 100]),
        ("Blue", [65, 130, 225]),
        ("Violet", [160, 85, 210]),
    ],
    [
        ("White", [245, 245, 245]),
        ("Gray", [150, 150, 150]),
        ("Black", [35, 35, 35]),
    ],
];

/// Allocate a fixed-width clickable cell and paint left-aligned truncated text inside it.
pub fn draw_left_label(
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    text: egui::RichText,
    fallback_color: Color32,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let galley = egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        (width - 4.0).max(16.0),
        egui::TextStyle::Body,
    );
    let gy = rect.center().y - galley.size().y * 0.5;
    ui.painter()
        .galley(egui::pos2(rect.left() + 2.0, gy), galley, fallback_color);
    resp
}

/// Paint disclosure arrow (`Some(true)` = unfolded `▾`, `Some(false)` = folded `▸`, `None` = leaf spacer).
pub fn draw_expand_arrow(
    ui: &mut egui::Ui,
    expanded: Option<bool>,
    row_h: f32,
    tokens: &ThemeTokens,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(16.0, row_h), Sense::click());
    if let Some(open) = expanded {
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect.shrink(1.0), 2.0, to_color32(tokens.cell_bg));
        }
        let c = rect.center();
        let pts = if open {
            vec![
                c + Vec2::new(-4.0, -2.0),
                c + Vec2::new(4.0, -2.0),
                c + Vec2::new(0.0, 3.0),
            ]
        } else {
            vec![
                c + Vec2::new(-2.0, -4.0),
                c + Vec2::new(-2.0, 4.0),
                c + Vec2::new(3.0, 0.0),
            ]
        };
        ui.painter().add(Shape::convex_polygon(
            pts,
            to_color32(tokens.ink_primary),
            Stroke::NONE,
        ));
    }
    resp
}

/// Paint Session Viewer lightbulb visibility lamp (`own_on` = layer's own lamp, `effective_on` = ancestor-inherited visibility).
pub fn draw_lamp_icon(
    ui: &mut egui::Ui,
    own_on: bool,
    effective_on: bool,
    row_h: f32,
    tokens: &ThemeTokens,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(20.0, row_h), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect.shrink(1.0), 2.0, to_color32(tokens.cell_bg));
    }
    let scale = row_h / 20.0;
    let c = rect.center();
    let at = |x: f32, y: f32| c + Vec2::new(x, y) * scale;
    let ink = if own_on && !effective_on {
        to_color32(tokens.ink_muted)
    } else {
        to_color32(tokens.ink_primary)
    };
    let stroke = Stroke::new(1.35_f32, ink);
    let fill = match (own_on, effective_on) {
        (true, true) => to_color32(tokens.lamp_lit),
        (true, false) => {
            let l = tokens.lamp_lit;
            Color32::from_rgba_unmultiplied(l.r, l.g, l.b, 95)
        }
        (false, _) => Color32::TRANSPARENT,
    };
    ui.painter()
        .circle(at(0.0, -2.0), 4.2 * scale, fill, stroke);
    for y in [3.2, 5.5] {
        ui.painter().line_segment([at(-2.5, y), at(2.5, y)], stroke);
    }
    if !own_on {
        ui.painter()
            .line_segment([at(-5.8, 6.8), at(5.8, -7.8)], stroke);
    }
    let tip = match (own_on, effective_on) {
        (true, true) => "Hide layer",
        (true, false) => "Layer lamp is On (hidden by parent layer)",
        (false, _) => "Show layer",
    };
    resp.on_hover_text(tip)
}

/// Paint Session Viewer padlock (`own_locked` = layer's own lock, `effective_locked` = ancestor lock).
pub fn draw_lock_icon(
    ui: &mut egui::Ui,
    own_locked: bool,
    effective_locked: bool,
    row_h: f32,
    tokens: &ThemeTokens,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(20.0, row_h), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect.shrink(1.0), 2.0, to_color32(tokens.cell_bg));
    }
    let scale = row_h / 20.0;
    let c = rect.center();
    let at = |x: f32, y: f32| c + Vec2::new(x, y) * scale;
    let stroke = Stroke::new(1.35_f32, to_color32(tokens.ink_primary));
    let fill = if own_locked || effective_locked {
        to_color32(tokens.lock_closed)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect(
        Rect::from_center_size(at(0.0, 2.5), Vec2::new(10.0, 8.0) * scale),
        1.0,
        fill,
        stroke,
        egui::StrokeKind::Inside,
    );
    let dx = if own_locked || effective_locked {
        0.0
    } else {
        3.0
    };
    ui.painter().add(Shape::line(
        vec![
            at(-2.5 + dx, -1.5),
            at(-2.5 + dx, -5.5),
            at(2.5 + dx, -5.5),
            at(2.5 + dx, -1.5),
        ],
        stroke,
    ));
    resp.on_hover_text(if own_locked {
        "Unlock layer"
    } else {
        "Lock layer"
    })
}

/// Draw a layer colour swatch square and its 9-swatch + RGB slider popup; returns hex colour when changed.
pub fn draw_color_swatch_popup(
    ui: &mut egui::Ui,
    layer_id: LayerId,
    current: Rgba8,
    row_h: f32,
    tokens: &ThemeTokens,
) -> Option<String> {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(20.0, row_h), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect.shrink(1.0), 2.0, to_color32(tokens.cell_bg));
    }
    let sq = Rect::from_center_size(rect.center(), Vec2::splat(11.0));
    ui.painter().rect(
        sq,
        1.5,
        to_color32(current),
        Stroke::new(1.0_f32, to_color32(tokens.border_hairline)),
        egui::StrokeKind::Inside,
    );

    let mut chosen: Option<String> = None;
    Popup::menu(&resp)
        .id(egui::Id::new(("laika-layer-swatch", layer_id.0)))
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_min_width(168.0);
            if ui.button("Original Clay").clicked() {
                chosen = Some("original".to_owned());
                ui.close();
            }
            ui.separator();
            for row in SWATCH_GRID {
                ui.horizontal(|ui| {
                    for (label, rgb) in row {
                        let (sr, sresp) =
                            ui.allocate_exact_size(Vec2::new(48.0, 24.0), Sense::click());
                        let fill = Rgba8::rgb(rgb[0], rgb[1], rgb[2]);
                        ui.painter().rect(
                            sr.shrink(2.0),
                            2.0,
                            to_color32(fill),
                            Stroke::new(1.0_f32, to_color32(tokens.border_hairline)),
                            egui::StrokeKind::Inside,
                        );
                        if sresp.on_hover_text(label).clicked() {
                            chosen = Some(format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]));
                            ui.close();
                        }
                    }
                });
            }
            ui.separator();
            let mut rgb = [current.r, current.g, current.b];
            let mut moved = false;
            for (ch, val) in ["R", "G", "B"].into_iter().zip(&mut rgb) {
                moved |= ui.add(egui::Slider::new(val, 0..=255).text(ch)).changed();
            }
            if moved {
                chosen = Some(format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]));
            }
        });
    let _ = resp.on_hover_text("Layer colour");
    chosen
}

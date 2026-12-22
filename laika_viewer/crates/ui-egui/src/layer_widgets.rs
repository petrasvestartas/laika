//! Vector-painted Session Viewer layer/object row widgets: disclosure chevron,
//! current-layer checkmark `✓` / visibility circle, lock triangle, outlined colour square, and `Faces`/`Edges`
//! 9-swatch + RGB colour popup styled strictly from `ThemeTokens`.

use crate::theme::to_color32;
use eframe::egui::{
    self, Color32, Popup, PopupCloseBehavior, Rect, Response, Sense, Shape, Stroke, Vec2,
};
use laika_viewer_model::{Rgba8, ThemeTokens};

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

/// Line width of every row icon: a hairline, as in code editors.
const ICON_LINE_PX: f32 = 1.0;

/// Cell centre moved onto the pixel grid, so hairlines stay sharp instead of blurring over two pixels.
fn icon_center(ui: &egui::Ui, rect: Rect) -> egui::Pos2 {
    egui::emath::GuiRounding::round_to_pixel_center(rect.center(), ui.pixels_per_point())
}

/// Allocate a fixed-width clickable cell and paint left-aligned truncated black text inside it.
pub fn draw_left_label(
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    text: &str,
    ink: Color32,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let galley = egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        (width - 2.0).max(16.0),
        egui::TextStyle::Body,
    );
    let gy = rect.center().y - galley.size().y * 0.5;
    ui.painter()
        .galley(egui::pos2(rect.left() + 2.0, gy), galley, ink);
    resp
}

/// Paint disclosure arrow (`Some(true)` = unfolded `▾`, `Some(false)` = folded `▸`, `None` = leaf spacer).
pub fn draw_expand_arrow(
    ui: &mut egui::Ui,
    expanded: Option<bool>,
    row_h: f32,
    tokens: &ThemeTokens,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_h + 4.0, row_h), Sense::click());
    if let Some(open) = expanded {
        let scale = row_h / 18.0;
        let c = icon_center(ui, rect);
        let at = |x: f32, y: f32| c + Vec2::new(x, y) * scale;
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect.shrink(1.0), 0.0, to_color32(tokens.selection_bg));
        }
        let chevron = if open {
            vec![at(-4.0, -2.0), at(0.0, 2.0), at(4.0, -2.0)]
        } else {
            vec![at(-2.0, -4.0), at(2.0, 0.0), at(-2.0, 4.0)]
        };
        let line = Stroke::new(ICON_LINE_PX, to_color32(tokens.ink_primary));
        ui.painter().add(Shape::line(chevron, line));
    }
    resp.on_hover_text("Expand or collapse")
}

/// Paint the current-layer checkmark `✓`, or the visibility circle: yellow when shown, empty when hidden.
pub fn draw_vis_icon(
    ui: &mut egui::Ui,
    is_current: bool,
    own_on: bool,
    effective_on: bool,
    row_h: f32,
    tokens: &ThemeTokens,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_h + 4.0, row_h), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect.shrink(1.0), 0.0, to_color32(tokens.selection_bg));
    }
    let scale = row_h / 18.0;
    let c = icon_center(ui, rect);
    let at = |x: f32, y: f32| c + Vec2::new(x, y) * scale;
    let ink = to_color32(tokens.ink_primary);
    if is_current {
        ui.painter().add(Shape::line(
            vec![at(-4.0, 0.0), at(-1.0, 3.0), at(4.0, -3.0)],
            Stroke::new(ICON_LINE_PX, ink),
        ));
        return resp.on_hover_text("Current layer: new objects go here");
    }
    let stroke_col = if own_on && !effective_on {
        to_color32(tokens.ink_muted)
    } else {
        ink
    };
    let stroke = Stroke::new(ICON_LINE_PX, stroke_col);
    let fill = match (own_on, effective_on) {
        (true, true) => to_color32(tokens.lamp_lit),
        (true, false) => Color32::from_rgb(232, 220, 176),
        (false, _) => Color32::TRANSPARENT,
    };
    ui.painter().circle(c, 4.0 * scale, fill, stroke);
    resp.on_hover_text(if own_on {
        "Hide object and children"
    } else {
        "Show object and children"
    })
}

/// Clickable `Element features` row: a yellow circle when the outlines are shown, empty when not.
pub fn draw_features_switch(
    ui: &mut egui::Ui,
    shown: bool,
    row_h: f32,
    tokens: &ThemeTokens,
) -> Response {
    let ink = to_color32(tokens.ink_primary);
    let size = Vec2::new(ui.available_width(), row_h);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, 0.0, to_color32(tokens.selection_bg));
    }
    let fill = if shown {
        to_color32(tokens.lamp_lit)
    } else {
        Color32::TRANSPARENT
    };
    let cell = Rect::from_min_size(rect.min, Vec2::splat(row_h));
    let center = icon_center(ui, cell);
    let radius = 4.0 * row_h / 18.0;
    let painter = ui.painter();
    painter.circle(center, radius, fill, Stroke::new(ICON_LINE_PX, ink));
    let font = egui::TextStyle::Body.resolve(ui.style());
    let text_at = center + Vec2::new(row_h * 0.7, 0.0);
    let align = egui::Align2::LEFT_CENTER;
    painter.text(text_at, align, "Element features", font, ink);
    resp.on_hover_text("Show or hide the joint, cut and drill outlines of elements")
}

/// Paint the lock triangle: dashed when locked (by itself or by a parent), solid when free.
pub fn draw_lock_icon(
    ui: &mut egui::Ui,
    own_locked: bool,
    effective_locked: bool,
    row_h: f32,
    tokens: &ThemeTokens,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_h + 4.0, row_h), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect.shrink(1.0), 0.0, to_color32(tokens.selection_bg));
    }
    let scale = row_h / 18.0;
    let c = icon_center(ui, rect);
    let at = |x: f32, y: f32| c + Vec2::new(x, y) * scale;
    let stroke = Stroke::new(ICON_LINE_PX, to_color32(tokens.ink_primary));
    let locked = own_locked || effective_locked;
    let top = at(0.0, -4.0);
    let left = at(-4.5, 4.0);
    let right = at(4.5, 4.0);
    // The outline ends where it starts, so the last side is drawn too.
    let outline = vec![top, right, left, top];
    if locked {
        let (dash, gap) = (2.0 * scale, 1.6 * scale);
        ui.painter()
            .extend(Shape::dashed_line(&outline, stroke, dash, gap));
    } else {
        ui.painter().add(Shape::line(outline, stroke));
    }
    resp.on_hover_text(if locked {
        "Unlock object and children"
    } else {
        "Lock selection of object and children"
    })
}

/// Outlined colour square + `Faces`/`Edges` + `Original` + 9-swatch + RGB popup; returns `(edge_channel, rgb_or_original)`.
pub fn draw_color_swatch_popup(
    ui: &mut egui::Ui,
    salt: u64,
    has_faces: bool,
    face_rgb: Option<[u8; 3]>,
    edge_rgb: Option<[u8; 3]>,
    row_h: f32,
    tokens: &ThemeTokens,
) -> Option<(bool, Option<[u8; 3]>)> {
    let fb = [
        tokens.swatch_fallback.r,
        tokens.swatch_fallback.g,
        tokens.swatch_fallback.b,
    ];
    let shown = face_rgb.unwrap_or(fb);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(row_h + 4.0, row_h), Sense::click());
    if resp.hovered() {
        ui.painter()
            .rect_filled(rect.shrink(1.0), 0.0, to_color32(tokens.selection_bg));
    }
    ui.painter().rect(
        Rect::from_center_size(icon_center(ui, rect), Vec2::splat(8.0 * row_h / 18.0)),
        0.0,
        Color32::from_rgb(shown[0], shown[1], shown[2]),
        Stroke::new(ICON_LINE_PX, to_color32(tokens.ink_primary)),
        egui::StrokeKind::Middle,
    );
    let mut chosen: Option<(bool, Option<[u8; 3]>)> = None;
    Popup::menu(&resp)
        .id(egui::Id::new(("layer-color-menu", salt)))
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let ch_id = egui::Id::new(("layer-color-ch", salt));
            let mut edge = ui
                .ctx()
                .data_mut(|d| d.get_temp::<bool>(ch_id).unwrap_or(false))
                && has_faces;
            if has_faces {
                ui.horizontal(|ui| {
                    for (lbl, val) in [("Faces", false), ("Edges", true)] {
                        if ui.selectable_label(edge == val, lbl).clicked() {
                            edge = val;
                        }
                    }
                });
            } else {
                ui.label("Object and child colors");
            }
            ui.ctx().data_mut(|d| d.insert_temp(ch_id, edge));
            let mut rgb = (if edge { edge_rgb } else { face_rgb }).unwrap_or(fb);
            if ui.button("Original").clicked() {
                chosen = Some((edge, None));
                ui.close();
            }
            ui.separator();
            for row in SWATCH_GRID {
                ui.horizontal(|ui| {
                    for (label, c) in row {
                        let fill = to_color32(Rgba8::rgb(c[0], c[1], c[2]));
                        let btn = egui::Button::new(egui::RichText::new("■").color(fill));
                        if ui
                            .add_sized([48.0, 26.0], btn)
                            .on_hover_text(label)
                            .clicked()
                        {
                            chosen = Some((edge, Some(c)));
                            ui.close();
                        }
                    }
                });
            }
            ui.separator();
            let mut moved = false;
            for (ch, val) in ["R", "G", "B"].into_iter().zip(&mut rgb) {
                moved |= ui.add(egui::Slider::new(val, 0..=255).text(ch)).changed();
            }
            if moved {
                chosen = Some((edge, Some(rgb)));
            }
        });
    let _ = resp.on_hover_text("Change object and child colors");
    chosen
}

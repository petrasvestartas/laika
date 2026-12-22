//! Vector-painted Session Viewer layer/object row widgets: disclosure chevron,
//! current-layer checkmark `✓` / visibility circle, padlock, outlined colour square, and `Faces`/`Edges`
//! 9-swatch + RGB colour popup styled strictly from `ThemeTokens`.

use crate::theme::{IconGrid, to_color32};
use crate::tree_view::COLUMN_PX;
use eframe::egui::{self, Color32, Popup, PopupCloseBehavior, Rect, Response, Sense, Shape, Vec2};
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

/// Allocate a fixed-width clickable cell and paint left-aligned truncated black text inside it.
pub fn draw_left_label(
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    text: &str,
    ink: Color32,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    paint_label(ui, rect, text, ink);
    resp
}

/// Paint one line of text inside `cell`: a long text ends in `…`, and a cell too narrow for a
/// few letters stays empty, so neighbouring texts never overlap.
pub(crate) fn paint_label(ui: &egui::Ui, cell: Rect, text: &str, ink: Color32) {
    let width = cell.width() - 6.0;
    if width < 16.0 {
        return;
    }
    let galley = egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        width,
        egui::TextStyle::Body,
    );
    let top = cell.center().y - galley.size().y * 0.5;
    ui.painter()
        .galley(egui::pos2(cell.left() + 2.0, top), galley, ink);
}

/// Paint the button that hides (`–`) or shows (`+`) a panel, inside `cell`.
pub(crate) fn draw_panel_toggle(
    ui: &egui::Ui,
    cell: Rect,
    open: bool,
    tokens: &ThemeTokens,
) -> Response {
    let resp = ui.interact(cell, ui.id().with("panel-toggle"), Sense::click());
    let grid = IconGrid::new(ui.pixels_per_point(), cell);
    let line = grid.line(to_color32(tokens.ink_primary));
    // Half a unit more on each side covers the pixels at both ends.
    ui.painter()
        .line_segment([grid.at(-4.5, 0.0), grid.at(4.5, 0.0)], line);
    if !open {
        ui.painter()
            .line_segment([grid.at(0.0, -4.5), grid.at(0.0, 4.5)], line);
    }
    resp.on_hover_text("Collapse or expand")
}

/// Paint disclosure arrow (`Some(true)` = unfolded `▾`, `Some(false)` = folded `▸`, `None` = leaf spacer).
pub fn draw_expand_arrow(
    ui: &mut egui::Ui,
    expanded: Option<bool>,
    row_h: f32,
    tokens: &ThemeTokens,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(row_h), Sense::click());
    if let Some(open) = expanded {
        paint_expand_arrow(ui, rect, open, tokens);
        return resp.on_hover_text("Expand or collapse");
    }
    resp
}

pub(crate) fn paint_expand_arrow(ui: &egui::Ui, cell: Rect, open: bool, tokens: &ThemeTokens) {
    let grid = IconGrid::new(ui.pixels_per_point(), cell);
    let at = |x: f32, y: f32| grid.at(x, y);
    let chevron = if open {
        vec![at(-4.0, -2.0), at(0.0, 2.0), at(4.0, -2.0)]
    } else {
        vec![at(-2.0, -4.0), at(2.0, 0.0), at(-2.0, 4.0)]
    };
    let line = grid.line(to_color32(tokens.ink_primary));
    ui.painter().add(Shape::line(chevron, line));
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
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(COLUMN_PX, row_h), Sense::click());
    let grid = IconGrid::new(ui.pixels_per_point(), rect);
    let at = |x: f32, y: f32| grid.at(x, y);
    let ink = to_color32(tokens.ink_primary);
    if is_current {
        ui.painter().add(Shape::line(
            vec![at(-4.0, 0.0), at(-1.0, 3.0), at(4.0, -3.0)],
            grid.line(ink),
        ));
        return resp.on_hover_text("Current layer: new objects go here");
    }
    let stroke_col = if own_on && !effective_on {
        to_color32(tokens.ink_muted)
    } else {
        ink
    };
    let stroke = grid.line(stroke_col);
    let fill = match (own_on, effective_on) {
        (true, true) => to_color32(tokens.lamp_lit),
        (true, false) => Color32::from_rgb(232, 220, 176),
        (false, _) => Color32::TRANSPARENT,
    };
    ui.painter()
        .circle(grid.center, 4.0 * grid.unit, fill, stroke);
    resp.on_hover_text(if own_on {
        "Hide object and children"
    } else {
        "Show object and children"
    })
}

/// Paint the padlock: closed and solid when locked (by itself or by a parent), open when free.
pub fn draw_lock_icon(
    ui: &mut egui::Ui,
    own_locked: bool,
    effective_locked: bool,
    row_h: f32,
    tokens: &ThemeTokens,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(COLUMN_PX, row_h), Sense::click());
    let grid = IconGrid::new(ui.pixels_per_point(), rect);
    let at = |x: f32, y: f32| grid.at(x, y);
    let stroke = grid.line(to_color32(tokens.ink_primary));
    let locked = own_locked || effective_locked;
    let body = Rect::from_min_max(at(-4.0, -1.0), at(4.0, 5.0));
    let fill = if locked {
        stroke.color
    } else {
        Color32::TRANSPARENT
    };
    ui.painter()
        .rect(body, grid.unit, fill, stroke, egui::StrokeKind::Middle);
    // The bow: up the left side, half a circle over the top, and down the right side when locked.
    let mut bow = vec![at(-3.0, -1.0)];
    for step in 0..=8 {
        let angle = std::f32::consts::PI * (1.0 + step as f32 / 8.0);
        bow.push(at(3.0 * angle.cos(), -3.0 + 3.0 * angle.sin()));
    }
    if locked {
        bow.push(at(3.0, -1.0));
    }
    ui.painter().add(Shape::line(bow, stroke));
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
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(COLUMN_PX, row_h), Sense::click());
    // Empty until a colour is chosen.
    let fill = match face_rgb {
        Some([r, g, b]) => Color32::from_rgb(r, g, b),
        None => Color32::TRANSPARENT,
    };
    let grid = IconGrid::new(ui.pixels_per_point(), rect);
    ui.painter().rect(
        Rect::from_min_max(grid.at(-4.0, -4.0), grid.at(4.0, 4.0)),
        0.0,
        fill,
        grid.line(to_color32(tokens.ink_primary)),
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

//! Translates `ThemeTokens` into Session Viewer white/paper `egui::Style` and
//! `egui::Visuals` (`AGENTS.md`: never hard-code colours, radii, or spacing in widgets).

use crate::fonts::install_fonts;
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Stroke, TextStyle, Vec2, Visuals, pos2,
};
use laika_viewer_model::{Rgba8, ThemeTokens};

/// One text size for every panel, menu and the command line.
pub(crate) const TEXT_PX: f32 = 12.0;
/// Height of every panel row, and width of its square icon cells.
pub(crate) const ROW_PX: f32 = 20.0;
/// Free space left and right inside a panel.
pub(crate) const MARGIN_PX: f32 = 8.0;
/// Space between an icon cell and its neighbour.
pub(crate) const CELL_GAP_PX: f32 = 2.0;

pub fn to_color32(c: Rgba8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

/// Apply `Noto Sans` fonts and minimal Session Viewer `ThemeTokens` globally to an `egui::Context`.
pub fn apply_theme_tokens(ctx: &egui::Context, tokens: &ThemeTokens) {
    install_fonts(ctx);
    ctx.set_theme(egui::Theme::Light);

    let mut style = (*ctx.global_style()).clone();
    for text_style in [
        TextStyle::Body,
        TextStyle::Button,
        TextStyle::Monospace,
        TextStyle::Small,
        TextStyle::Heading,
    ] {
        let font = FontId::proportional(TEXT_PX);
        style.text_styles.insert(text_style, font);
    }

    let r = tokens.corner_radius_px.round().clamp(0.0, 16.0) as u8;
    let cr = CornerRadius::same(r);
    let pad = tokens.panel_padding_px.round().clamp(2.0, 24.0) as i8;
    let sp = tokens.item_spacing_px;
    let ink = to_color32(tokens.ink_primary);
    let panel = to_color32(tokens.panel_bg);
    let cell = to_color32(tokens.cell_bg);
    let sel = to_color32(tokens.selection_bg);

    style.spacing.item_spacing = Vec2::new(sp, sp);
    style.spacing.window_margin = Margin::same(pad);
    style.spacing.button_padding = Vec2::new(5.0, 2.0);
    style.spacing.interact_size.y = tokens.row_height_px;

    let mut vis = Visuals::light();
    vis.override_text_color = Some(ink);
    vis.window_fill = panel;
    vis.panel_fill = cell;
    vis.extreme_bg_color = panel;
    vis.faint_bg_color = cell;
    vis.window_stroke = Stroke::NONE;
    vis.window_corner_radius = cr;
    vis.selection.bg_fill = sel;
    vis.selection.stroke = Stroke::new(1.0_f32, ink);
    vis.text_cursor.stroke = Stroke::new(1.0_f32, ink);
    vis.text_cursor.blink = false;
    vis.indent_has_left_vline = false;

    for w in [
        &mut vis.widgets.noninteractive,
        &mut vis.widgets.inactive,
        &mut vis.widgets.hovered,
        &mut vis.widgets.active,
        &mut vis.widgets.open,
    ] {
        w.bg_stroke = Stroke::NONE;
        w.bg_fill = cell;
        w.weak_bg_fill = panel;
        w.fg_stroke = Stroke::new(1.0_f32, ink);
        w.corner_radius = cr;
    }

    style.visuals = vis;
    ctx.set_global_style(style);
}

/// Pixel grid of one icon. Icons are drawn on a grid of units, and a unit is a whole number of
/// screen pixels, so every icon has the same size and sharp lines at any screen scaling.
pub(crate) struct IconGrid {
    pub(crate) center: Pos2,
    /// Length of one unit in points; also the line width.
    pub(crate) unit: f32,
}

impl IconGrid {
    pub(crate) fn new(pixels_per_point: f32, cell: Rect) -> Self {
        let unit_px = pixels_per_point.round().max(1.0);
        // A line of odd width is sharp around the middle of a pixel, one of even width around
        // the border between two pixels.
        let middle = if unit_px % 2.0 == 1.0 { 0.5 } else { 0.0 };
        let snap = |v: f32| ((v * pixels_per_point - middle).round() + middle) / pixels_per_point;
        Self {
            center: pos2(snap(cell.center().x), snap(cell.center().y)),
            unit: unit_px / pixels_per_point,
        }
    }

    /// The point `x` units right of and `y` units below the centre.
    pub(crate) fn at(&self, x: f32, y: f32) -> Pos2 {
        self.center + Vec2::new(x, y) * self.unit
    }

    pub(crate) fn line(&self, ink: Color32) -> Stroke {
        Stroke::new(self.unit, ink)
    }
}

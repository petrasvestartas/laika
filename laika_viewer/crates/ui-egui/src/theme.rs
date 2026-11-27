//! Translates `ThemeTokens` into `egui::Style` and `egui::Visuals` (`AGENTS.md`: never
//! hard-code colours, radii, or spacing inside UI widgets).

use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Vec2, Visuals};
use laika_viewer_model::{Rgba8, ThemeTokens};

pub fn to_color32(c: Rgba8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

/// Apply `tokens` globally to an `egui::Context`.
pub fn apply_theme_tokens(ctx: &egui::Context, tokens: &ThemeTokens) {
    let mut style = (*ctx.global_style()).clone();
    let r = tokens.corner_radius_px.round().clamp(0.0, 32.0) as u8;
    let cr = CornerRadius::same(r);
    let pad = tokens.panel_padding_px.round().clamp(2.0, 32.0) as i8;
    let sp = tokens.item_spacing_px;
    let hairline = Stroke::new(
        tokens.stroke_hairline_px,
        to_color32(tokens.border_hairline),
    );

    style.spacing.item_spacing = Vec2::new(sp, sp);
    style.spacing.window_margin = Margin::same(pad);
    style.spacing.button_padding = Vec2::new(sp * 1.4, sp * 0.75);
    style.spacing.interact_size.y = tokens.row_height_px;

    let mut vis = Visuals::light();
    vis.override_text_color = Some(to_color32(tokens.ink_primary));
    vis.panel_fill = to_color32(tokens.panel_bg);
    vis.window_fill = to_color32(tokens.panel_bg);
    vis.extreme_bg_color = to_color32(tokens.cell_bg);
    vis.faint_bg_color = to_color32(tokens.cell_bg);
    vis.window_stroke = hairline;
    vis.window_corner_radius = cr;

    let sw = tokens.stroke_hairline_px;
    vis.widgets.noninteractive.bg_fill = to_color32(tokens.panel_bg);
    vis.widgets.noninteractive.bg_stroke = hairline;
    vis.widgets.noninteractive.fg_stroke = Stroke::new(sw, to_color32(tokens.ink_primary));
    vis.widgets.noninteractive.corner_radius = cr;

    vis.widgets.inactive.bg_fill = to_color32(tokens.cell_bg);
    vis.widgets.inactive.bg_stroke = hairline;
    vis.widgets.inactive.fg_stroke = Stroke::new(sw, to_color32(tokens.ink_primary));
    vis.widgets.inactive.corner_radius = cr;

    vis.widgets.hovered.bg_fill = to_color32(tokens.panel_bg);
    vis.widgets.hovered.bg_stroke = Stroke::new(sw, to_color32(tokens.accent_primary));
    vis.widgets.hovered.fg_stroke = Stroke::new(sw, to_color32(tokens.accent_primary));
    vis.widgets.hovered.corner_radius = cr;

    vis.widgets.active.bg_fill = to_color32(tokens.accent_primary);
    vis.widgets.active.bg_stroke = Stroke::new(sw, to_color32(tokens.accent_primary));
    vis.widgets.active.fg_stroke = Stroke::new(sw, to_color32(tokens.panel_bg));
    vis.widgets.active.corner_radius = cr;

    vis.selection.bg_fill = to_color32(tokens.accent_primary);
    vis.selection.stroke = Stroke::new(sw, to_color32(tokens.panel_bg));

    style.visuals = vis;
    ctx.set_global_style(style);
}

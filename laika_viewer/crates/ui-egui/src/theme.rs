//! Translates `ThemeTokens` into crisp Session Viewer white/paper `egui::Style` and
//! `egui::Visuals` (`AGENTS.md`: never hard-code colours, radii, or spacing in widgets).

use crate::fonts::install_fonts;
use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, Stroke, TextStyle, Vec2, Visuals};
use laika_viewer_model::{Rgba8, ThemeTokens};

pub fn to_color32(c: Rgba8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

/// Apply `Noto Sans` fonts and minimal white `ThemeTokens` globally to an `egui::Context`.
pub fn apply_theme_tokens(ctx: &egui::Context, tokens: &ThemeTokens) {
    install_fonts(ctx);
    ctx.set_theme(egui::Theme::Light);

    let mut style = (*ctx.global_style()).clone();
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(14.0));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(13.5));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::proportional(13.5));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(12.0));
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::proportional(14.5));

    let r = tokens.corner_radius_px.round().clamp(0.0, 16.0) as u8;
    let cr = CornerRadius::same(r);
    let pad = tokens.panel_padding_px.round().clamp(2.0, 24.0) as i8;
    let sp = tokens.item_spacing_px;
    let hairline = Stroke::new(
        tokens.stroke_hairline_px,
        to_color32(tokens.border_hairline),
    );
    let ink = to_color32(tokens.ink_primary);
    let panel = to_color32(tokens.panel_bg);
    let cell = to_color32(tokens.cell_bg);
    let sel = to_color32(tokens.selection_bg);

    style.spacing.item_spacing = Vec2::new(sp, sp);
    style.spacing.window_margin = Margin::same(pad);
    style.spacing.button_padding = Vec2::new(6.0, 2.0);
    style.spacing.interact_size.y = tokens.row_height_px;

    let mut vis = Visuals::light();
    vis.override_text_color = Some(ink);
    vis.panel_fill = panel;
    vis.window_fill = panel;
    vis.extreme_bg_color = panel;
    vis.faint_bg_color = cell;
    vis.window_stroke = hairline;
    vis.window_corner_radius = cr;
    vis.selection.bg_fill = sel;
    vis.selection.stroke = Stroke::new(1.0_f32, ink);
    vis.text_cursor.stroke = Stroke::new(1.5_f32, ink);
    vis.text_cursor.blink = false;
    vis.indent_has_left_vline = false;

    for w in [
        &mut vis.widgets.noninteractive,
        &mut vis.widgets.inactive,
        &mut vis.widgets.open,
    ] {
        w.bg_stroke = Stroke::NONE;
        w.bg_fill = cell;
        w.weak_bg_fill = panel;
        w.fg_stroke = Stroke::new(1.0_f32, ink);
        w.corner_radius = cr;
    }
    vis.widgets.hovered.bg_stroke = hairline;
    vis.widgets.hovered.bg_fill = sel;
    vis.widgets.hovered.weak_bg_fill = cell;
    vis.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, ink);
    vis.widgets.hovered.corner_radius = cr;

    vis.widgets.active.bg_stroke = hairline;
    vis.widgets.active.bg_fill = sel;
    vis.widgets.active.weak_bg_fill = sel;
    vis.widgets.active.fg_stroke = Stroke::new(1.0_f32, ink);
    vis.widgets.active.corner_radius = cr;

    style.visuals = vis;
    ctx.set_global_style(style);
}

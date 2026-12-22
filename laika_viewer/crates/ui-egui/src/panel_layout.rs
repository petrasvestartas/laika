//! Window layout of the `Layers` panel and the command line: divider lines that resize or
//! hide a panel, and three-dot grips that move it to the opposite side of the window.

use crate::theme::{IconGrid, to_color32};
use crate::workbench::LaikaWorkbench;
use eframe::egui::emath::GuiRounding;
use eframe::egui::{
    self, CursorIcon, Id, LayerId, Order, Painter, Pos2, Rect, Response, Sense, Stroke, Vec2,
};
use laika_viewer_model::ThemeTokens;
use serde::{Deserialize, Serialize};

/// Width of the strip that stays when the `Layers` panel is hidden.
pub(crate) const HIDDEN_LAYERS_PX: f32 = 36.0;
/// Height of the command line without its history.
pub(crate) const COMMAND_ROW_PX: f32 = 30.0;
/// A divider is drawn one pixel wide but can be grabbed over this distance.
const GRAB_PX: f32 = 6.0;
const MIN_LAYERS_PX: f32 = 180.0;
const MIN_COMMAND_PX: f32 = 64.0;
/// The largest part of the window one panel may take.
const MAX_SHARE: f32 = 0.75;

/// Where the panels are and how large they are; `None` means the default size.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelLayout {
    pub layers_on_left: bool,
    pub layers_hidden: bool,
    pub layers_width: Option<f32>,
    pub graph_height: Option<f32>,
    pub command_on_top: bool,
    pub command_height: Option<f32>,
}

/// Keep `size` between `min` and the allowed share of the window, also in a tiny window.
fn fit_size(size: f32, min: f32, window: f32) -> f32 {
    let max = (window * MAX_SHARE).max(min);
    if size.is_finite() {
        size.clamp(min, max)
    } else {
        min
    }
}

impl PanelLayout {
    pub(crate) fn layers_px(&self, window_width: f32) -> f32 {
        if self.layers_hidden {
            return HIDDEN_LAYERS_PX;
        }
        let default_width = (window_width / 3.0).clamp(240.0, 413.0);
        let width = self.layers_width.unwrap_or(default_width);
        fit_size(width, MIN_LAYERS_PX, window_width)
    }

    pub(crate) fn command_px(&self, expanded: bool, window_height: f32) -> f32 {
        if !expanded {
            return COMMAND_ROW_PX;
        }
        let height = self.command_height.unwrap_or(140.0);
        fit_size(height, MIN_COMMAND_PX, window_height)
    }

    /// Follow the dragged divider; less than half of the smallest width hides the panel.
    pub(crate) fn drag_layers_to(&mut self, width: f32) {
        self.layers_hidden = width < MIN_LAYERS_PX * 0.5;
        if !self.layers_hidden {
            self.layers_width = Some(width.max(MIN_LAYERS_PX));
        }
    }

    /// Follow the dragged divider; returns whether the history is open at this height.
    pub(crate) fn drag_command_to(&mut self, height: f32) -> bool {
        let expanded = height > (COMMAND_ROW_PX + MIN_COMMAND_PX) * 0.5;
        if expanded {
            self.command_height = Some(height.max(MIN_COMMAND_PX));
        }
        expanded
    }
}

/// Draw the divider `line` (a rectangle without thickness) and report clicks and drags on it.
pub(crate) fn divider(ui: &egui::Ui, id: &str, line: Rect, tokens: &ThemeTokens) -> Response {
    let vertical = line.height() > line.width();
    let (grow, cursor) = if vertical {
        (Vec2::new(GRAB_PX, 0.0), CursorIcon::ResizeHorizontal)
    } else {
        (Vec2::new(0.0, GRAB_PX), CursorIcon::ResizeVertical)
    };
    let grab = line.expand2(grow * 0.5);
    let resp = ui.interact(grab, Id::new(id), Sense::click_and_drag());
    let resp = resp.on_hover_and_drag_cursor(cursor);
    let painter = ui.ctx().layer_painter(ui.layer_id());
    paint_hairline(&painter, line.min, line.max, tokens);
    resp
}

/// Draw an upright or level line of one screen pixel.
pub(crate) fn hairline(ui: &egui::Ui, start: Pos2, end: Pos2, tokens: &ThemeTokens) {
    paint_hairline(ui.painter(), start, end, tokens);
}

fn paint_hairline(painter: &Painter, start: Pos2, end: Pos2, tokens: &ThemeTokens) {
    let scaling = painter.pixels_per_point();
    let stroke = Stroke::new(1.0 / scaling, to_color32(tokens.border_hairline));
    // Moved to the middle of a pixel so it never blurs over two.
    let snapped = start.round_to_pixel_center(scaling);
    if start.x == end.x {
        painter.vline(snapped.x, start.y..=end.y, stroke);
    } else {
        painter.hline(start.x..=end.x, snapped.y, stroke);
    }
}

/// Three dots that move a panel when dragged.
pub(crate) fn grip(
    ui: &egui::Ui,
    id: &str,
    cell: Rect,
    upright: bool,
    tokens: &ThemeTokens,
) -> Response {
    let resp = ui.interact(cell, Id::new(id), Sense::drag());
    let grid = IconGrid::new(ui.pixels_per_point(), cell);
    for offset in [-4.0, 0.0, 4.0] {
        let (x, y) = if upright {
            (0.0, offset)
        } else {
            (offset, 0.0)
        };
        // A square dot fills whole pixels, so the three dots look the same.
        let dot = Rect::from_min_max(grid.at(x - 0.5, y - 0.5), grid.at(x + 1.5, y + 1.5));
        ui.painter()
            .rect_filled(dot, 0.0, to_color32(tokens.ink_muted));
    }
    let cursor = if resp.dragged() {
        CursorIcon::Grabbing
    } else {
        CursorIcon::Grab
    };
    let resp = resp.on_hover_and_drag_cursor(cursor);
    if resp.dragged() {
        return resp;
    }
    resp.on_hover_text("Drag to move the panel")
}

/// Shade the place where a dragged panel will land.
fn show_target(ctx: &egui::Context, target: Rect, tokens: &ThemeTokens) {
    let layer = LayerId::new(Order::Foreground, Id::new("panel-target"));
    let shade = to_color32(tokens.ink_primary).gamma_multiply(0.12);
    ctx.layer_painter(layer).rect_filled(target, 0.0, shade);
}

impl LaikaWorkbench {
    /// Divider between the `Layers` panel and the 3D view: drag to resize or hide, double-click
    /// to hide or show.
    pub(crate) fn layers_divider(&mut self, ui: &egui::Ui, panel: Rect) {
        let layout = &mut self.ui_state.layout;
        // The outermost pixel of the panel; the 3D view starts right beside it.
        let x = if layout.layers_on_left {
            panel.right() - 0.5
        } else {
            panel.left() + 0.5
        };
        let line = Rect::from_x_y_ranges(x..=x, panel.y_range());
        let resp = divider(ui, "layers-divider", line, &self.doc.theme);
        if resp.double_clicked() {
            layout.layers_hidden = !layout.layers_hidden;
        } else if resp.dragged()
            && let Some(pointer) = resp.interact_pointer_pos()
        {
            let width = if layout.layers_on_left {
                pointer.x - panel.left()
            } else {
                panel.right() - pointer.x
            };
            layout.drag_layers_to(width);
        }
    }

    /// Divider between the command line and the 3D view: drag to open, resize or close the
    /// history, double-click to open or close it.
    pub(crate) fn command_divider(&mut self, ui: &egui::Ui, panel: Rect) {
        let layout = &mut self.ui_state.layout;
        let y = if layout.command_on_top {
            panel.bottom() - 0.5
        } else {
            panel.top() + 0.5
        };
        let line = Rect::from_x_y_ranges(panel.x_range(), y..=y);
        let resp = divider(ui, "command-divider", line, &self.doc.theme);
        if resp.double_clicked() {
            self.ui_state.command_expanded = !self.ui_state.command_expanded;
        } else if resp.dragged()
            && let Some(pointer) = resp.interact_pointer_pos()
        {
            let height = if layout.command_on_top {
                pointer.y - panel.top()
            } else {
                panel.bottom() - pointer.y
            };
            self.ui_state.command_expanded = layout.drag_command_to(height);
        }
    }

    /// Dock the `Layers` panel on the half of the window where its grip is released.
    pub(crate) fn layers_grip(&mut self, ui: &egui::Ui, cell: Rect) {
        let resp = grip(ui, "layers-grip", cell, false, &self.doc.theme);
        let Some(pointer) = resp.interact_pointer_pos() else {
            return;
        };
        let window = ui.ctx().content_rect();
        let on_left = pointer.x < window.center().x;
        if resp.drag_stopped() {
            self.ui_state.layout.layers_on_left = on_left;
        } else if on_left != self.ui_state.layout.layers_on_left {
            let width = self.ui_state.layout.layers_px(window.width());
            let mut target = window;
            if on_left {
                target.set_right(window.left() + width);
            } else {
                target.set_left(window.right() - width);
            }
            show_target(ui.ctx(), target, &self.doc.theme);
        }
    }

    /// Dock the command line at the top or bottom, where its grip is released.
    pub(crate) fn command_grip(&mut self, ui: &egui::Ui, cell: Rect) {
        let resp = grip(ui, "command-grip", cell, true, &self.doc.theme);
        let Some(pointer) = resp.interact_pointer_pos() else {
            return;
        };
        let window = ui.ctx().content_rect();
        let on_top = pointer.y < window.center().y;
        if resp.drag_stopped() {
            self.ui_state.layout.command_on_top = on_top;
        } else if on_top != self.ui_state.layout.command_on_top {
            let expanded = self.ui_state.command_expanded;
            let height = self.ui_state.layout.command_px(expanded, window.height());
            let mut target = window;
            if on_top {
                target.set_bottom(window.top() + height);
            } else {
                target.set_top(window.bottom() - height);
            }
            show_target(ui.ctx(), target, &self.doc.theme);
        }
    }
}

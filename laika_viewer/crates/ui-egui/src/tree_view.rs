//! Shared look of the `Layers` tree and the `Graph` table: title bar, column header, rows with
//! alternating colours, and the lines that connect a row to its parent.

use crate::panel_layout::hairline;
use crate::theme::{IconGrid, MARGIN_PX, ROW_PX, to_color32};
use eframe::egui::{self, Align2, Rect, Sense, TextStyle, pos2, vec2};
use laika_viewer_model::ThemeTokens;

/// Height of the title bar of a panel section.
pub(crate) const TITLE_PX: f32 = 24.0;
/// Width of the `Show`, `Lock` and `Color` columns.
pub(crate) const COLUMN_PX: f32 = 38.0;
/// How much further right each level of the tree starts.
pub(crate) const INDENT_PX: f32 = 16.0;
/// Deeper rows keep this indentation, so their names stay readable.
const MAX_INDENT: usize = 8;
const COLUMNS: [&str; 3] = ["Show", "Lock", "Color"];

/// Place of a row in the tree: its level, and at which levels more rows follow below it.
#[derive(Clone, Copy, Default)]
pub(crate) struct Branch {
    pub(crate) depth: usize,
    /// Bit `n` is set when the row at level `n` has another sibling below.
    more: u32,
}

impl Branch {
    pub(crate) fn child(self, is_last: bool) -> Self {
        let depth = self.depth + 1;
        let bit = if is_last || depth > 31 { 0 } else { 1 << depth };
        Self {
            depth,
            more: self.more | bit,
        }
    }

    pub(crate) fn continues(self, level: usize) -> bool {
        level < 32 && self.more & (1 << level) != 0
    }

    pub(crate) fn indent_px(self) -> f32 {
        self.depth.min(MAX_INDENT) as f32 * INDENT_PX
    }
}

/// Width left for the name after the three icon columns.
pub(crate) fn name_px(available: f32) -> f32 {
    (available - 3.0 * COLUMN_PX - MARGIN_PX).max(24.0)
}

/// Allocate the title bar of a section; `bottom_line` separates it from an open section.
pub(crate) fn title_bar(ui: &mut egui::Ui, title: &str, tokens: &ThemeTokens) -> Rect {
    let size = vec2(ui.available_width(), TITLE_PX);
    let (bar, _) = ui.allocate_exact_size(size, Sense::hover());
    let left = pos2(bar.left() + MARGIN_PX, bar.center().y);
    let ink = to_color32(tokens.ink_primary);
    let font = TextStyle::Body.resolve(ui.style());
    ui.painter()
        .text(left, Align2::LEFT_CENTER, title, font, ink);
    bar
}

/// Draw the last pixel row of `bar`; what follows below never covers it.
pub(crate) fn bottom_line(ui: &egui::Ui, bar: Rect, tokens: &ThemeTokens) {
    let y = bar.bottom() - 1.0 / ui.pixels_per_point();
    hairline(ui, pos2(bar.left(), y), pos2(bar.right(), y), tokens);
}

/// Allocate a header row, with a line below it.
pub(crate) fn header_bar(ui: &mut egui::Ui, tokens: &ThemeTokens) -> Rect {
    let size = vec2(ui.available_width(), ROW_PX);
    let (bar, _) = ui.allocate_exact_size(size, Sense::hover());
    bottom_line(ui, bar, tokens);
    bar
}

/// Write a column title, and draw the line at the left border of its column.
pub(crate) fn header_cell(ui: &egui::Ui, cell: Rect, title: &str, tokens: &ThemeTokens) {
    let ink = to_color32(tokens.ink_muted);
    let font = TextStyle::Body.resolve(ui.style());
    ui.painter()
        .text(cell.center(), Align2::CENTER_CENTER, title, font, ink);
    let top = cell.left_top() + vec2(0.0, 4.0);
    let bottom = cell.left_bottom() - vec2(0.0, 4.0);
    hairline(ui, top, bottom, tokens);
}

/// Column titles of the `Layers` tree.
pub(crate) fn tree_header(ui: &mut egui::Ui, tokens: &ThemeTokens) {
    let bar = header_bar(ui, tokens);
    let left = pos2(bar.left() + MARGIN_PX, bar.center().y);
    let ink = to_color32(tokens.ink_muted);
    let font = TextStyle::Body.resolve(ui.style());
    ui.painter()
        .text(left, Align2::LEFT_CENTER, "Name", font, ink);
    let mut x = bar.right() - MARGIN_PX - 3.0 * COLUMN_PX;
    for title in COLUMNS {
        let cell = Rect::from_x_y_ranges(x..=x + COLUMN_PX, bar.y_range());
        header_cell(ui, cell, title, tokens);
        x += COLUMN_PX;
    }
}

/// Fill the background of the row at the cursor. `top` is where the first row starts, so a row
/// keeps its colour while the list scrolls.
pub(crate) fn paint_row(ui: &egui::Ui, top: f32, selected: bool, tokens: &ThemeTokens) {
    let y = ui.cursor().top();
    let row = Rect::from_x_y_ranges(ui.max_rect().x_range(), y..=y + ROW_PX);
    let index = ((y - top) / ROW_PX).round() as i64;
    if selected {
        // A lighter tone of the selection colour in the 3D view.
        let fill = to_color32(tokens.row_selected).gamma_multiply(0.4);
        ui.painter().rect_filled(row, 0.0, fill);
    } else if index % 2 != 0 {
        let fill = to_color32(tokens.cell_bg);
        ui.painter().rect_filled(row, 0.0, fill);
    }
}

/// Draw the lines from the parents to the row at the cursor.
pub(crate) fn paint_branch(ui: &egui::Ui, branch: Branch, has_arrow: bool, tokens: &ThemeTokens) {
    if branch.depth == 0 || branch.depth > MAX_INDENT {
        return;
    }
    let corner = ui.cursor().min;
    let (top, bottom) = (corner.y, corner.y + ROW_PX);
    let middle = corner.y + ROW_PX * 0.5;
    for level in 1..=branch.depth {
        // The middle of the arrow of the parent at this level.
        let left = corner.x + (level - 1) as f32 * INDENT_PX;
        let cell = Rect::from_min_size(pos2(left, top), vec2(ROW_PX, ROW_PX));
        let x = IconGrid::new(ui.pixels_per_point(), cell).center.x;
        let is_own = level == branch.depth;
        if branch.continues(level) {
            hairline(ui, pos2(x, top), pos2(x, bottom), tokens);
        } else if is_own {
            hairline(ui, pos2(x, top), pos2(x, middle), tokens);
        }
        if is_own {
            let length = if has_arrow { 10.0 } else { 22.0 };
            hairline(ui, pos2(x, middle), pos2(x + length, middle), tokens);
        }
    }
}

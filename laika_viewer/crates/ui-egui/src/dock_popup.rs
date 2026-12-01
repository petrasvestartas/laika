//! Floating completion popup (`egui::Area` anchored above `Command:`) and `Up`/`Down`/`Tab`
//! keyboard navigation for `LaikaWorkbench`.

use crate::command_dock::move_cursor_to_end;
use crate::completion::{CompletionItem, completion_choices, resolve_submitted_line};
use crate::theme::to_color32;
use crate::workbench::LaikaWorkbench;
use eframe::egui::{self, Align2, Area, Frame, Id, Margin, Order, ScrollArea, Stroke};

impl LaikaWorkbench {
    pub(crate) fn apply_dock_key_nav(
        &mut self,
        ctx: &egui::Context,
        id: Id,
        nav: isize,
        tab: bool,
        enter: bool,
        pending: &mut Option<String>,
    ) {
        let choices = completion_choices(&self.ui_state.command_input);
        if nav != 0 && !choices.is_empty() {
            self.ui_state.completion_visible = true;
            self.browsed_popup = true;
            let n = choices.len() as isize;
            self.ui_state.completion_index =
                (self.ui_state.completion_index as isize + nav).rem_euclid(n) as usize;
        }
        if !choices.is_empty() {
            self.ui_state.completion_index = self.ui_state.completion_index.min(choices.len() - 1);
        }
        if tab && let Some(item) = choices.get(self.ui_state.completion_index) {
            self.ui_state.command_input.clone_from(&item.insert);
            self.ui_state.completion_visible = item.insert.ends_with(' ');
            self.browsed_popup = false;
            move_cursor_to_end(ctx, id, &self.ui_state.command_input);
        }
        if enter {
            let chosen = self
                .browsed_popup
                .then(|| choices.get(self.ui_state.completion_index))
                .flatten();
            submit_line(&mut self.ui_state.command_input, pending, true, chosen);
            self.ui_state.completion_visible = false;
            self.browsed_popup = false;
        }
    }

    pub(crate) fn draw_completion_popup(
        &mut self,
        ctx: &egui::Context,
        edit_rect: egui::Rect,
        dock_top: f32,
        choices: &[CompletionItem],
    ) -> Option<CompletionItem> {
        let t = &self.doc.theme;
        let border = Stroke::new(t.stroke_hairline_px, to_color32(t.border_hairline));
        let mut clicked = None;
        Area::new(Id::new("laika-command-completions"))
            .pivot(Align2::LEFT_BOTTOM)
            .fixed_pos(egui::pos2(edit_rect.left(), (dock_top - 1.0).max(24.0)))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(to_color32(t.panel_bg))
                    .stroke(border)
                    .inner_margin(Margin::same(5))
                    .show(ui, |ui| {
                        ui.set_width(210.0);
                        ScrollArea::vertical()
                            .id_salt("laika-comp-scroll")
                            .max_height(210.0)
                            .show(ui, |ui| {
                                for (idx, item) in choices.iter().enumerate() {
                                    let sel = idx == self.ui_state.completion_index;
                                    let r = ui.selectable_label(sel, &item.display);
                                    if sel && self.browsed_popup {
                                        r.scroll_to_me(None);
                                    }
                                    if r.clicked() {
                                        clicked = Some(item.clone());
                                    }
                                }
                            });
                    });
            });
        clicked
    }
}

pub(crate) fn submit_line(
    input: &mut String,
    pending: &mut Option<String>,
    complete: bool,
    browsed: Option<&CompletionItem>,
) {
    if let Some(item) = browsed {
        if item.run_immediately {
            *pending = Some(item.display.clone());
        } else {
            input.clone_from(&item.insert);
        }
        return;
    }
    let line = if complete {
        resolve_submitted_line(input)
    } else {
        input.trim().to_owned()
    };
    if !line.is_empty() {
        *pending = Some(line);
    }
}

//! Floating completion popup (`egui::Area` anchored above `Command:`), inline ghost
//! suffix painter, and `Up`/`Down`/`Tab`/`Enter`/`Escape` dispatch for `LaikaWorkbench`.

use crate::command_dock::move_cursor_to_end;
use crate::completion::{CompletionItem, completion_choices, resolve_submitted_line};
use crate::theme::to_color32;
use crate::workbench::LaikaWorkbench;
use eframe::egui::{
    self, Align2, Area, Color32, FontId, Frame, Id, Margin, Order, ScrollArea, Stroke,
};

impl LaikaWorkbench {
    pub(crate) fn paint_inline_ghost(
        &self,
        ui: &egui::Ui,
        resp: &egui::Response,
        muted: Color32,
        ink: Color32,
    ) {
        if resp.has_focus() && self.ui_state.command_input.is_empty() {
            let cy = resp.rect.center().y;
            ui.painter().vline(
                resp.rect.left(),
                (cy - 7.0)..=(cy + 7.0),
                Stroke::new(1.5_f32, ink),
            );
            return;
        }
        let typed = self.ui_state.command_input.as_str();
        if !self.ui_state.completion_visible || typed.is_empty() || typed.ends_with(' ') {
            return;
        }
        let choices = completion_choices(typed);
        let Some(item) = choices.get(self.ui_state.completion_index) else {
            return;
        };
        if !item
            .display
            .to_ascii_lowercase()
            .starts_with(&typed.to_ascii_lowercase())
            || item.display.chars().count() <= typed.chars().count()
        {
            return;
        }
        let suffix: String = item.display.chars().skip(typed.chars().count()).collect();
        let font = FontId::proportional(14.0);
        let w = ui.fonts_mut(|f| {
            f.layout_no_wrap(typed.to_owned(), font.clone(), ink)
                .size()
                .x
        });
        let pos = egui::pos2(resp.rect.left() + w + 2.0, resp.rect.center().y);
        if pos.x + 8.0 < resp.rect.right() {
            ui.painter()
                .text(pos, Align2::LEFT_CENTER, suffix, font, muted);
        }
    }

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
        Area::new(Id::new("command-completions"))
            .pivot(Align2::LEFT_BOTTOM)
            .fixed_pos(egui::pos2(edit_rect.left(), dock_top.max(22.0)))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(to_color32(t.panel_bg))
                    .stroke(border)
                    .inner_margin(Margin::same(5))
                    .show(ui, |ui| {
                        ui.set_width(216.0);
                        ScrollArea::vertical()
                            .id_salt("command-choices")
                            .max_height(220.0)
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

    pub(crate) fn finish_dock_command(&mut self, cancel: bool, pending: Option<String>) {
        if cancel {
            self.ui_state.command_input.clear();
            self.ui_state.completion_visible = false;
            self.browsed_popup = false;
            self.invoke("select.clear", serde_json::json!({}));
        } else if let Some(cmd) = pending {
            self.ui_state.command_input.clear();
            self.ui_state.completion_visible = false;
            let _ = self.execute_line(&cmd);
        }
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

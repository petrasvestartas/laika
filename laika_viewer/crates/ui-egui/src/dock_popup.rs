//! Floating completion popup (`egui::Area` beside `Command:`, on the side of the 3D view), inline ghost
//! suffix painter, and `Up`/`Down`/`Tab`/`Enter`/`Escape` dispatch for `LaikaWorkbench`.

use crate::command_dock::{DockKeyInput, move_cursor_to_end};
use crate::completion::{CompletionItem, resolve_submitted_line_with};
use crate::stage_ext::ExtraVerb;
use crate::theme::{TEXT_PX, to_color32};
use crate::workbench::LaikaWorkbench;
use eframe::egui::{
    self, Align2, Area, Color32, FontId, Frame, Id, Margin, Order, ScrollArea, Stroke,
};
use laika_viewer_doc::Document;
use std::sync::Arc;

impl LaikaWorkbench {
    pub(crate) fn paint_inline_ghost(
        &self,
        ui: &egui::Ui,
        resp: &egui::Response,
        muted: Color32,
        ink: Color32,
        choices: &[CompletionItem],
    ) {
        if resp.has_focus() && self.ui_state.command_input.is_empty() {
            let cy = resp.rect.center().y;
            ui.painter().vline(
                resp.rect.left(),
                (cy - 6.0)..=(cy + 6.0),
                Stroke::new(1.0_f32, ink),
            );
            return;
        }
        let typed = self.ui_state.command_input.as_str();
        if !self.ui_state.completion_visible || typed.is_empty() || typed.ends_with(' ') {
            return;
        }
        let Some(item) = choices.get(self.ui_state.completion_index) else {
            return;
        };
        let Some(head) = item.display.get(..typed.len()) else {
            return;
        };
        if !head.eq_ignore_ascii_case(typed) || item.display.len() <= typed.len() {
            return;
        }
        let suffix = &item.display[typed.len()..];
        let font = FontId::proportional(TEXT_PX);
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
        keys: DockKeyInput,
        choices: &[CompletionItem],
        extra: &[ExtraVerb],
        pending: &mut Option<String>,
    ) {
        if keys.nav != 0 && !choices.is_empty() {
            self.ui_state.completion_visible = true;
            self.browsed_popup = true;
            let n = choices.len() as isize;
            self.ui_state.completion_index =
                (self.ui_state.completion_index as isize + keys.nav).rem_euclid(n) as usize;
        }
        if !choices.is_empty() {
            self.ui_state.completion_index = self.ui_state.completion_index.min(choices.len() - 1);
        }
        if keys.tab
            && let Some(item) = choices.get(self.ui_state.completion_index)
        {
            self.ui_state.command_input.clone_from(&item.insert);
            self.ui_state.completion_visible = item.insert.ends_with(' ');
            self.browsed_popup = false;
            move_cursor_to_end(ctx, id, &self.ui_state.command_input);
        }
        if keys.enter {
            let chosen = if self.browsed_popup {
                choices.get(self.ui_state.completion_index)
            } else {
                None
            };
            submit_line(
                &mut self.ui_state.command_input,
                pending,
                true,
                chosen,
                extra,
            );
            self.ui_state.completion_visible = false;
            self.browsed_popup = false;
        }
    }

    pub(crate) fn draw_completion_popup(
        &mut self,
        ctx: &egui::Context,
        edit_rect: egui::Rect,
        dock: egui::Rect,
        choices: &[CompletionItem],
    ) -> Option<CompletionItem> {
        let t = &self.doc.theme;
        let border = Stroke::new(t.stroke_hairline_px, to_color32(t.border_hairline));
        let (pivot, y) = if self.ui_state.layout.command_on_top {
            (Align2::LEFT_TOP, dock.bottom())
        } else {
            (Align2::LEFT_BOTTOM, dock.top().max(22.0))
        };
        let mut clicked = None;
        Area::new(Id::new("command-completions"))
            .pivot(pivot)
            .fixed_pos(egui::pos2(edit_rect.left(), y))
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
    extra: &[ExtraVerb],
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
        resolve_submitted_line_with(input, extra)
    } else {
        input.trim().to_owned()
    };
    if !line.is_empty() {
        *pending = Some(line);
    }
}

/// What the right end of the command line says about the selection: the name of one object, or
/// how many are selected.
pub(crate) fn selection_label(doc: &Document) -> String {
    let selection = &doc.selection;
    let count = selection.selected.len() + selection.copies.len();
    if count > 1 {
        return format!("{count} objects");
    }
    if let Some(id) = selection.selected.first() {
        return doc.record(*id).map_or(String::new(), |r| r.name.clone());
    }
    if let Some(copy) = selection.copies.first() {
        let name = doc.record(copy.entity).map_or("", |r| r.name.as_str());
        return format!("{name} [{}]", copy.index);
    }
    String::new()
}

/// Lay out one line of text; a text wider than `max_width` ends in `…`.
pub(crate) fn short_text(
    ui: &egui::Ui,
    text: &str,
    ink: Color32,
    max_width: f32,
) -> Arc<egui::Galley> {
    let text = egui::RichText::new(text).color(ink);
    egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        max_width,
        egui::TextStyle::Body,
    )
}

//! Thin, crisp white Session Viewer bottom Command Dock with `1 px` `#d2d2d2` top rule,
//! expandable scrollable history, inline option chips, and minimal `Run` / `Esc` controls.

use crate::completion::{active_option_chips, completion_choices};
use crate::dock_popup::submit_line;
use crate::keys::key_to_command_char;
use crate::theme::to_color32;
use crate::workbench::LaikaWorkbench;
use eframe::egui::{
    self, Align, Color32, CursorIcon, Event, FontId, Frame, Id, Key, Layout, Margin, Modifiers,
    Panel, RichText, ScrollArea, Stroke, TextEdit,
};

pub const COMMAND_INPUT_ID: &str = "laika-command-input";

pub fn command_input_egui_id() -> Id {
    Id::new(COMMAND_INPUT_ID)
}

pub(crate) fn move_cursor_to_end(ctx: &egui::Context, id: Id, text: &str) {
    if let Some(mut state) = TextEdit::load_state(ctx, id) {
        let end = egui::text::CCursor::new(text.chars().count());
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::one(end)));
        TextEdit::store_state(ctx, id, state);
    }
}

fn read_dock_keys(ui: &mut egui::Ui, id: Id) -> (isize, bool, bool, bool) {
    if !ui.memory(|m| m.has_focus(id)) {
        return (0, false, false, false);
    }
    ui.input_mut(|i| {
        let has_text = i
            .events
            .iter()
            .any(|e| matches!(e, Event::Text(_) | Event::Paste(_)));
        if !has_text {
            let synth: Vec<Event> = i
                .events
                .iter()
                .filter_map(|ev| match ev {
                    Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } if !modifiers.command && !modifiers.ctrl && !modifiers.alt => {
                        key_to_command_char(*key, modifiers.shift)
                            .map(|ch| Event::Text(ch.to_string()))
                    }
                    _ => None,
                })
                .collect();
            i.events.extend(synth);
        }
        let d = if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
            1
        } else if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
            -1
        } else {
            0
        };
        (
            d,
            i.consume_key(Modifiers::NONE, Key::Tab),
            i.consume_key(Modifiers::NONE, Key::Enter),
            i.consume_key(Modifiers::NONE, Key::Escape),
        )
    })
}

fn draw_history_pane(
    ui: &mut egui::Ui,
    history: &[String],
    full_x: egui::Rangef,
    border: Stroke,
    ink: Color32,
    muted: Color32,
) {
    let h = (ui.available_height() - 30.0).max(24.0);
    ScrollArea::vertical()
        .id_salt("laika_cmd_history")
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .max_height(h)
        .show(ui, |ui| {
            if history.is_empty() {
                ui.label(RichText::new("Type a command (Arctic, Layers On, Box)").color(muted));
            } else {
                for line in history {
                    ui.label(RichText::new(line).color(ink));
                }
            }
        });
    ui.painter().hline(full_x, ui.cursor().top(), border);
    ui.add_space(4.0);
}

impl LaikaWorkbench {
    pub(crate) fn show_bottom_command_dock(&mut self, root: &mut egui::Ui) {
        let t = self.doc.theme.clone();
        let border = Stroke::new(t.stroke_hairline_px, to_color32(t.border_hairline));
        let (bg, ink, muted) = (
            to_color32(t.panel_bg),
            to_color32(t.ink_primary),
            to_color32(t.ink_muted),
        );
        let panel = if self.ui_state.command_expanded {
            Panel::bottom("laika_dock_open")
                .default_size(96.0)
                .size_range(68.0..=240.0)
                .resizable(true)
        } else {
            Panel::bottom("laika_dock_closed").exact_size(32.0)
        };
        let (mut pending, mut cancel) = (None, false);
        let (mut edit_rect, mut dock_top) = (egui::Rect::NOTHING, 0.0_f32);
        let margin = Margin {
            left: 10,
            right: 22,
            top: 4,
            bottom: 4,
        };

        let full_x = root.max_rect().x_range();
        panel
            .show_separator_line(false)
            .frame(Frame::new().fill(bg).inner_margin(margin))
            .show_inside(root, |ui| {
                dock_top = ui.max_rect().top() - 4.0;
                ui.painter().hline(full_x, dock_top, border);
                if self.ui_state.command_expanded {
                    draw_history_pane(ui, &self.ui_state.history, full_x, border, ink, muted);
                }

                let id = command_input_egui_id();
                let (nav, tab, enter, esc) = read_dock_keys(ui, id);
                let size = egui::vec2(ui.available_width(), 22.0);
                ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
                    ui.label(RichText::new("Command:").color(ink));

                    let chips = active_option_chips(&self.ui_state.command_input);
                    let chips_w = if chips.is_empty() {
                        0.0
                    } else {
                        (chips.len() as f32) * 38.0 + 8.0
                    };
                    let use_status =
                        !self.ui_state.command_expanded && !self.ui_state.status_line.is_empty();
                    let hint = if use_status {
                        self.ui_state.status_line.as_str()
                    } else {
                        "Type a command"
                    };
                    let fw = (ui.available_width() - 108.0 - chips_w).max(60.0);
                    let resp = ui.add_sized(
                        [fw, 22.0],
                        TextEdit::singleline(&mut self.ui_state.command_input)
                            .id(id)
                            .font(FontId::proportional(14.0))
                            .vertical_align(Align::Center)
                            .frame(Frame::NONE)
                            .hint_text(RichText::new(hint).color(muted)),
                    );
                    edit_rect = resp.rect;
                    if resp.has_focus() && self.ui_state.command_input.is_empty() {
                        let cy = resp.rect.center().y;
                        ui.painter().vline(
                            resp.rect.left() + 1.0,
                            (cy - 7.0)..=(cy + 7.0),
                            Stroke::new(1.5_f32, ink),
                        );
                    }
                    if resp.changed() {
                        self.ui_state.completion_index = 0;
                        self.ui_state.completion_visible =
                            !self.ui_state.command_input.trim().is_empty();
                        self.browsed_popup = false;
                    }
                    for &(lbl, cmd) in chips {
                        let r = ui
                            .add(egui::Button::new(RichText::new(lbl).size(12.5)).stroke(border))
                            .on_hover_cursor(CursorIcon::PointingHand);
                        if r.clicked() {
                            pending = Some(cmd.to_owned());
                        }
                    }
                    if ui.button("Run").clicked() {
                        submit_line(&mut self.ui_state.command_input, &mut pending, false, None);
                    }
                    if ui.button("Esc").clicked() || esc {
                        cancel = true;
                        resp.surrender_focus();
                    }
                    let exp_lbl = if self.ui_state.command_expanded {
                        "–"
                    } else {
                        "+"
                    };
                    if ui.button(exp_lbl).on_hover_text("Toggle history").clicked() {
                        self.ui_state.command_expanded = !self.ui_state.command_expanded;
                    }
                });

                self.apply_dock_key_nav(ui.ctx(), id, nav, tab, enter, &mut pending);
            });

        let choices = completion_choices(&self.ui_state.command_input);
        if self.ui_state.completion_visible
            && !choices.is_empty()
            && edit_rect.width() > 0.0
            && let Some(picked) =
                self.draw_completion_popup(root.ctx(), edit_rect, dock_top, &choices)
        {
            if picked.run_immediately {
                pending = Some(picked.display);
            } else {
                self.ui_state.command_input = picked.insert;
                let id = command_input_egui_id();
                root.memory_mut(|m| m.request_focus(id));
                move_cursor_to_end(root.ctx(), id, &self.ui_state.command_input);
            }
        }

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

//! Session Viewer Command Dock: pure white `30 px` strip at the bottom (or top), a divider
//! line that opens the history when dragged, `Command:` prompt, inline clickable option words, ghost completion suffix, expandable
//! history, the name of the selected object, and the single `+` / `–` collapse toggle on the far right.

use crate::completion::{CompletionItem, active_option_chips_with, completion_choices_with};
use crate::dock_popup::{selection_label, short_text};
use crate::keys::key_to_command_char;
use crate::layer_widgets::draw_panel_toggle;
use crate::panel_layout::{COMMAND_ROW_PX, whole_pixels};
use crate::stage_ext::StageIntegration;
use crate::theme::{CELL_GAP_PX, MARGIN_PX, ROW_PX, TEXT_PX, to_color32};
use crate::workbench::LaikaWorkbench;
use eframe::egui::{
    self, Align, Color32, CursorIcon, Event, FontId, Frame, Id, Key, Layout, Margin, Modifiers,
    Panel, RichText, ScrollArea, Sense, TextEdit,
};

/// Height of the line you type in: the closed command line without its margins.
const INPUT_ROW_PX: f32 = COMMAND_ROW_PX - 8.0;

pub const COMMAND_INPUT_ID: &str = "laika-command-input";

pub fn command_input_egui_id() -> Id {
    Id::new(COMMAND_INPUT_ID)
}

#[derive(Clone, Copy, Default)]
pub(crate) struct DockKeyInput {
    pub nav: isize,
    pub tab: bool,
    pub enter: bool,
    pub esc: bool,
}

pub(crate) fn select_text_range(ctx: &egui::Context, id: Id, start: usize, end: usize) {
    if let Some(mut state) = TextEdit::load_state(ctx, id) {
        let a = egui::text::CCursor::new(start);
        let b = egui::text::CCursor::new(end);
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::two(a, b)));
        TextEdit::store_state(ctx, id, state);
    }
}

pub(crate) fn move_cursor_to_end(ctx: &egui::Context, id: Id, text: &str) {
    let end = text.chars().count();
    select_text_range(ctx, id, end, end);
}

fn read_dock_keys(ui: &mut egui::Ui, id: Id, rect_hint: egui::Rect) -> DockKeyInput {
    let wheel = ui.input_mut(|i| {
        let over = i.pointer.hover_pos().is_some_and(|p| rect_hint.contains(p));
        if !over {
            return 0;
        }
        let dy: f32 = i
            .events
            .iter()
            .filter_map(|e| match e {
                Event::MouseWheel { delta, .. } => Some(delta.y),
                _ => None,
            })
            .sum();
        if dy > 0.0 {
            -1
        } else if dy < 0.0 {
            1
        } else {
            0
        }
    });
    if wheel != 0 {
        ui.memory_mut(|m| m.request_focus(id));
    }
    if !ui.memory(|m| m.has_focus(id)) {
        return DockKeyInput {
            nav: wheel,
            ..DockKeyInput::default()
        };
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
        let nav = if wheel != 0 {
            wheel
        } else if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
            1
        } else if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
            -1
        } else {
            0
        };
        DockKeyInput {
            nav,
            tab: i.consume_key(Modifiers::NONE, Key::Tab),
            enter: i.consume_key(Modifiers::NONE, Key::Enter),
            esc: i.consume_key(Modifiers::NONE, Key::Escape),
        }
    })
}

/// Past commands, starting at the same x as the word `Command:` below them.
fn draw_history_pane(ui: &mut egui::Ui, history: &[String], ink: Color32) {
    let h = (ui.available_height() - INPUT_ROW_PX).max(0.0);
    ScrollArea::vertical()
        .id_salt("command-history")
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .max_height(h)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for line in history {
                ui.add(egui::Label::new(RichText::new(line).color(ink)).wrap());
            }
        });
}

impl LaikaWorkbench {
    pub(crate) fn show_bottom_command_dock(&mut self, root: &mut egui::Ui) {
        let t = self.doc.theme.clone();
        let (bg, ink, muted) = (
            to_color32(t.panel_bg),
            to_color32(t.ink_primary),
            to_color32(t.ink_muted),
        );
        let on_top = self.ui_state.layout.command_on_top;
        let expanded = self.ui_state.command_expanded;
        let window_h = root.available_height();
        let height = whole_pixels(root, self.ui_state.layout.command_px(expanded, window_h));
        let panel = if on_top {
            Panel::top("command-line-top")
        } else {
            Panel::bottom("command-line")
        };
        // In the browser the page's corner link covers the bottom right 20 px.
        let covered = cfg!(target_arch = "wasm32") && !on_top;
        let margin = Margin {
            left: MARGIN_PX as i8,
            right: if covered { 22 } else { MARGIN_PX as i8 },
            ..Margin::same(4)
        };
        let (mut pending, mut cancel) = (None, false);
        let mut edit_rect = egui::Rect::NOTHING;
        let mut choices: Vec<CompletionItem> = Vec::new();
        let extra = self
            .stage_ext
            .as_deref()
            .map_or(&[][..], StageIntegration::extra_verbs);

        let shown = panel
            .exact_size(height)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(bg).inner_margin(margin))
            .show_inside(root, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(CELL_GAP_PX, 0.0);
                if self.ui_state.command_expanded {
                    draw_history_pane(ui, &self.ui_state.history, ink);
                }

                let id = command_input_egui_id();
                // The wheel browses completions over the input row and scrolls the history above it.
                let mut row = ui.max_rect();
                row.set_top(row.bottom() - COMMAND_ROW_PX);
                let keys = read_dock_keys(ui, id, row);
                cancel |= keys.esc;
                let size = egui::vec2(ui.available_width(), INPUT_ROW_PX);
                ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
                    let prompt = RichText::new("Command:").color(ink);
                    let prompt = ui.add(egui::Label::new(prompt).selectable(false));
                    self.command_handle(ui, prompt.rect);
                    ui.add_space(4.0);
                    ui.spacing_mut().item_spacing.x = 6.0;

                    let chips = active_option_chips_with(&self.ui_state.command_input, extra);
                    for &(lbl, cmd) in chips {
                        let r = ui
                            .add(
                                egui::Label::new(RichText::new(lbl).strong()).sense(Sense::click()),
                            )
                            .on_hover_cursor(CursorIcon::PointingHand);
                        if r.clicked() {
                            pending = Some(cmd.to_owned());
                        }
                    }

                    let use_status =
                        !self.ui_state.command_expanded && !self.ui_state.status_line.is_empty();
                    let hint = if !chips.is_empty() {
                        ""
                    } else if use_status {
                        self.ui_state.status_line.as_str()
                    } else {
                        "Type a command"
                    };
                    let chosen = selection_label(&self.doc);
                    let chosen = short_text(ui, &chosen, muted, ui.available_width() * 0.4);
                    let chosen_w = chosen.size().x + 6.0;
                    let fw = (ui.available_width() - ROW_PX - 6.0 - chosen_w).max(40.0);
                    let resp = ui.add_sized(
                        [fw, INPUT_ROW_PX],
                        TextEdit::singleline(&mut self.ui_state.command_input)
                            .id(id)
                            .font(FontId::proportional(TEXT_PX))
                            .vertical_align(Align::Center)
                            .frame(Frame::NONE)
                            .clip_text(true)
                            .hint_text(RichText::new(hint).color(muted)),
                    );
                    edit_rect = resp.rect;
                    if resp.changed() {
                        self.ui_state.completion_index = 0;
                        self.ui_state.completion_visible =
                            !self.ui_state.command_input.trim().is_empty();
                        self.browsed_popup = false;
                    }
                    if self.ui_state.completion_visible || keys.nav != 0 || keys.tab || keys.enter {
                        choices = completion_choices_with(&self.ui_state.command_input, extra);
                    }
                    self.paint_inline_ghost(ui, &resp, muted, ink, &choices);
                    if keys.esc {
                        resp.surrender_focus();
                    }
                    ui.add(egui::Label::new(chosen).selectable(false));
                    let size = egui::Vec2::splat(ROW_PX);
                    let (cell, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                    if draw_panel_toggle(ui, cell, expanded, &t).clicked() {
                        self.ui_state.command_expanded = !expanded;
                    }
                });
                if self.ui_state.completion_visible || keys.nav != 0 || keys.tab || keys.enter {
                    self.apply_dock_key_nav(ui.ctx(), id, keys, &choices, extra, &mut pending);
                }
            });

        let dock = shown.response.rect;
        self.command_divider(root, dock);
        if self.ui_state.completion_visible
            && !choices.is_empty()
            && edit_rect.width() > 0.0
            && let Some(picked) = self.draw_completion_popup(root.ctx(), edit_rect, dock, &choices)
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
        self.finish_dock_command(cancel, pending);
    }
}

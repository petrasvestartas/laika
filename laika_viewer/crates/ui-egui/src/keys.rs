//! Session Viewer & Rhino3D keyboard ergonomics (`F` Fit, `A` Arctic, `H` Hide,
//! `S` Show, `F10` Controls, `Delete`/`Backspace` Delete, `Esc` step-down/clear,
//! `Enter` repeat `last_command`, `Ctrl/Cmd+Z` Undo, `Ctrl+Y`/`Ctrl+Shift+Z` Redo,
//! `Ctrl/Cmd+A` Select All, and Rhino-style type-anywhere handoff to `Command:`).

use crate::command_dock::command_input_egui_id;
use crate::workbench::LaikaWorkbench;
use eframe::egui::{self, Event, Key, Popup};
use laika_viewer_doc::SelectionMode;
use serde_json::json;

/// Single-key canvas shortcuts executed instead of opening the command line when `command_input` is empty.
pub fn canvas_shortcut_command(text: &str) -> Option<&'static str> {
    match text {
        "f" | "F" => Some("view.fit"),
        "a" | "A" => Some("view.arctic"),
        "h" | "H" => Some("select.hide"),
        "s" | "S" => Some("select.show"),
        _ => None,
    }
}

pub(crate) fn key_to_command_char(key: Key, shift: bool) -> Option<char> {
    let base = match key {
        Key::A => 'a',
        Key::B => 'b',
        Key::C => 'c',
        Key::D => 'd',
        Key::E => 'e',
        Key::F => 'f',
        Key::G => 'g',
        Key::H => 'h',
        Key::I => 'i',
        Key::J => 'j',
        Key::K => 'k',
        Key::L => 'l',
        Key::M => 'm',
        Key::N => 'n',
        Key::O => 'o',
        Key::P => 'p',
        Key::Q => 'q',
        Key::R => 'r',
        Key::S => 's',
        Key::T => 't',
        Key::U => 'u',
        Key::V => 'v',
        Key::W => 'w',
        Key::X => 'x',
        Key::Y => 'y',
        Key::Z => 'z',
        Key::Space => return Some(' '),
        Key::Comma => return Some(','),
        Key::Num0 => return Some('0'),
        Key::Num1 => return Some('1'),
        Key::Num2 => return Some('2'),
        Key::Num3 => return Some('3'),
        Key::Num4 => return Some('4'),
        Key::Num5 => return Some('5'),
        Key::Num6 => return Some('6'),
        Key::Num7 => return Some('7'),
        Key::Num8 => return Some('8'),
        Key::Num9 => return Some('9'),
        Key::Period => return Some('.'),
        Key::Minus => return Some(if shift { '_' } else { '-' }),
        _ => return None,
    };
    Some(if shift {
        base.to_ascii_uppercase()
    } else {
        base
    })
}

impl LaikaWorkbench {
    pub(crate) fn handle_canvas_keys(&mut self, ui: &mut egui::Ui) {
        let cmd_id = command_input_egui_id();
        if self.ui_state.gizmo_number_box.is_some() {
            ui.memory_mut(|m| m.surrender_focus(cmd_id));
            return;
        }
        let cmd_focused = ui.memory(|m| m.has_focus(cmd_id));
        let any_popup = Popup::is_any_open(ui.ctx());
        let text_busy = cmd_focused || self.is_renaming_layer() || any_popup;

        if text_busy && (!cmd_focused || !self.ui_state.command_input.is_empty()) {
            return;
        }

        let (undo, redo, sel_all, f10, has_shortcut_mod) = ui.input(|i| {
            let sc = i.modifiers.command || i.modifiers.ctrl;
            (
                sc && !i.modifiers.shift && i.key_pressed(Key::Z),
                (sc && i.key_pressed(Key::Y)) || (sc && i.modifiers.shift && i.key_pressed(Key::Z)),
                sc && i.key_pressed(Key::A),
                i.key_pressed(Key::F10),
                sc || i.modifiers.alt,
            )
        });
        if undo {
            return self.invoke("doc.undo", json!({}));
        }
        if redo {
            return self.invoke("doc.redo", json!({}));
        }
        if sel_all {
            return self.invoke("select.all", json!({}));
        }
        if f10 {
            let next = if self.doc.selection.mode == SelectionMode::Controls {
                "object"
            } else {
                "controls"
            };
            return self.invoke("select.mode", json!({ "mode": next }));
        }
        if text_busy || has_shortcut_mod {
            return;
        }

        let empty_draft = self.ui_state.command_input.trim().is_empty();
        let (shortcut_cmd, del, esc, enter, start_typing) = ui.input(|i| {
            let mut chars: Vec<char> = Vec::new();
            for ev in &i.events {
                if let Event::Text(t) = ev {
                    chars.extend(t.chars().filter(|c| !c.is_control()));
                }
            }
            if chars.is_empty() {
                for ev in &i.events {
                    if let Event::Key {
                        key,
                        pressed: true,
                        repeat: false,
                        modifiers,
                        ..
                    } = ev
                        && !modifiers.command
                        && !modifiers.ctrl
                        && !modifiers.alt
                        && let Some(ch) = key_to_command_char(*key, modifiers.shift)
                        && ch != ' '
                    {
                        chars.push(ch);
                    }
                }
            }
            let paste = i
                .events
                .iter()
                .any(|ev| matches!(ev, Event::Paste(t) if !t.is_empty()));
            let sc = if empty_draft && !paste && chars.len() == 1 {
                let mut buf = [0_u8; 4];
                canvas_shortcut_command(chars[0].encode_utf8(&mut buf))
            } else if empty_draft && !paste && chars.is_empty() {
                if i.key_pressed(Key::F) {
                    Some("view.fit")
                } else if i.key_pressed(Key::A) {
                    Some("view.arctic")
                } else if i.key_pressed(Key::H) {
                    Some("select.hide")
                } else if i.key_pressed(Key::S) {
                    Some("select.show")
                } else {
                    None
                }
            } else {
                None
            };
            let typing = sc.is_none() && (paste || !chars.is_empty());
            (
                sc,
                empty_draft && (i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace)),
                i.key_pressed(Key::Escape),
                empty_draft && i.key_pressed(Key::Enter),
                typing,
            )
        });

        if let Some(cmd_id_str) = shortcut_cmd {
            self.invoke(cmd_id_str, json!({}));
        } else if del {
            self.invoke("transform.delete", json!({}));
        } else if esc {
            self.ui_state.command_input.clear();
            self.ui_state.completion_visible = false;
            if self.doc.selection.escape() {
                self.doc.bump_revision();
                self.ui_state.push_log("Selection cleared".to_owned());
            } else {
                self.invoke("select.clear", json!({}));
            }
        } else if enter {
            let prev = self.ui_state.last_command.clone();
            if !prev.is_empty() {
                let _ = self.execute_line(&prev);
            }
        } else if start_typing && self.ui_state.show_command_dock {
            ui.memory_mut(|m| m.request_focus(cmd_id));
            self.ui_state.completion_visible = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_viewer_doc::Document;
    use laika_viewer_render::DisplayStyle;

    #[test]
    fn canvas_shortcuts_and_type_anywhere_command_handoff_work_cleanly() {
        let ctx = egui::Context::default();
        crate::fonts::install_fonts(&ctx);
        let mut app = LaikaWorkbench::headless(Document::new());

        let mut in_a = egui::RawInput::default();
        in_a.events.push(Event::Key {
            key: Key::A,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        in_a.events.push(Event::Text("a".to_owned()));
        let _ = ctx.run_ui(in_a, |ui| app.run_panels_and_keys(ui));
        assert_eq!(app.doc.display.style, DisplayStyle::Arctic);
        assert!(app.ui_state.command_input.is_empty());

        let mut in_l = egui::RawInput::default();
        in_l.events.push(Event::Key {
            key: Key::L,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::SHIFT,
        });
        let _ = ctx.run_ui(in_l, |ui| app.run_panels_and_keys(ui));
        assert_eq!(app.ui_state.command_input, "L");
        assert!(app.ui_state.completion_visible);

        app.ui_state.command_input.clear();
        app.ui_state.gizmo_number_box = Some(crate::GizmoNumberBox::open(
            laika_viewer_geometry::GizmoHandle::Translate(laika_viewer_geometry::GizmoAxis::Z),
            [100.0, 100.0],
        ));
        let mut in_nb = egui::RawInput::default();
        in_nb.events.push(Event::Text("250".to_owned()));
        let _ = ctx.run_ui(in_nb, |ui| app.run_panels_and_keys(ui));
        assert!(app.ui_state.command_input.is_empty());
    }
}

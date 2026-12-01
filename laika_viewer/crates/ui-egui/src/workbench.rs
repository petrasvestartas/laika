//! `LaikaWorkbench`: thin `eframe::App` shell driving every action through
//! `laika_viewer_engine` dotted commands (`AGENTS.md`).

use crate::state::UiState;
use crate::theme::apply_theme_tokens;
use crate::viewport::ViewportTarget;
use eframe::egui::{self, CentralPanel, Key, Panel};
use laika_viewer_doc::Document;
use laika_viewer_engine::{run_by_id, run_command_line};
use serde_json::json;

/// Shared application struct compiled natively (`apps/laika-viewer`) and to WASM (`laika_viewer`).
pub struct LaikaWorkbench {
    pub doc: Document,
    pub ui_state: UiState,
    ctx: Option<egui::Context>,
    viewport: Option<ViewportTarget>,
    theme_applied: bool,
}

impl LaikaWorkbench {
    pub fn new(cc: &eframe::CreationContext<'_>, doc: Document) -> Self {
        apply_theme_tokens(&cc.egui_ctx, &doc.theme);
        let viewport = cc.wgpu_render_state.as_ref().map(ViewportTarget::new);
        Self {
            doc,
            ui_state: UiState::default(),
            ctx: Some(cc.egui_ctx.clone()),
            viewport,
            theme_applied: true,
        }
    }

    pub fn execute_line(&mut self, line: &str) -> Result<String, String> {
        let res = match run_command_line(&mut self.doc, line) {
            Ok(out) => {
                let entry = format!("{} -> {}", out.command_id, out.message);
                self.ui_state.push_log(entry.clone());
                Ok(entry)
            }
            Err(err) => {
                let msg = format!("Error: {err}");
                self.ui_state.push_log(msg.clone());
                Err(msg)
            }
        };
        if let Some(ctx) = &self.ctx {
            ctx.request_repaint();
        }
        res
    }

    pub(crate) fn invoke(&mut self, id: &str, params: serde_json::Value) {
        match run_by_id(&mut self.doc, id, &params) {
            Ok(out) => self.ui_state.push_log(format!("{id} -> {}", out.message)),
            Err(err) => self.ui_state.push_log(format!("{id} failed: {err}")),
        }
    }

    fn handle_shortcuts(&mut self, ui: &egui::Ui) {
        if ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let (fit, arctic, hide, show, del, undo, redo, sel_all, f10, esc) = ui.input(|i| {
            (
                i.key_pressed(Key::F),
                !i.modifiers.command && i.key_pressed(Key::G),
                !i.modifiers.command && i.key_pressed(Key::H),
                !i.modifiers.command && i.key_pressed(Key::S),
                i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace),
                i.modifiers.command && i.key_pressed(Key::Z) && !i.modifiers.shift,
                (i.modifiers.command && i.key_pressed(Key::Y))
                    || (i.modifiers.command && i.modifiers.shift && i.key_pressed(Key::Z)),
                i.modifiers.command && i.key_pressed(Key::A),
                i.key_pressed(Key::F10),
                i.key_pressed(Key::Escape),
            )
        });
        if esc {
            if self.doc.selection.escape() {
                self.doc.bump_revision();
                self.ui_state
                    .push_log("Esc -> Selection / tool cleared".to_owned());
            }
        } else if f10 {
            let next = if self.doc.selection.mode == laika_viewer_doc::SelectionMode::Controls {
                "object"
            } else {
                "controls"
            };
            self.invoke("select.mode", json!({ "mode": next }));
        } else if fit {
            self.invoke("view.fit", json!({}));
        } else if arctic {
            self.invoke("view.arctic", json!({}));
        } else if hide {
            self.invoke("select.hide", json!({}));
        } else if show {
            self.invoke("select.show", json!({}));
        } else if del {
            self.invoke("transform.delete", json!({}));
        } else if undo {
            self.invoke("doc.undo", json!({}));
        } else if redo {
            self.invoke("doc.redo", json!({}));
        } else if sel_all {
            self.invoke("select.all", json!({}));
        }
    }
}

impl eframe::App for LaikaWorkbench {
    #[cfg(target_arch = "wasm32")]
    fn as_any_mut(&mut self) -> Option<&mut dyn core::any::Any> {
        Some(self)
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if self.ctx.is_none() {
            self.ctx = Some(ui.ctx().clone());
        }
        if !self.theme_applied {
            apply_theme_tokens(ui.ctx(), &self.doc.theme);
            self.theme_applied = true;
        }
        self.handle_shortcuts(ui);

        if self.ui_state.show_toolbar {
            Panel::top("laika_top_bar")
                .exact_size(36.0)
                .show_inside(ui, |ui| self.top_toolbar(ui));
        }

        if self.ui_state.show_command_dock {
            Panel::bottom("laika_cmd_dock")
                .exact_size(58.0)
                .show_inside(ui, |ui| self.bottom_command_dock(ui));
        }
        if self.ui_state.show_layers_panel {
            Panel::left("laika_layers_panel")
                .default_size(230.0)
                .show_inside(ui, |ui| self.left_layers_panel(ui));
        }
        if self.ui_state.show_inspector_panel {
            Panel::right("laika_inspector_panel")
                .default_size(250.0)
                .show_inside(ui, |ui| self.right_inspector_panel(ui));
        }

        CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show_inside(ui, |ui| {
                if self.viewport.is_none()
                    && let Some(rs) = frame.wgpu_render_state()
                {
                    self.viewport = Some(ViewportTarget::new(rs));
                }
                if let (Some(vp), Some(rs)) = (&mut self.viewport, frame.wgpu_render_state()) {
                    vp.draw(ui, rs, &mut self.doc, &mut self.ui_state);
                } else {
                    ui.centered_and_justified(|ui| {
                        ui.label("Initializing WebGPU viewport...");
                    });
                }
            });
    }
}

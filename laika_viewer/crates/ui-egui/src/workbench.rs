//! `LaikaWorkbench`: minimal Session Viewer-inspired `eframe::App` shell driving every
//! action through `laika_viewer_engine` dotted commands (`AGENTS.md`).

use crate::layers_panel::LayersUiState;
use crate::state::UiState;
use crate::theme::apply_theme_tokens;
use crate::viewport::ViewportTarget;
use eframe::egui::{self, CentralPanel};
use laika_viewer_doc::Document;
use laika_viewer_engine::{run_by_id, run_command_line};

/// Shared application struct compiled natively (`apps/laika-viewer`) and to WASM (`laika_viewer`).
pub struct LaikaWorkbench {
    pub doc: Document,
    pub ui_state: UiState,
    pub(crate) layers_ui: LayersUiState,
    pub(crate) browsed_popup: bool,
    pub(crate) ctx: Option<egui::Context>,
    pub(crate) viewport: Option<ViewportTarget>,
    theme_applied: bool,
    last_doc_layers_panel: bool,
}

impl LaikaWorkbench {
    pub fn new(cc: &eframe::CreationContext<'_>, doc: Document) -> Self {
        apply_theme_tokens(&cc.egui_ctx, &doc.theme);
        let viewport = cc.wgpu_render_state.as_ref().map(ViewportTarget::new);
        let last_doc_layers_panel = doc.display.layers_panel;
        let ui_state = UiState {
            show_layers_panel: last_doc_layers_panel,
            ..UiState::default()
        };
        Self {
            doc,
            ui_state,
            layers_ui: LayersUiState::default(),
            browsed_popup: false,
            ctx: Some(cc.egui_ctx.clone()),
            viewport,
            theme_applied: true,
            last_doc_layers_panel,
        }
    }

    /// Construct a GPU-less workbench instance for unit-testing keyboard and panel flows.
    pub fn headless(doc: Document) -> Self {
        let last_doc_layers_panel = doc.display.layers_panel;
        let ui_state = UiState {
            show_layers_panel: last_doc_layers_panel,
            ..UiState::default()
        };
        Self {
            doc,
            ui_state,
            layers_ui: LayersUiState::default(),
            browsed_popup: false,
            ctx: None,
            viewport: None,
            theme_applied: false,
            last_doc_layers_panel,
        }
    }

    pub fn execute_line(&mut self, line: &str) -> Result<String, String> {
        let trimmed = line.trim();
        if let Some(rest) = trimmed
            .strip_prefix("stage")
            .or_else(|| trimmed.strip_prefix("Stage"))
            && (rest.is_empty() || rest.starts_with(char::is_whitespace))
        {
            let arg = rest.trim();
            let msg = if arg.eq_ignore_ascii_case("off")
                || arg.is_empty() && self.ui_state.stage_deck.is_some()
            {
                self.ui_state.stage_deck = None;
                "Stage Off".to_owned()
            } else {
                let deck = if arg.is_empty() { "01" } else { arg };
                self.ui_state.stage_deck = Some(deck.to_owned());
                format!("Stage {deck}")
            };
            self.ui_state.last_command = trimmed.to_owned();
            self.ui_state.record_command(trimmed, &msg);
            return Ok(msg);
        }

        let res = match run_command_line(&mut self.doc, trimmed) {
            Ok(out) => {
                if !matches!(
                    out.command_id.as_str(),
                    "select.clear" | "doc.undo" | "doc.redo"
                ) {
                    self.ui_state.last_command = trimmed.to_owned();
                }
                self.sync_layers_panel_flag();
                self.ui_state.record_command(trimmed, &out.message);
                self.handle_command_io(&out);
                Ok(out.message)
            }
            Err(err) => {
                let msg = format!("{err}");
                self.ui_state.record_command(trimmed, &msg);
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
            Ok(out) => {
                self.sync_layers_panel_flag();
                self.ui_state.record_command(id, &out.message);
                self.handle_command_io(&out);
            }
            Err(err) => self.ui_state.record_command(id, &err.to_string()),
        }
    }

    fn sync_layers_panel_flag(&mut self) {
        if self.doc.display.layers_panel != self.last_doc_layers_panel {
            self.ui_state.show_layers_panel = self.doc.display.layers_panel;
            self.last_doc_layers_panel = self.doc.display.layers_panel;
        } else if self.ui_state.show_layers_panel != self.doc.display.layers_panel {
            self.doc.display.layers_panel = self.ui_state.show_layers_panel;
            self.last_doc_layers_panel = self.ui_state.show_layers_panel;
        }
    }

    pub(crate) fn run_panels_and_keys(&mut self, ui: &mut egui::Ui) {
        if !self.theme_applied {
            apply_theme_tokens(ui.ctx(), &self.doc.theme);
            self.theme_applied = true;
        }
        self.poll_file_io(ui);
        self.sync_layers_panel_flag();
        self.handle_canvas_keys(ui);
        if self.ui_state.show_command_dock {
            self.show_bottom_command_dock(ui);
        }
        if self.ui_state.show_layers_panel {
            self.show_right_layers_panel(ui);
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
        self.run_panels_and_keys(ui);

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

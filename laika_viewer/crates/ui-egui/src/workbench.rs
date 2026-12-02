//! `LaikaWorkbench`: minimal Session Viewer-inspired `eframe::App` shell driving every
//! action through `laika_viewer_engine` dotted commands (`AGENTS.md`) and delegating
//! `?stage=` / `Stage <deck>` presentations to `StageIntegration`.

use crate::layers_panel::LayersUiState;
use crate::stage_ext::{StageIntegration, paint_fallback_cad_text};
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
    pub stage_ext: Option<Box<dyn StageIntegration>>,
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
            stage_ext: None,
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
            stage_ext: None,
            layers_ui: LayersUiState::default(),
            browsed_popup: false,
            ctx: None,
            viewport: None,
            theme_applied: false,
            last_doc_layers_panel,
        }
    }

    /// Attach the `L6` `StageHost` presentation & OpenType `MATH` TeX overlay implementation.
    pub fn with_stage(mut self, ext: Box<dyn StageIntegration>) -> Self {
        self.stage_ext = Some(ext);
        self
    }

    pub fn execute_line(&mut self, line: &str) -> Result<String, String> {
        let trimmed = line.trim();
        if let Some(msg) = self.try_stage_command(trimmed) {
            self.ui_state.last_command = trimmed.to_owned();
            self.ui_state.record_command(trimmed, &msg);
            if let Some(ctx) = &self.ctx {
                ctx.request_repaint();
            }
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

    fn try_stage_command(&mut self, trimmed: &str) -> Option<String> {
        let rest = trimmed
            .strip_prefix("stage")
            .or_else(|| trimmed.strip_prefix("Stage"))?;
        if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
            return None;
        }
        let toks: Vec<&str> = rest.split_whitespace().collect();
        if toks.first().is_some_and(|t| t.eq_ignore_ascii_case("off"))
            || (toks.is_empty() && self.ui_state.stage_deck.is_some())
        {
            self.ui_state.stage_deck = None;
            return Some("Stage Off".to_owned());
        }
        let deck = toks.first().copied().unwrap_or("01");
        self.ui_state.stage_deck = Some(deck.to_owned());
        self.ui_state.stage_chapter = None;
        self.ui_state.stage_step = None;
        for &tok in toks.iter().skip(1) {
            if tok.eq_ignore_ascii_case("dark") || tok.eq_ignore_ascii_case("light") {
                self.ui_state.stage_theme = Some(tok.to_ascii_lowercase());
            } else if let Ok(n) = tok.parse::<usize>() {
                if self.ui_state.stage_chapter.is_none() {
                    self.ui_state.stage_chapter = Some(n);
                } else {
                    self.ui_state.stage_step = Some(n);
                }
            }
        }
        Some(format!("Stage {deck}"))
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

    #[cfg(target_arch = "wasm32")]
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        use wasm_bindgen::JsCast;
        if let Some(c) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("canvas"))
            .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok())
        {
            let (bw, bh, r) = (
                c.width() as f32,
                c.height() as f32,
                c.get_bounding_client_rect(),
            );
            let (cw, ch) = (r.width() as f32, r.height() as f32);
            if bw > 0.0 && bh > 0.0 && cw > 0.0 && ch > 0.0 {
                let (dpr, zoom) = ((bw / cw).clamp(0.5, 8.0), ctx.zoom_factor().max(0.25));
                raw_input.screen_rect = Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(cw / zoom, ch / zoom),
                ));
                if let Some(vp) = raw_input.viewports.get_mut(&egui::ViewportId::ROOT) {
                    vp.native_pixels_per_point = Some(dpr);
                }
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if self.ctx.is_none() {
            self.ctx = Some(ui.ctx().clone());
        }
        if !self.theme_applied {
            apply_theme_tokens(ui.ctx(), &self.doc.theme);
            self.theme_applied = true;
        }
        if self.ui_state.stage_deck.is_some()
            && let Some(mut ext) = self.stage_ext.take()
        {
            CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show_inside(ui, |ui| {
                    if ext.show_stage(ui, frame, &mut self.ui_state) {
                        ui.ctx().request_repaint();
                    }
                });
            self.stage_ext = Some(ext);
            return;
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
                    let vp_rect = ui.available_rect_before_wrap();
                    vp.draw(ui, rs, &mut self.doc, &mut self.ui_state);
                    let painter = ui.painter_at(vp_rect);
                    let pkt = Some(&vp.cached_packet);
                    if let Some(ext) = &mut self.stage_ext {
                        ext.paint_cad_text(&painter, vp_rect, &self.doc, pkt);
                    } else {
                        paint_fallback_cad_text(&painter, vp_rect, &self.doc, pkt);
                    }
                    if let Some(msg) = &self.ui_state.loading_scene {
                        crate::theme::paint_loading_badge(&painter, vp_rect, &self.doc.theme, msg);
                    }
                } else {
                    ui.centered_and_justified(|ui| {
                        ui.label("Initializing WebGPU viewport...");
                    });
                }
            });
    }
}

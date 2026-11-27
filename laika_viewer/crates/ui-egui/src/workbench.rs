//! `LaikaWorkbench`: thin `eframe::App` shell driving every action through
//! `laika_viewer_engine` dotted commands (`AGENTS.md`).

use crate::state::UiState;
use crate::theme::{apply_theme_tokens, to_color32};
use crate::viewport::ViewportTarget;
use eframe::egui::{self, CentralPanel, Key, Panel, RichText, ScrollArea};
use laika_viewer_doc::Document;
use laika_viewer_engine::{matching_commands, run_by_id, run_command_line};
use laika_viewer_render::DisplayStyle;
use serde_json::json;

/// Shared application struct compiled natively (`apps/laika-viewer`) and to WASM (`laika_viewer`).
pub struct LaikaWorkbench {
    pub doc: Document,
    pub ui_state: UiState,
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
            viewport,
            theme_applied: true,
        }
    }

    pub fn execute_line(&mut self, line: &str) -> Result<String, String> {
        match run_command_line(&mut self.doc, line) {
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
        }
    }

    fn invoke(&mut self, id: &str, params: serde_json::Value) {
        match run_by_id(&mut self.doc, id, &params) {
            Ok(out) => self.ui_state.push_log(format!("{id} -> {}", out.message)),
            Err(err) => self.ui_state.push_log(format!("{id} failed: {err}")),
        }
    }

    fn handle_shortcuts(&mut self, ui: &egui::Ui) {
        if ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        let (fit, del, undo, redo, sel_all) = ui.input(|i| {
            (
                i.key_pressed(Key::F),
                i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace),
                i.modifiers.command && i.key_pressed(Key::Z) && !i.modifiers.shift,
                (i.modifiers.command && i.key_pressed(Key::Y))
                    || (i.modifiers.command && i.modifiers.shift && i.key_pressed(Key::Z)),
                i.modifiers.command && i.key_pressed(Key::A),
            )
        });
        if fit {
            self.invoke("view.fit", json!({}));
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

    fn top_toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Laika Viewer").strong());
            ui.separator();
            if ui.button("Demo Scene").clicked() {
                self.invoke("doc.demo_scene", json!({}));
            }
            if ui.button("Undo").clicked() {
                self.invoke("doc.undo", json!({}));
            }
            if ui.button("Redo").clicked() {
                self.invoke("doc.redo", json!({}));
            }
            if ui.button("Fit (F)").clicked() {
                self.invoke("view.fit", json!({}));
            }
            ui.separator();
            for (lbl, preset) in [
                ("Iso", "iso"),
                ("Top", "top"),
                ("Front", "front"),
                ("Right", "right"),
            ] {
                if ui.button(lbl).clicked() {
                    self.invoke("view.standard", json!({ "preset": preset }));
                }
            }
            let proj_lbl = if self.doc.camera.orthographic {
                "Ortho"
            } else {
                "Persp"
            };
            if ui.button(proj_lbl).clicked() {
                self.invoke(
                    "view.projection",
                    json!({ "orthographic": !self.doc.camera.orthographic }),
                );
            }
            ui.separator();
            for (lbl, style, name) in [
                ("Shaded+Edges", DisplayStyle::ShadedEdges, "shaded_edges"),
                ("Shaded", DisplayStyle::Shaded, "shaded"),
                ("Wire", DisplayStyle::Wireframe, "wireframe"),
                ("Arctic", DisplayStyle::Arctic, "arctic"),
                ("X-Ray", DisplayStyle::XRay, "xray"),
            ] {
                if ui
                    .selectable_label(self.doc.display.style == style, lbl)
                    .clicked()
                {
                    self.invoke("view.display_mode", json!({ "style": name }));
                }
            }
            let sec_on = self.doc.display.section_plane.is_some();
            if ui.selectable_label(sec_on, "Section Cut").clicked() {
                self.invoke(
                    "view.section_plane",
                    json!({ "enabled": !sec_on, "z_mm": 360.0 }),
                );
            }
            ui.separator();
            ui.checkbox(&mut self.ui_state.show_layers_panel, "Layers");
            ui.checkbox(&mut self.ui_state.show_inspector_panel, "Inspector");
            ui.checkbox(&mut self.ui_state.show_gizmo, "Gumball");
        });
    }

    fn left_layers_panel(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Layers").strong());
        let mut toggle_vis: Option<(u32, bool)> = None;
        for layer in &self.doc.layers {
            ui.horizontal(|ui| {
                let mut vis = layer.visible;
                if ui.checkbox(&mut vis, "").changed() {
                    toggle_vis = Some((layer.id.0, vis));
                }
                let swatch = to_color32(layer.color);
                let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                ui.painter().rect_filled(r, 1.0, swatch);
                let active = self.doc.active_layer == layer.id;
                if ui.selectable_label(active, &layer.name).clicked() {
                    self.doc.active_layer = layer.id;
                }
            });
        }
        if let Some((lid, vis)) = toggle_vis {
            self.invoke(
                "layer.set_visible",
                json!({ "layer_id": lid, "visible": vis }),
            );
        }
        ui.separator();
        ui.label(RichText::new(format!("Objects ({})", self.doc.records.len())).strong());
        let mut clicked_id = None;
        ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
            for rec in &self.doc.records {
                let selected = self.doc.selection.contains(rec.id);
                let text = format!("#{} {} ({})", rec.id.0, rec.name, rec.kind);
                if ui.selectable_label(selected, text).clicked() {
                    clicked_id = Some(rec.id.0);
                }
            }
        });
        if let Some(id) = clicked_id {
            self.invoke("select.by_id", json!({ "id": id }));
        }
    }

    fn right_inspector_panel(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Quick Create").strong());
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Box").clicked() {
                self.invoke(
                    "solid.box",
                    json!({ "dx": 180.0, "dy": 180.0, "dz": 320.0 }),
                );
            }
            if ui.button("+ Cylinder").clicked() {
                self.invoke("solid.cylinder", json!({ "radius": 80.0, "height": 340.0 }));
            }
            if ui.button("+ Sphere").clicked() {
                self.invoke("solid.sphere", json!({ "radius": 120.0 }));
            }
            if ui.button("+ Element").clicked() {
                self.invoke(
                    "element.box",
                    json!({ "dx": 420.0, "dy": 100.0, "dz": 140.0 }),
                );
            }
        });
        ui.separator();
        ui.label(RichText::new("Selection & Transform").strong());
        ui.label(format!(
            "Selected: {} object(s)",
            self.doc.selection.selected.len()
        ));
        if let Some(primary) = self.doc.selection.primary()
            && let Some(rec) = self.doc.record(primary)
        {
            ui.label(format!(
                "Active: #{} `{}` ({})",
                rec.id.0, rec.name, rec.kind
            ));
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Move +100Z").clicked() {
                self.invoke("transform.move", json!({ "delta": [0.0, 0.0, 100.0] }));
            }
            if ui.button("Rotate 45°").clicked() {
                self.invoke("transform.rotate", json!({ "angle_deg": 45.0 }));
            }
            if ui.button("Volume").clicked() {
                self.invoke("measure.volume", json!({}));
            }
            if ui.button("Delete").clicked() {
                self.invoke("transform.delete", json!({}));
            }
        });
        ui.separator();
        ui.label(RichText::new("CPlane & SI Camera").strong());
        ui.horizontal(|ui| {
            for cp in ["xy", "xz", "yz"] {
                if ui.button(cp.to_uppercase()).clicked() {
                    self.invoke("view.cplane", json!({ "plane": cp }));
                }
            }
        });
        ui.checkbox(&mut self.doc.display.show_grid, "Show CPlane Grid");
        ui.checkbox(&mut self.doc.snap.enabled, "Enable OSnap (12 px)");
        let tgt = self.doc.camera.target_m;
        ui.label(format!(
            "Target (SI): [{:.2}, {:.2}, {:.2}] m\nDistance: {:.2} m",
            tgt[0], tgt[1], tgt[2], self.doc.camera.distance_m
        ));
    }

    fn bottom_command_dock(&mut self, ui: &mut egui::Ui) {
        let mut run_now = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Command >").strong());
            let edit = egui::TextEdit::singleline(&mut self.ui_state.command_input)
                .desired_width(420.0)
                .hint_text("solid.box 120 240 600 | view.display_mode arctic | measure.volume");
            let resp = ui.add(edit);
            if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                run_now = true;
                resp.request_focus();
            }
            if ui.button("Run").clicked() {
                run_now = true;
            }
            ui.label(RichText::new(&self.ui_state.status_line).italics());
        });

        let matches = matching_commands(&self.ui_state.command_input);
        ui.horizontal_wrapped(|ui| {
            for spec in matches.into_iter().take(7) {
                if ui
                    .small_button(spec.id)
                    .on_hover_text(spec.summary)
                    .clicked()
                {
                    self.ui_state.command_input = format!("{} ", spec.id);
                }
            }
        });

        if run_now {
            let line = self.ui_state.command_input.trim().to_owned();
            if !line.is_empty() {
                let _ = self.execute_line(&line);
                self.ui_state.command_input.clear();
            }
        }
    }
}

impl eframe::App for LaikaWorkbench {
    #[cfg(target_arch = "wasm32")]
    fn as_any_mut(&mut self) -> Option<&mut dyn core::any::Any> {
        Some(self)
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if !self.theme_applied {
            apply_theme_tokens(ui.ctx(), &self.doc.theme);
            self.theme_applied = true;
        }
        self.handle_shortcuts(ui);

        Panel::top("laika_top_bar")
            .exact_size(36.0)
            .show_inside(ui, |ui| self.top_toolbar(ui));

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

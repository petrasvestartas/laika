//! Data-driven Wood-styled `egui` panels (`top_toolbar`, `left_layers_panel`,
//! `right_inspector_panel`, and `bottom_command_dock`) routing all actions through
//! `laika_viewer_engine` dotted commands.

use crate::theme::to_color32;
use crate::workbench::LaikaWorkbench;
use eframe::egui::{self, Key, RichText, ScrollArea};
use laika_viewer_engine::matching_commands;
use laika_viewer_geometry::GizmoAlign;
use laika_viewer_render::DisplayStyle;
use serde_json::json;

impl LaikaWorkbench {
    pub(crate) fn top_toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Laika Viewer").strong());
            ui.separator();
            for (lbl, cmd) in [
                ("Demo Scene", "doc.demo_scene"),
                ("Undo", "doc.undo"),
                ("Redo", "doc.redo"),
                ("Fit (F)", "view.fit"),
            ] {
                if ui.button(lbl).clicked() {
                    self.invoke(cmd, json!({}));
                }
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
            for (lbl, is_ortho) in [("Persp", false), ("Ortho", true)] {
                if ui
                    .selectable_label(self.doc.camera.orthographic == is_ortho, lbl)
                    .clicked()
                {
                    self.invoke("view.projection", json!({ "orthographic": is_ortho }));
                }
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
            if ui
                .selectable_label(self.doc.display.shadows, "Shadows")
                .clicked()
            {
                self.invoke("view.shadows", json!({}));
            }
            ui.separator();
            ui.checkbox(&mut self.ui_state.show_layers_panel, "Layers");
            ui.checkbox(&mut self.ui_state.show_inspector_panel, "Inspector");
            ui.checkbox(&mut self.ui_state.show_gizmo, "Gumball");
        });
    }

    pub(crate) fn left_layers_panel(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Layers").strong());
        let mut toggle_vis: Option<(u32, bool)> = None;
        for layer in &self.doc.layers {
            ui.horizontal(|ui| {
                let mut vis = layer.visible;
                if ui.checkbox(&mut vis, "").changed() {
                    toggle_vis = Some((layer.id.0, vis));
                }
                let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                ui.painter().rect_filled(r, 1.0, to_color32(layer.color));
                if ui
                    .selectable_label(self.doc.active_layer == layer.id, &layer.name)
                    .clicked()
                {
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

    pub(crate) fn right_inspector_panel(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Quick Create").strong());
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Box").clicked() {
                self.invoke(
                    "solid.box",
                    json!({ "dx": 180.0, "dy": 180.0, "dz": 320.0 }),
                );
            }
            if ui.button("+ Perf Block").clicked() {
                self.invoke(
                    "solid.block_with_hole",
                    json!({ "dx": 240.0, "dy": 240.0, "dz": 80.0, "hole_radius": 65.0 }),
                );
            }
            if ui.button("+ Cylinder").clicked() {
                self.invoke("solid.cylinder", json!({ "radius": 80.0, "height": 340.0 }));
            }
            if ui.button("+ Sphere").clicked() {
                self.invoke("solid.sphere", json!({ "radius": 120.0 }));
            }
            if ui.button("+ Wave NURBS").clicked() {
                self.invoke(
                    "surface.wave",
                    json!({ "origin": [0.0, 0.0, 260.0], "size": 460.0, "amplitude": 50.0 }),
                );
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
            if ui.button("BBox").clicked() {
                self.invoke("measure.bounding_box", json!({}));
            }
            if ui.button("Hide").clicked() {
                self.invoke("select.hide", json!({}));
            }
            if ui.button("Show").clicked() {
                self.invoke("select.show", json!({}));
            }
            if ui.button("Delete").clicked() {
                self.invoke("transform.delete", json!({}));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Gumball:");
            for (lbl, mode, al) in [
                ("World", "world", GizmoAlign::World),
                ("Object", "object", GizmoAlign::Object),
                ("CPlane", "cplane", GizmoAlign::CPlane),
            ] {
                if ui
                    .selectable_label(self.doc.gizmo.align == al, lbl)
                    .clicked()
                {
                    self.invoke("gumball.align", json!({ "mode": mode }));
                }
            }
            if ui.button("Reset").clicked() {
                self.invoke("gumball.reset", json!({}));
            }
        });
        ui.separator();
        ui.label(RichText::new("CPlane & SI Camera").strong());
        ui.horizontal(|ui| {
            for (cp, full) in [("xy", "WorldXY"), ("xz", "WorldXZ"), ("yz", "WorldYZ")] {
                if ui
                    .selectable_label(self.doc.cplane.name == full, cp.to_uppercase())
                    .clicked()
                {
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

    pub(crate) fn bottom_command_dock(&mut self, ui: &mut egui::Ui) {
        let mut run_now = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Command >").strong());
            let edit = egui::TextEdit::singleline(&mut self.ui_state.command_input)
                .desired_width(420.0)
                .hint_text(
                    "arctic | shadows | box 120 240 600 | opacity 0.5 | bbox | measure.volume",
                );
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

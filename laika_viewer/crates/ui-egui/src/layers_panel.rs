//! Right-side hierarchical `Layers` panel (`show_layers_panel = false` at startup,
//! toggled by `Layers` / `Layers On` / `Layers Off` / `Layers All` or `layer.panel`).

use crate::layer_actions::{LayerAction, layer_context_menu};
use crate::layer_widgets::{
    draw_color_swatch_popup, draw_expand_arrow, draw_lamp_icon, draw_left_label, draw_lock_icon,
};
use crate::theme::to_color32;
use crate::workbench::LaikaWorkbench;
use eframe::egui::{self, Frame, Id, Key, Margin, Panel, RichText, ScrollArea, Stroke, TextEdit};
use laika_viewer_model::LayerId;
use serde_json::json;
use std::collections::BTreeSet;

#[derive(Default)]
pub(crate) struct LayersUiState {
    pub expanded: BTreeSet<LayerId>,
    pub renaming: Option<(LayerId, String, bool)>,
    pub seen_expand_all: u64,
    pub seeded_rev: u64,
}

impl LaikaWorkbench {
    pub fn is_renaming_layer(&self) -> bool {
        self.layers_ui.renaming.is_some()
    }

    pub(crate) fn show_right_layers_panel(&mut self, root: &mut egui::Ui) {
        if !self.ui_state.show_layers_panel {
            return;
        }
        if self.layers_ui.seeded_rev == 0 {
            for l in &self.doc.layers {
                if self.doc.layers.iter().any(|c| c.parent == Some(l.id)) {
                    self.layers_ui.expanded.insert(l.id);
                }
            }
            self.layers_ui.seeded_rev = self.doc.revision;
        }
        if self.doc.display.layers_expand_all != self.layers_ui.seen_expand_all {
            for l in &self.doc.layers {
                self.layers_ui.expanded.insert(l.id);
            }
            self.layers_ui.seen_expand_all = self.doc.display.layers_expand_all;
        }

        let tokens = self.doc.theme.clone();
        let border = Stroke::new(
            tokens.stroke_hairline_px,
            to_color32(tokens.border_hairline),
        );
        let (bg, ink) = (to_color32(tokens.panel_bg), to_color32(tokens.ink_primary));
        let mut actions: Vec<LayerAction> = Vec::new();

        let full_y = root.max_rect().y_range();
        Panel::right("laika_layers_panel")
            .default_size(340.0)
            .size_range(260.0..=460.0)
            .resizable(true)
            .show_separator_line(false)
            .frame(Frame::new().fill(bg).inner_margin(Margin::symmetric(8, 6)))
            .show_inside(root, |ui| {
                let left_x = ui.max_rect().left() - 8.0;
                ui.painter().vline(left_x, full_y, border);

                ui.horizontal(|ui| {
                    ui.label(RichText::new("Layers").strong().color(ink));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Close").clicked() {
                            actions
                                .push(LayerAction::Cmd("layer.panel", json!({ "enabled": false })));
                        }
                        if ui.button("+ Layer").clicked() {
                            actions.push(LayerAction::Cmd("layer.create", json!({})));
                        }
                    });
                });
                ui.add_space(3.0);
                ui.painter()
                    .hline(ui.max_rect().x_range(), ui.cursor().top(), border);
                ui.add_space(4.0);

                let roots: Vec<LayerId> = self
                    .doc
                    .layers
                    .iter()
                    .filter(|l| l.parent.is_none_or(|p| self.doc.layer(p).is_none()))
                    .map(|l| l.id)
                    .collect();

                ScrollArea::vertical()
                    .id_salt("laika_layers_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        for rid in roots {
                            self.draw_layer_subtree(ui, rid, 0, &mut actions);
                        }
                    });
            });

        for act in actions {
            self.apply_layer_action(act);
        }
    }

    fn draw_layer_subtree(
        &mut self,
        ui: &mut egui::Ui,
        lid: LayerId,
        depth: usize,
        actions: &mut Vec<LayerAction>,
    ) {
        if depth > 12 {
            return;
        }
        let Some(layer) = self.doc.layer(lid).cloned() else {
            return;
        };
        let child_layers: Vec<LayerId> = self
            .doc
            .layers
            .iter()
            .filter(|l| l.parent == Some(lid))
            .map(|l| l.id)
            .collect();
        let child_objs: Vec<_> = self
            .doc
            .records
            .iter()
            .filter(|r| r.layer == lid)
            .cloned()
            .collect();
        let has_children = !child_layers.is_empty() || !child_objs.is_empty();
        let is_open = self.layers_ui.expanded.contains(&lid);
        let row_h = 22.0_f32;
        let tokens = &self.doc.theme;
        let is_current = self.doc.active_layer == lid;

        let bg_slot = ui.painter().add(egui::Shape::Noop);
        let line = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.add_space((depth.min(8) as f32) * 14.0);
            let arrow = draw_expand_arrow(ui, has_children.then_some(is_open), row_h, tokens);
            if arrow.clicked() && has_children && !self.layers_ui.expanded.remove(&lid) {
                self.layers_ui.expanded.insert(lid);
            }

            let name_w = (ui.available_width() - 72.0).max(40.0);
            let renaming_this = self
                .layers_ui
                .renaming
                .as_ref()
                .is_some_and(|(id, _, _)| *id == lid);
            if renaming_this {
                if let Some((_, ref mut buf, ref mut focused)) = self.layers_ui.renaming {
                    let edit = ui.add_sized(
                        [name_w, row_h],
                        TextEdit::singleline(buf).id(Id::new("laika-layer-rename")),
                    );
                    if !*focused {
                        edit.request_focus();
                        *focused = true;
                    }
                    let (esc, ent) =
                        ui.input(|i| (i.key_pressed(Key::Escape), i.key_pressed(Key::Enter)));
                    if esc {
                        self.layers_ui.renaming = None;
                    } else if ent || edit.lost_focus() {
                        let new_name = buf.trim().to_owned();
                        self.layers_ui.renaming = None;
                        if !new_name.is_empty() && new_name != layer.name {
                            actions.push(LayerAction::Cmd(
                                "layer.rename",
                                json!({ "layer_id": lid.0, "name": new_name }),
                            ));
                        }
                    }
                }
            } else {
                let text = if is_current {
                    RichText::new(format!("• {}", layer.name)).strong()
                } else {
                    RichText::new(&layer.name)
                };
                let tip = format!("{} · {} object(s)", layer.name, child_objs.len());
                let resp = draw_left_label(ui, name_w, row_h, text, to_color32(tokens.ink_primary))
                    .on_hover_text(tip);
                if resp.double_clicked() {
                    actions.push(LayerAction::Cmd(
                        "layer.set_current",
                        json!({ "layer_id": lid.0 }),
                    ));
                } else if resp.clicked() {
                    actions.push(LayerAction::SelectLayer(
                        lid,
                        ui.input(|i| i.modifiers.shift),
                    ));
                }
                let can_del = self.doc.layers.len() > 1;
                resp.context_menu(|ui| {
                    layer_context_menu(
                        ui,
                        lid,
                        &layer.name,
                        can_del,
                        &mut self.layers_ui.expanded,
                        actions,
                    );
                });
            }

            if draw_lamp_icon(
                ui,
                layer.visible,
                self.doc.is_layer_visible(lid),
                row_h,
                tokens,
            )
            .clicked()
            {
                actions.push(LayerAction::Cmd(
                    "layer.set_visible",
                    json!({ "layer_id": lid.0 }),
                ));
            }
            if draw_lock_icon(
                ui,
                layer.locked,
                self.doc.is_layer_locked(lid),
                row_h,
                tokens,
            )
            .clicked()
            {
                actions.push(LayerAction::Cmd(
                    "layer.set_locked",
                    json!({ "layer_id": lid.0 }),
                ));
            }
            if let Some(hex) = draw_color_swatch_popup(ui, lid, layer.color, row_h, tokens) {
                actions.push(LayerAction::Cmd(
                    "layer.set_color",
                    json!({ "layer_id": lid.0, "color": hex }),
                ));
            }
            ui.add_space(4.0);
        });

        if is_current {
            let r =
                egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), line.response.rect.y_range());
            ui.painter().set(
                bg_slot,
                egui::Shape::rect_filled(r, 2.0, to_color32(tokens.cell_bg)),
            );
        }

        if is_open {
            for sub in child_layers {
                self.draw_layer_subtree(ui, sub, depth + 1, actions);
            }
            self.draw_layer_object_rows(ui, lid, depth, &child_objs, actions);
        }
    }
}

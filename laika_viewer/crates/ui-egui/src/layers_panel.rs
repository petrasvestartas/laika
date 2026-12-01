//! Session Viewer right-side hierarchical `Layers` panel (`show_layers_panel = false` at
//! startup, requested via `layer` / `layers` / `Layers On` / `Layers Off` / `Layers All`):
//! `#f5f5f5` strip with ONLY `–`/`+` at top-left, checkmark `✓` / bulb / lock / swatch rows,
//! full-width yellow selection highlight, and collapsible `Graph · N edges` table.

use crate::layer_actions::{LayerAction, draw_inline_rename, layer_context_menu};
use crate::layer_widgets::{
    draw_color_swatch_popup, draw_expand_arrow, draw_left_label, draw_lock_icon, draw_vis_icon,
};
use crate::theme::to_color32;
use crate::workbench::LaikaWorkbench;
use eframe::egui::{self, Frame, Panel, ScrollArea, TextStyle};
use laika_viewer_model::LayerId;
use serde_json::json;
use std::collections::BTreeSet;

#[derive(Default)]
pub(crate) struct LayersUiState {
    pub expanded: BTreeSet<LayerId>,
    pub renaming: Option<(LayerId, String, bool)>,
    pub collapsed: bool,
    pub graph_open: bool,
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
                if l.parent.is_none() {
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

        let collapsed = self.layers_ui.collapsed;
        let (width, pid, range) = if collapsed {
            (32.0, "session-layers-collapsed", 32.0..=32.0)
        } else {
            (
                (root.available_width() / 3.0).clamp(240.0, 413.33334),
                "session-layers",
                240.0..=480.0,
            )
        };
        let fill = to_color32(self.doc.theme.cell_bg);
        let mut actions: Vec<LayerAction> = Vec::new();

        Panel::right(pid)
            .default_size(width)
            .size_range(range)
            .show_separator_line(false)
            .frame(Frame::new().fill(fill).inner_margin(4))
            .resizable(!collapsed)
            .show_inside(root, |ui| {
                ui.set_min_width(ui.available_width());
                let btn = ui.button(if collapsed { "+" } else { "–" });
                if btn.on_hover_text("Collapse or expand panel").clicked() {
                    self.layers_ui.collapsed = !self.layers_ui.collapsed;
                    ui.ctx().request_repaint();
                }
                if collapsed {
                    return;
                }
                let h = ui.text_style_height(&TextStyle::Body).max(18.0);
                let edge_total = self.doc.session.graph.number_of_edges();
                let has_graph = edge_total > 0;
                let rest = (ui.available_height() - if has_graph { h + 4.0 } else { 0.0 }).max(0.0);
                let tree_h = if has_graph && self.layers_ui.graph_open {
                    rest * 0.6
                } else {
                    rest
                };
                let roots: Vec<LayerId> = self
                    .doc
                    .layers
                    .iter()
                    .filter(|l| l.parent.is_none_or(|p| self.doc.layer(p).is_none()))
                    .map(|l| l.id)
                    .collect();

                ScrollArea::vertical()
                    .id_salt("layer-rows")
                    .max_height(tree_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.spacing_mut().interact_size.y = h;
                        ui.spacing_mut().button_padding.y = 0.0;
                        for rid in roots {
                            self.draw_layer_subtree(ui, rid, 0, h, &mut actions);
                        }
                    });

                if has_graph {
                    self.draw_graph_section(ui, h, edge_total, &mut actions);
                }
            });

        let had_actions = !actions.is_empty();
        for act in actions {
            self.apply_layer_action(act);
        }
        if had_actions {
            root.ctx().request_repaint();
        }
    }

    fn draw_layer_subtree(
        &mut self,
        ui: &mut egui::Ui,
        lid: LayerId,
        depth: usize,
        row_h: f32,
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
        let is_current = self.doc.active_layer == lid;
        let sub = self.doc.descendant_layers(lid);
        let sub_objs: Vec<_> = self
            .doc
            .records
            .iter()
            .filter(|r| sub.contains(&r.layer))
            .collect();
        let sel_objs: Vec<_> = sub_objs
            .iter()
            .copied()
            .filter(|r| r.visible && !self.doc.is_entity_locked(r.id))
            .collect();
        let row_sel =
            !sel_objs.is_empty() && sel_objs.iter().all(|r| self.doc.selection.contains(r.id));
        let tokens = &self.doc.theme;
        let strip = ui.painter().add(egui::Shape::Noop);

        let line = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.add_space((depth.min(8) as f32) * 10.0);
            let arrow = draw_expand_arrow(ui, has_children.then_some(is_open), row_h, tokens);
            if arrow.clicked() && has_children && !self.layers_ui.expanded.remove(&lid) {
                self.layers_ui.expanded.insert(lid);
            }

            let name_w = (ui.available_width() - 3.0 * (row_h + 6.0)).max(24.0);
            if self
                .layers_ui
                .renaming
                .as_ref()
                .is_some_and(|(id, _, _)| *id == lid)
            {
                draw_inline_rename(
                    ui,
                    lid,
                    &layer.name,
                    name_w,
                    row_h,
                    &mut self.layers_ui.renaming,
                    actions,
                );
            } else {
                let ink = to_color32(tokens.ink_primary);
                let tip = format!("{} · {} objects", layer.name, sub_objs.len());
                let resp = draw_left_label(ui, name_w, row_h, &layer.name, ink).on_hover_text(tip);
                if resp.double_clicked() || resp.triple_clicked() {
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
                let is_root =
                    lid == LayerId::DEFAULT && self.doc.layers.first().is_some_and(|f| f.id == lid);
                resp.context_menu(|ui| {
                    layer_context_menu(
                        ui,
                        lid,
                        &layer.name,
                        is_root,
                        is_current,
                        sub_objs.len(),
                        &mut self.layers_ui.expanded,
                        actions,
                    );
                });
            }

            let vis = draw_vis_icon(
                ui,
                is_current,
                layer.visible,
                self.doc.is_layer_visible(lid),
                row_h,
                tokens,
            );
            if vis.clicked() && !is_current {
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
            let c = [layer.color.r, layer.color.g, layer.color.b];
            let salt = 0x1000_0000_u64 | u64::from(lid.0);
            if let Some((edge, rgb)) =
                draw_color_swatch_popup(ui, salt, true, Some(c), None, row_h, tokens)
            {
                actions.push(LayerAction::SetLayerColor { lid, edge, rgb });
            }
        });

        if row_sel {
            let r =
                egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), line.response.rect.y_range());
            ui.painter().set(
                strip,
                egui::Shape::rect_filled(r, 0.0, to_color32(tokens.row_selected)),
            );
        }
        if is_open {
            for sub_id in child_layers {
                self.draw_layer_subtree(ui, sub_id, depth + 1, row_h, actions);
            }
            self.draw_layer_object_rows(ui, lid, depth, row_h, &child_objs, actions);
        }
    }
}

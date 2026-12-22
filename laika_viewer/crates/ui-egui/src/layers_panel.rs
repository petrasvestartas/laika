//! Session Viewer right-side hierarchical `Layers` panel (`show_layers_panel = false` at
//! startup, requested via `layer` / `layers` / `Layers On` / `Layers Off` / `Layers All`):
//! `#f5f5f5` strip with `O(N)` precomputed rollup stats and virtualized object/graph rows.

use crate::layer_actions::{LayerAction, LayerRollup, draw_inline_rename, layer_context_menu};
use crate::layer_widgets::{
    draw_color_swatch_popup, draw_expand_arrow, draw_left_label, draw_lock_icon, draw_panel_toggle,
    draw_vis_icon,
};
use crate::panel_layout::{divider, whole_pixels};
use crate::theme::{ROW_PX, to_color32};
use crate::tree_view::{
    Branch, TITLE_PX, bottom_line, name_px, paint_branch, paint_row, title_bar, tree_header,
};
use crate::workbench::LaikaWorkbench;
use eframe::egui::{self, Frame, Panel, ScrollArea};
use laika_viewer_model::LayerId;
use serde_json::json;
use std::collections::BTreeSet;
use std::rc::Rc;

pub(crate) type GraphEdgeList = Rc<[(String, String)]>;

#[derive(Default)]
pub(crate) struct LayersUiState {
    pub expanded: BTreeSet<LayerId>,
    pub renaming: Option<(LayerId, String, bool)>,
    pub graph_open: bool,
    pub seen_expand_all: u64,
    pub seeded_rev: u64,
    pub rollup: Option<(u64, Rc<LayerRollup>)>,
    pub graph_edges: Option<(u64, GraphEdgeList)>,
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

        let hidden = self.ui_state.layout.layers_hidden;
        let width = whole_pixels(root, self.ui_state.layout.layers_px(root.available_width()));
        let panel = if self.ui_state.layout.layers_on_left {
            Panel::left("layers-left")
        } else {
            Panel::right("layers-right")
        };
        let fill = to_color32(self.doc.theme.cell_bg);
        let mut actions: Vec<LayerAction> = Vec::new();

        let shown = panel
            .exact_size(width)
            .show_separator_line(false)
            .frame(Frame::new().fill(fill))
            .resizable(false)
            .show_inside(root, |ui| {
                ui.set_min_width(ui.available_width());
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                ui.spacing_mut().interact_size.y = ROW_PX;
                ui.spacing_mut().button_padding.y = 0.0;
                let title = if hidden { "" } else { "Layers" };
                let bar = title_bar(ui, title, &self.doc.theme);
                if !hidden {
                    bottom_line(ui, bar, &self.doc.theme);
                    self.layers_handle(ui, bar);
                }
                let corner = bar.right_top() - egui::vec2(TITLE_PX + 4.0, 0.0);
                let button = egui::Rect::from_min_size(corner, egui::Vec2::splat(TITLE_PX));
                if draw_panel_toggle(ui, button, !hidden, &self.doc.theme).clicked() {
                    self.ui_state.layout.layers_hidden = !hidden;
                    ui.ctx().request_repaint();
                }
                if hidden {
                    return;
                }
                tree_header(ui, &self.doc.theme);
                let h = ROW_PX;
                let edge_total = self.doc.session.graph.number_of_edges();
                let has_graph = edge_total > 0;
                let rest =
                    (ui.available_height() - if has_graph { TITLE_PX } else { 0.0 }).max(0.0);
                let graph_open = has_graph && self.layers_ui.graph_open;
                let graph_h = if graph_open {
                    let wanted = self.ui_state.layout.graph_height.unwrap_or(rest * 0.4);
                    whole_pixels(ui, wanted.clamp(0.0, rest * 0.8))
                } else {
                    0.0
                };
                let tree_h = rest - graph_h;
                let rollup = match &self.layers_ui.rollup {
                    Some((rev, r)) if *rev == self.doc.revision => r.clone(),
                    _ => {
                        let r = Rc::new(LayerRollup::build(&self.doc));
                        self.layers_ui.rollup = Some((self.doc.revision, r.clone()));
                        r
                    }
                };

                let mut sheet = ui.available_rect_before_wrap();
                sheet.set_bottom(sheet.top() + rest);
                let paper = to_color32(self.doc.theme.panel_bg);
                ui.painter().rect_filled(sheet, 0.0, paper);
                ScrollArea::vertical()
                    .id_salt("layer-rows")
                    .max_height(tree_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let at = (Branch::default(), ui.cursor().top());
                        for &rid in &rollup.roots {
                            self.draw_layer_subtree(ui, rid, at, h, &rollup, &mut actions);
                        }
                    });

                if graph_open {
                    let y = ui.cursor().top();
                    let across = ui.max_rect().x_range();
                    let line = egui::Rect::from_x_y_ranges(across, y..=y);
                    let resp = divider(ui, "graph-divider", line, &self.doc.theme);
                    if resp.dragged() {
                        let height = graph_h - resp.drag_delta().y;
                        self.ui_state.layout.graph_height = Some(height.clamp(0.0, rest * 0.8));
                    }
                }
                if has_graph {
                    self.draw_graph_section(ui, h, edge_total, &mut actions);
                }
            });

        self.layers_divider(root, shown.response.rect);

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
        (branch, top): (Branch, f32),
        row_h: f32,
        rollup: &LayerRollup,
        actions: &mut Vec<LayerAction>,
    ) {
        if branch.depth > 12 {
            return;
        }
        let Some(layer) = self.doc.layer(lid).cloned() else {
            return;
        };
        let child_layers = rollup.children.get(&lid).map_or(&[][..], Vec::as_slice);
        let child_rows = rollup.direct_rows.get(&lid).map_or(&[][..], Vec::as_slice);
        let has_children = !child_layers.is_empty() || !child_rows.is_empty();
        let is_open = self.layers_ui.expanded.contains(&lid);
        let is_current = self.doc.active_layer == lid;
        let st = rollup.stats(lid);
        let row_sel = st.selectable > 0 && st.selected == st.selectable;
        let eff_vis = rollup.vis_map.get(&lid).copied().unwrap_or(layer.visible);
        let eff_lock = rollup.lock_map.get(&lid).copied().unwrap_or(layer.locked);
        let tokens = &self.doc.theme;
        paint_row(ui, top, row_sel, tokens);
        paint_branch(ui, branch, has_children, tokens);

        ui.horizontal(|ui| {
            ui.add_space(branch.indent_px());
            let arrow = draw_expand_arrow(ui, has_children.then_some(is_open), row_h, tokens);
            if arrow.clicked() && has_children && !self.layers_ui.expanded.remove(&lid) {
                self.layers_ui.expanded.insert(lid);
            }

            let name_w = name_px(ui.available_width());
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
                let resp = draw_left_label(ui, name_w, row_h, &layer.name, ink).on_hover_ui(|ui| {
                    ui.label(format!("{} · {} objects", layer.name, st.total));
                });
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
                        st.total,
                        &mut self.layers_ui.expanded,
                        actions,
                    );
                });
            }

            let vis = draw_vis_icon(ui, is_current, layer.visible, eff_vis, row_h, tokens);
            if vis.clicked() && !is_current {
                actions.push(LayerAction::Cmd(
                    "layer.set_visible",
                    json!({ "layer_id": lid.0 }),
                ));
            }
            if draw_lock_icon(ui, layer.locked, eff_lock, row_h, tokens).clicked() {
                actions.push(LayerAction::Cmd(
                    "layer.set_locked",
                    json!({ "layer_id": lid.0 }),
                ));
            }
            // The theme clay is what `Original` restores: it means "no colour chosen".
            let has_color = layer.color != tokens.surface_clay;
            let chosen = has_color.then_some([layer.color.r, layer.color.g, layer.color.b]);
            let salt = 0x1000_0000_u64 | u64::from(lid.0);
            if let Some((edge, rgb)) =
                draw_color_swatch_popup(ui, salt, true, chosen, None, row_h, tokens)
            {
                actions.push(LayerAction::SetLayerColor { lid, edge, rgb });
            }
        });

        if is_open {
            for (index, &sub_id) in child_layers.iter().enumerate() {
                let is_last = index + 1 == child_layers.len() && child_rows.is_empty();
                let at = (branch.child(is_last), top);
                self.draw_layer_subtree(ui, sub_id, at, row_h, rollup, actions);
            }
            self.draw_layer_object_rows(ui, lid, (branch, top), row_h, child_rows, rollup, actions);
        }
    }
}

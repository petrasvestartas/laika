//! Context-menu builder, expandable child object rows, and deferred `LayerAction`
//! execution for the right-side hierarchical `Layers` panel.

use crate::layer_widgets::{draw_lamp_icon, draw_left_label};
use crate::theme::to_color32;
use crate::workbench::LaikaWorkbench;
use eframe::egui::{self, RichText, Shape};
use laika_viewer_doc::EntityRecord;
use laika_viewer_model::{EntityId, LayerId};
use serde_json::json;
use std::collections::BTreeSet;

pub(crate) enum LayerAction {
    Cmd(&'static str, serde_json::Value),
    SelectLayer(LayerId, bool),
    ToggleObjectVis(EntityId),
    AssignObjectToActive(EntityId),
    DeleteObject(EntityId),
    StartRename(LayerId, String),
}

pub(crate) fn layer_context_menu(
    ui: &mut egui::Ui,
    lid: LayerId,
    name: &str,
    can_del_count: bool,
    expanded: &mut BTreeSet<LayerId>,
    actions: &mut Vec<LayerAction>,
) {
    if ui.button("Set Current").clicked() {
        actions.push(LayerAction::Cmd(
            "layer.set_current",
            json!({ "layer_id": lid.0 }),
        ));
        ui.close();
    }
    if ui.button("New Layer").clicked() {
        actions.push(LayerAction::Cmd("layer.create", json!({})));
        ui.close();
    }
    if ui.button("New Sublayer").clicked() {
        expanded.insert(lid);
        actions.push(LayerAction::Cmd(
            "layer.create_sublayer",
            json!({ "parent_id": lid.0 }),
        ));
        ui.close();
    }
    if ui.button("Rename").clicked() {
        actions.push(LayerAction::StartRename(lid, name.to_owned()));
        ui.close();
    }
    if ui.button("Duplicate Layer").clicked() {
        actions.push(LayerAction::Cmd(
            "layer.duplicate",
            json!({ "layer_id": lid.0 }),
        ));
        ui.close();
    }
    let deletable = lid != LayerId::DEFAULT && can_del_count;
    if ui
        .add_enabled(deletable, egui::Button::new("Delete Layer"))
        .clicked()
    {
        actions.push(LayerAction::Cmd(
            "layer.delete",
            json!({ "layer_id": lid.0 }),
        ));
        ui.close();
    }
}

impl LaikaWorkbench {
    pub(crate) fn draw_layer_object_rows(
        &self,
        ui: &mut egui::Ui,
        lid: LayerId,
        depth: usize,
        child_objs: &[EntityRecord],
        actions: &mut Vec<LayerAction>,
    ) {
        let layer_vis = self.doc.is_layer_visible(lid);
        let tokens = &self.doc.theme;
        for rec in child_objs {
            let selected = self.doc.selection.contains(rec.id);
            let obj_bg = ui.painter().add(Shape::Noop);
            let oline = ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.add_space(((depth + 1).min(8) as f32) * 14.0 + 16.0);
                let w = (ui.available_width() - 30.0).max(36.0);
                let muted = to_color32(tokens.ink_muted);
                let r = draw_left_label(ui, w, 20.0, RichText::new(&rec.name).color(muted), muted);
                if r.clicked() {
                    let add = ui.input(|i| i.modifiers.shift);
                    actions.push(LayerAction::Cmd(
                        "select.by_id",
                        json!({ "id": rec.id.0, "add": add }),
                    ));
                }
                r.context_menu(|ui| {
                    if ui.button("Move to Current Layer").clicked() {
                        actions.push(LayerAction::AssignObjectToActive(rec.id));
                        ui.close();
                    }
                    if ui.button("Delete Object").clicked() {
                        actions.push(LayerAction::DeleteObject(rec.id));
                        ui.close();
                    }
                });
                if draw_lamp_icon(ui, rec.visible, rec.visible && layer_vis, 20.0, tokens).clicked()
                {
                    actions.push(LayerAction::ToggleObjectVis(rec.id));
                }
                ui.add_space(4.0);
            });
            if selected {
                let r = egui::Rect::from_x_y_ranges(
                    ui.max_rect().x_range(),
                    oline.response.rect.y_range(),
                );
                ui.painter().set(
                    obj_bg,
                    Shape::rect_filled(r, 2.0, to_color32(tokens.selection_bg)),
                );
            }
        }
    }

    pub(crate) fn apply_layer_action(&mut self, act: LayerAction) {
        match act {
            LayerAction::Cmd(id, params) => self.invoke(id, params),
            LayerAction::SelectLayer(lid, add) => {
                let sub = self.doc.descendant_layers(lid);
                let ids: Vec<_> = self
                    .doc
                    .records
                    .iter()
                    .filter(|r| {
                        sub.contains(&r.layer) && r.visible && !self.doc.is_layer_locked(r.layer)
                    })
                    .map(|r| r.id)
                    .collect();
                if !add {
                    self.doc.selection.clear();
                }
                for id in ids {
                    if !self.doc.selection.contains(id) {
                        self.doc.selection.selected.push(id);
                    }
                }
                self.doc.bump_revision();
            }
            LayerAction::ToggleObjectVis(eid) => {
                if let Some(rec) = self.doc.records.iter_mut().find(|r| r.id == eid) {
                    rec.visible = !rec.visible;
                    self.doc.bump_revision();
                }
            }
            LayerAction::AssignObjectToActive(eid) => {
                let active = self.doc.active_layer;
                if let Some(rec) = self.doc.records.iter_mut().find(|r| r.id == eid) {
                    rec.layer = active;
                    self.doc.bump_revision();
                }
            }
            LayerAction::DeleteObject(eid) => {
                self.invoke("transform.delete", json!({ "ids": [eid.0] }));
            }
            LayerAction::StartRename(lid, cur) => {
                self.layers_ui.renaming = Some((lid, cur, false));
            }
        }
    }
}

//! Session Viewer layer context menu (`Set Current`, `New Layer`, `New Sublayer`,
//! `Rename Layer`, `Delete Layer`, `Duplicate Layer`, `Change Object Layer`,
//! `Copy Object Layer`), inline full-selection rename editor, and child object rows.

use crate::command_dock::select_text_range;
use crate::layer_widgets::{
    draw_color_swatch_popup, draw_expand_arrow, draw_left_label, draw_lock_icon, draw_vis_icon,
};
use crate::theme::to_color32;
use crate::workbench::LaikaWorkbench;
use eframe::egui::{self, Id, Key, Shape, TextEdit};
use laika_viewer_doc::EntityRecord;
use laika_viewer_model::{EntityId, LayerId};
use serde_json::json;
use std::collections::BTreeSet;

pub(crate) enum LayerAction {
    Cmd(&'static str, serde_json::Value),
    SelectLayer(LayerId, bool),
    ToggleObjectVis(EntityId),
    ToggleObjectLock(EntityId),
    SetLayerColor {
        lid: LayerId,
        edge: bool,
        rgb: Option<[u8; 3]>,
    },
    SetObjectColor {
        eid: EntityId,
        edge: bool,
        rgb: Option<[u8; 3]>,
    },
    ChangeObjectLayer(LayerId),
    CopyObjectLayer(LayerId),
    AssignObjectToActive(EntityId),
    DeleteObject(EntityId),
    SelectPair(EntityId, EntityId),
    StartRename(LayerId, String),
}

pub(crate) fn draw_inline_rename(
    ui: &mut egui::Ui,
    lid: LayerId,
    orig_name: &str,
    name_w: f32,
    row_h: f32,
    renaming: &mut Option<(LayerId, String, bool)>,
    actions: &mut Vec<LayerAction>,
) {
    let Some((_, ref mut buf, ref mut focused)) = *renaming else {
        return;
    };
    let edit_id = Id::new("layer-rename");
    let edit = ui.add_sized(
        [name_w, row_h],
        TextEdit::singleline(buf)
            .id(edit_id)
            .margin(egui::vec2(2.0, 0.0)),
    );
    if !*focused {
        edit.request_focus();
        select_text_range(ui.ctx(), edit_id, 0, buf.chars().count());
        *focused = true;
    }
    let (esc, ent) = ui.input(|i| (i.key_pressed(Key::Escape), i.key_pressed(Key::Enter)));
    if esc {
        *renaming = None;
    } else if ent || edit.lost_focus() {
        let new_name = buf.trim().to_owned();
        *renaming = None;
        if !new_name.is_empty() && new_name != orig_name {
            actions.push(LayerAction::Cmd(
                "layer.rename",
                json!({ "layer_id": lid.0, "name": new_name }),
            ));
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn layer_context_menu(
    ui: &mut egui::Ui,
    lid: LayerId,
    name: &str,
    is_root: bool,
    is_current: bool,
    obj_count: usize,
    expanded: &mut BTreeSet<LayerId>,
    actions: &mut Vec<LayerAction>,
) {
    let root_msg = "The top layer of a document stays";
    for (lbl, cmd, arg) in [
        (
            "Set Current",
            "layer.set_current",
            json!({ "layer_id": lid.0 }),
        ),
        ("New Layer", "layer.create", json!({})),
    ] {
        if ui.button(lbl).clicked() {
            actions.push(LayerAction::Cmd(cmd, arg));
            ui.close();
        }
    }
    if ui.button("New Sublayer").clicked() {
        expanded.insert(lid);
        actions.push(LayerAction::Cmd(
            "layer.create_sublayer",
            json!({ "parent_id": lid.0 }),
        ));
        ui.close();
    }
    if ui
        .add_enabled(!is_root, egui::Button::new("Rename Layer"))
        .on_disabled_hover_text(root_msg)
        .clicked()
    {
        actions.push(LayerAction::StartRename(lid, name.to_owned()));
        ui.close();
    }
    let del_refusal = if is_current {
        Some("The current layer cannot be deleted")
    } else if is_root {
        Some(root_msg)
    } else {
        None
    };
    if del_refusal.is_some() || obj_count == 0 {
        if ui
            .add_enabled(del_refusal.is_none(), egui::Button::new("Delete Layer"))
            .on_disabled_hover_text(del_refusal.unwrap_or_default())
            .clicked()
        {
            actions.push(LayerAction::Cmd(
                "layer.delete",
                json!({ "layer_id": lid.0 }),
            ));
            ui.close();
        }
    } else {
        ui.menu_button("Delete Layer", |ui| {
            ui.label(format!("Also deletes its {obj_count} objects"));
            if ui.button("Delete Layer and Objects").clicked() {
                actions.push(LayerAction::Cmd(
                    "layer.delete",
                    json!({ "layer_id": lid.0 }),
                ));
                ui.close();
            }
        });
    }
    if ui
        .add_enabled(!is_root, egui::Button::new("Duplicate Layer"))
        .on_disabled_hover_text(root_msg)
        .clicked()
    {
        actions.push(LayerAction::Cmd(
            "layer.duplicate",
            json!({ "layer_id": lid.0 }),
        ));
        ui.close();
    }
    if ui.button("Change Object Layer").clicked() {
        actions.push(LayerAction::ChangeObjectLayer(lid));
        ui.close();
    }
    if ui.button("Copy Object Layer").clicked() {
        actions.push(LayerAction::CopyObjectLayer(lid));
        ui.close();
    }
}

impl LaikaWorkbench {
    pub(crate) fn draw_layer_object_rows(
        &self,
        ui: &mut egui::Ui,
        lid: LayerId,
        depth: usize,
        row_h: f32,
        child_objs: &[EntityRecord],
        actions: &mut Vec<LayerAction>,
    ) {
        let (l_vis, l_lock) = (
            self.doc.is_layer_visible(lid),
            self.doc.is_layer_locked(lid),
        );
        let tokens = &self.doc.theme;
        let ink = to_color32(tokens.ink_primary);
        for rec in child_objs {
            let selected = self.doc.selection.contains(rec.id);
            let strip = ui.painter().add(Shape::Noop);
            let oline = ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.add_space(((depth + 1).min(8) as f32) * 10.0);
                let _ = draw_expand_arrow(ui, None, row_h, tokens);
                let w = (ui.available_width() - 3.0 * (row_h + 6.0)).max(24.0);
                let r = draw_left_label(ui, w, row_h, &rec.name, ink)
                    .on_hover_text(format!("{} ({})", rec.name, rec.kind));
                if r.clicked() {
                    let add = ui.input(|i| i.modifiers.shift);
                    actions.push(LayerAction::Cmd(
                        "select.by_id",
                        json!({ "id": rec.id.0, "add": add }),
                    ));
                }
                r.context_menu(|ui| {
                    if ui.button("Change to Current Layer").clicked() {
                        actions.push(LayerAction::AssignObjectToActive(rec.id));
                        ui.close();
                    }
                    if ui.button("Delete Object").clicked() {
                        actions.push(LayerAction::DeleteObject(rec.id));
                        ui.close();
                    }
                });
                if draw_vis_icon(ui, false, rec.visible, rec.visible && l_vis, row_h, tokens)
                    .clicked()
                {
                    actions.push(LayerAction::ToggleObjectVis(rec.id));
                }
                if draw_lock_icon(ui, rec.locked, rec.locked || l_lock, row_h, tokens).clicked() {
                    actions.push(LayerAction::ToggleObjectLock(rec.id));
                }
                let faces = matches!(
                    rec.kind.as_str(),
                    "Mesh" | "BRep" | "NurbsSurface" | "Element"
                );
                let fc = rec.face_color.map(|[r, g, b, _]| [r, g, b]);
                let ec = rec.edge_color.map(|[r, g, b, _]| [r, g, b]);
                if let Some((edge, rgb)) =
                    draw_color_swatch_popup(ui, rec.id.0, faces, fc, ec, row_h, tokens)
                {
                    actions.push(LayerAction::SetObjectColor {
                        eid: rec.id,
                        edge,
                        rgb,
                    });
                }
            });
            if selected {
                let r = egui::Rect::from_x_y_ranges(
                    ui.max_rect().x_range(),
                    oline.response.rect.y_range(),
                );
                ui.painter().set(
                    strip,
                    Shape::rect_filled(r, 0.0, to_color32(tokens.row_selected)),
                );
            }
        }
    }
}

//! Collapsible virtualized `Graph · N edges` table and `O(N)` deferred `LayerAction`
//! dispatcher for the Session Viewer right-side `Layers` panel.

use crate::layer_actions::LayerAction;
use crate::theme::to_color32;
use crate::workbench::LaikaWorkbench;
use eframe::egui::{self, Align2, ScrollArea, Sense, Shape, TextStyle};
use laika_viewer_doc::RowChange;
use laika_viewer_model::EntityId;
use serde_json::json;
use std::collections::HashSet;
use std::rc::Rc;

impl LaikaWorkbench {
    pub(crate) fn draw_graph_section(
        &mut self,
        ui: &mut egui::Ui,
        row_h: f32,
        edge_total: usize,
        actions: &mut Vec<LayerAction>,
    ) {
        let tokens = &self.doc.theme;
        let (ink, muted) = (to_color32(tokens.ink_primary), to_color32(tokens.ink_muted));
        let (hdr_r, hdr) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), row_h + 4.0),
            Sense::click(),
        );
        let c = hdr_r.left_center() + egui::vec2(8.0, 0.0);
        let pts = if self.layers_ui.graph_open {
            vec![
                c + egui::vec2(-4.0, -2.0),
                c + egui::vec2(4.0, -2.0),
                c + egui::vec2(0.0, 3.0),
            ]
        } else {
            vec![
                c + egui::vec2(-2.0, -4.0),
                c + egui::vec2(-2.0, 4.0),
                c + egui::vec2(3.0, 0.0),
            ]
        };
        ui.painter()
            .add(Shape::convex_polygon(pts, ink, egui::Stroke::NONE));
        let font = TextStyle::Body.resolve(ui.style());
        ui.painter().text(
            hdr_r.left_center() + egui::vec2(18.0, 0.0),
            Align2::LEFT_CENTER,
            format!("Graph · {edge_total} edges"),
            font.clone(),
            ink,
        );
        if hdr.clicked() {
            self.layers_ui.graph_open = !self.layers_ui.graph_open;
        }
        if !self.layers_ui.graph_open {
            return;
        }
        let half = ui.available_width() * 0.5;
        let (cr, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), row_h), Sense::hover());
        for (lbl, lx) in [("From", cr.left()), ("To", cr.left() + half)] {
            ui.painter().text(
                egui::pos2(lx + 2.0, cr.center().y),
                Align2::LEFT_CENTER,
                lbl,
                font.clone(),
                muted,
            );
        }
        let edges = match &self.layers_ui.graph_edges {
            Some((rev, e)) if *rev == self.doc.revision => e.clone(),
            _ => {
                let e: Rc<[(String, String)]> = self.doc.session.graph.get_edges().into();
                self.layers_ui.graph_edges = Some((self.doc.revision, e.clone()));
                e
            }
        };
        ScrollArea::vertical()
            .id_salt("graph-edges")
            .auto_shrink([false, false])
            .show_rows(ui, row_h, edges.len(), |ui, range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (u, v) in &edges[range] {
                    let (ra, rb) = (self.doc.record_by_guid(u), self.doc.record_by_guid(v));
                    let na = ra.map_or(u.as_str(), |r| &r.name);
                    let nb = rb.map_or(v.as_str(), |r| &r.name);
                    let (rr, resp) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), row_h),
                        Sense::click(),
                    );
                    for (txt, lx) in [(na, rr.left()), (nb, rr.left() + half)] {
                        ui.painter().text(
                            egui::pos2(lx + 2.0, rr.center().y),
                            Align2::LEFT_CENTER,
                            txt,
                            font.clone(),
                            ink,
                        );
                    }
                    if resp.clicked()
                        && let (Some(a), Some(b)) = (ra, rb)
                    {
                        actions.push(LayerAction::SelectPair(a.id, b.id));
                    }
                }
            });
    }

    pub(crate) fn apply_layer_action(&mut self, act: LayerAction) {
        match act {
            LayerAction::Cmd(id, params) => self.invoke(id, params),
            LayerAction::SelectLayer(lid, add) => {
                let sub = self.doc.descendant_layers(lid);
                let lock_map = self.doc.layer_lock_map();
                let ids: Vec<EntityId> = self
                    .doc
                    .records
                    .iter()
                    .filter(|r| {
                        sub.contains(&r.layer)
                            && r.visible
                            && !r.locked
                            && !lock_map.get(&r.layer).copied().unwrap_or(false)
                    })
                    .map(|r| r.id)
                    .collect();
                if !add {
                    self.doc.selection.selected = ids;
                } else {
                    let mut seen: HashSet<EntityId> =
                        self.doc.selection.selected.iter().copied().collect();
                    for id in ids {
                        if seen.insert(id) {
                            self.doc.selection.selected.push(id);
                        }
                    }
                }
                (
                    self.doc.selection.sub_target,
                    self.doc.selection.active_sub_id,
                ) = (None, None);
                self.doc.touch_flags();
            }
            LayerAction::ToggleObjectVis(eid) => {
                if let Some(rec) = self.doc.record_mut(eid) {
                    rec.visible = !rec.visible;
                    self.doc.sync_clipping_planes();
                    self.doc.touch_entities(RowChange::Visibility, &[eid]);
                }
            }
            LayerAction::ToggleObjectLock(eid) => {
                if let Some(rec) = self.doc.record_mut(eid) {
                    rec.locked = !rec.locked;
                    if rec.locked {
                        self.doc.selection.selected.retain(|&s| s != eid);
                    }
                    self.doc.touch_flags();
                }
            }
            LayerAction::SetLayerColor { lid, edge, rgb } => {
                let hex = rgb.map_or_else(
                    || "original".into(),
                    |c| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]),
                );
                if edge {
                    let sub = self.doc.descendant_layers(lid);
                    let val = rgb.map(|[r, g, b]| [r, g, b, 255]);
                    let mut rows = Vec::new();
                    for (row, rec) in self.doc.records.iter_mut().enumerate() {
                        if sub.contains(&rec.layer) {
                            rec.edge_color = val;
                            rows.push(row);
                        }
                    }
                    self.doc.touch_rows(RowChange::Colour, rows);
                } else {
                    self.invoke(
                        "layer.set_color",
                        json!({ "layer_id": lid.0, "color": hex }),
                    );
                }
            }
            LayerAction::SetObjectColor { eid, edge, rgb } => {
                if let Some(rec) = self.doc.record_mut(eid) {
                    let val = rgb.map(|[r, g, b]| [r, g, b, 255]);
                    if edge {
                        rec.edge_color = val;
                    } else {
                        rec.face_color = val;
                    }
                    self.doc.touch_entities(RowChange::Colour, &[eid]);
                }
            }
            LayerAction::ChangeObjectLayer(lid) => {
                let sel = self.doc.selection.selected.clone();
                for id in sel {
                    if let Some(rec) = self.doc.record_mut(id) {
                        rec.layer = lid;
                    }
                }
                self.doc.bump_revision();
            }
            LayerAction::CopyObjectLayer(lid) => {
                let sel = self.doc.selection.selected.clone();
                let _ = self.doc.run_atomic(|d| {
                    for id in sel {
                        if let Some(rec) = d.record(id).cloned()
                            && let Some(geo) = d.session.get_object(&rec.guid).cloned()
                        {
                            let xf = d.world_xform(&rec.guid);
                            let nid = d.add_geometry(geo, &format!("{} Copy", rec.name), lid)?;
                            if let Some(nr) = d.record(nid).cloned() {
                                d.session.set_xform(&nr.guid, xf);
                            }
                        }
                    }
                    Ok(())
                });
            }
            LayerAction::AssignObjectToActive(eid) => {
                let active = self.doc.active_layer;
                if let Some(rec) = self.doc.record_mut(eid) {
                    rec.layer = active;
                    self.doc.bump_revision();
                }
            }
            LayerAction::DeleteObject(eid) => {
                self.invoke("transform.delete", json!({ "ids": [eid.0] }));
            }
            LayerAction::SelectPair(a, b) => {
                self.doc.selection.clear();
                self.doc.selection.selected.extend([a, b]);
                self.doc.touch_flags();
            }
            LayerAction::StartRename(lid, cur) => {
                self.layers_ui.renaming = Some((lid, cur, false));
            }
        }
    }
}

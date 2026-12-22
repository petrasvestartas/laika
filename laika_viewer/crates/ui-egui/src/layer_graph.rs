//! Collapsible virtualized `Graph · N edges` table and `O(N)` deferred `LayerAction`
//! dispatcher for the Session Viewer right-side `Layers` panel.

use crate::layer_actions::LayerAction;
use crate::layer_widgets::{paint_expand_arrow, paint_label};
use crate::panel_layout::hairline;
use crate::theme::{MARGIN_PX, to_color32};
use crate::tree_view::{bottom_line, header_bar, header_cell, paint_row, title_bar};
use crate::workbench::LaikaWorkbench;
use eframe::egui::{self, ScrollArea, Sense};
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
        let open = self.layers_ui.graph_open;
        let bar = title_bar(ui, "", tokens);
        hairline(ui, bar.left_top(), bar.right_top(), tokens);
        if open {
            bottom_line(ui, bar, tokens);
        }
        let arrow_cell = bar.with_max_x(bar.left() + row_h);
        paint_expand_arrow(ui, arrow_cell, open, tokens);
        let (name_cell, count_cell) = bar.split_left_right_at_x(bar.left() + row_h + 44.0);
        paint_label(ui, name_cell.with_min_x(bar.left() + row_h), "Graph", ink);
        paint_label(ui, count_cell, &format!("{edge_total} edges"), muted);
        let button = ui.interact(bar, ui.id().with("graph-title"), Sense::click());
        if button.on_hover_text("Expand or collapse").clicked() {
            self.layers_ui.graph_open = !self.layers_ui.graph_open;
        }
        if !self.layers_ui.graph_open {
            return;
        }
        // Texts start where the title of the panel starts.
        let indent = MARGIN_PX - 2.0;
        let titles = header_bar(ui, tokens);
        let (from_cell, to_cell) = titles.split_left_right_at_fraction(0.5);
        paint_label(
            ui,
            from_cell.with_min_x(titles.left() + indent),
            "From",
            muted,
        );
        header_cell(ui, to_cell, "", tokens);
        paint_label(ui, to_cell.with_min_x(to_cell.left() + indent), "To", muted);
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
                let top = ui.cursor().top() - range.start as f32 * row_h;
                let chosen = &self.doc.selection.selected;
                for (u, v) in &edges[range] {
                    let (ra, rb) = (self.doc.record_by_guid(u), self.doc.record_by_guid(v));
                    let na = ra.map_or(u.as_str(), |r| &r.name);
                    let nb = rb.map_or(v.as_str(), |r| &r.name);
                    let pair_chosen = match (ra, rb) {
                        (Some(a), Some(b)) => chosen.contains(&a.id) && chosen.contains(&b.id),
                        _ => false,
                    };
                    paint_row(ui, top, pair_chosen && chosen.len() == 2, tokens);
                    let (rr, resp) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), row_h),
                        Sense::click(),
                    );
                    let (from_cell, to_cell) = rr.split_left_right_at_fraction(0.5);
                    paint_label(ui, from_cell.with_min_x(rr.left() + indent), na, ink);
                    paint_label(ui, to_cell.with_min_x(to_cell.left() + indent), nb, ink);
                    let resp = resp.on_hover_text(format!("{na} → {nb}"));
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
                let mut ids: Vec<EntityId> = Vec::new();
                for rec in &self.doc.records {
                    let layer_locked = lock_map.get(&rec.layer) == Some(&true);
                    let selectable = rec.visible && !rec.locked && !layer_locked;
                    if selectable && sub.contains(&rec.layer) {
                        ids.push(rec.id);
                    }
                }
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

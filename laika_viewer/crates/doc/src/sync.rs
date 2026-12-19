//! `Document` -> `ScenePacket` synchronization: shape-cached geometry extraction (`BatchCache`),
//! `RowSpan` per-entity ranges, GPU NURBS table assembly, and opaque/translucent partitioning.

use crate::clip_doc::is_clipping_plane_name;
use crate::document::Document;
use crate::ext::xform_pt;
use crate::pool_sync::PoolSync;
use crate::world::{instance_rgba, row_geometry};
use laika_rs::{AABB, Geometry, Xform};
use laika_viewer_geometry::{SnapCandidate, SnapKind};
use laika_viewer_mesh::{
    CloudNode, ExtractLimits, FLAG_ALPHA_OVERRIDE, FLAG_CLIPPING_PLANE, FLAG_CLOSED_SOLID,
    FLAG_EDGE_OVERRIDE, FLAG_FACE_OVERRIDE, FLAG_HIDDEN, FLAG_HOVERED, FLAG_NODE_COLOR,
    FLAG_POINT_CLOUD, FLAG_SELECTED, FLAG_WIREFRAME_ONLY, GpuSurfaceSpan, InstanceRow, MarkerDot,
    NO_PARENT, StrokeSegment, split_world_xform,
};
use laika_viewer_model::{EntityId, LayerId, Result};
use laika_viewer_render::{RowSpan, ScenePacket};
use std::collections::{BTreeMap, HashSet};

impl Document {
    /// Assemble the GPU `ScenePacket` + world bounds for the current document state.
    pub fn build_scene_packet(&self) -> Result<(ScenePacket, AABB, Vec<SnapCandidate>)> {
        let n_rec = self.records.len();
        let mut packet = ScenePacket {
            doc_id: self.doc_id,
            revision: self.revision,
            geom_revision: self.geom_revision,
            instances: Vec::with_capacity(n_rec),
            world_translations_mm: Vec::with_capacity(n_rec),
            local_origins_mm: Vec::with_capacity(n_rec),
            local_bounds: Vec::with_capacity(n_rec),
            solid_rows: Vec::with_capacity(n_rec),
            row_spans: Vec::with_capacity(n_rec),
            ..ScenePacket::default()
        };
        let mut trans_indices: Vec<u32> = Vec::new();
        let mut trans_row_idx: Vec<(usize, [u32; 2])> = Vec::new();
        let mut trans_surfs: Vec<GpuSurfaceSpan> = Vec::new();
        let mut scene_bounds = AABB::empty();
        let mut solid_min_z: Option<f64> = None;
        let mut snaps = Vec::new();
        let layer_colors: BTreeMap<LayerId, [f32; 4]> = self
            .layers
            .iter()
            .map(|l| (l.id, l.color.to_f32_array()))
            .collect();
        let vis_layers = self.layer_visibility_map();
        let sel_set: HashSet<EntityId> = self.selection.selected.iter().copied().collect();
        let (default_tint, edge_rgba) = (
            self.theme.surface_clay.to_f32_array(),
            self.theme.edge_ink.to_f32_array(),
        );
        let world = self.world_rows();
        let mut cache = self.batch_cache.borrow_mut();
        cache.begin_pass();
        let limits = ExtractLimits::default();
        let mut pool = PoolSync::new(self.gpu_scene_v2);

        for (row_idx, rec) in self.records.iter().enumerate() {
            let row = row_idx as u32;
            let (Some(geo), Some(raw_xf)) = (
                row_geometry(&self.session, &rec.guid).filter(|_| !self.is_instance_array(rec.id)),
                world.world.get(row_idx).cloned(),
            ) else {
                packet.local_bounds.push(None);
                packet.local_origins_mm.push([0.0; 3]);
                packet.solid_rows.push(false);
                packet.row_spans.push(RowSpan::default());
                packet.instances.push(InstanceRow {
                    flags: FLAG_HIDDEN,
                    entity_slot: rec.id.to_pick_slot(),
                    ..InstanceRow::default()
                });
                packet.world_translations_mm.push([0.0; 3]);
                continue;
            };
            let node_rgba = instance_rgba(&self.session, &rec.guid).or_else(|| {
                let n = self.session.get_node(&rec.guid)?;
                let c = n.borrow().color.clone().or_else(|| {
                    let up = n.borrow().ancestors();
                    up.into_iter().find_map(|a| a.borrow().color.clone())
                })?;
                Some([c.r, c.g, c.b, c.a].map(|v| v.clamp(0.0, 1.0)))
            });
            let layer_rgba = node_rgba.unwrap_or_else(|| {
                layer_colors
                    .get(&rec.layer)
                    .copied()
                    .unwrap_or(default_tint)
            });
            let batch = cache
                .get_or_extract(
                    geo,
                    layer_rgba,
                    edge_rgba,
                    self.display.element_interactions,
                    limits,
                )
                .unwrap_or_default();
            let lo_orig = batch.local_origin_mm;
            packet.local_origins_mm.push(lo_orig);
            let xform = if lo_orig == [0.0; 3] {
                raw_xf
            } else {
                &raw_xf * &Xform::translation(lo_orig[0], lo_orig[1], lo_orig[2])
            };
            let (model, world_trans) = split_world_xform(&xform);

            let mut flags = node_rgba.map_or(0, |_| FLAG_NODE_COLOR);
            let mut point_size_px = 1.0_f32;
            if let Geometry::PointCloud(pc) = geo {
                flags |= FLAG_POINT_CLOUD;
                point_size_px = (pc.point_size as f32).clamp(0.25, 16.0);
                packet.has_point_cloud = true;
            }
            let is_clip = matches!(geo, Geometry::Plane(p) if is_clipping_plane_name(&rec.name) || is_clipping_plane_name(&p.name));
            if is_clip {
                flags |= FLAG_CLIPPING_PLANE;
            }
            if batch.is_closed_solid {
                flags |= FLAG_CLOSED_SOLID;
            }
            if !vis_layers.get(&rec.layer).copied().unwrap_or(true)
                || !world.visible.get(row_idx).copied().unwrap_or(false)
                || !rec.visible
            {
                flags |= FLAG_HIDDEN;
            }
            if sel_set.contains(&rec.id) {
                flags |= FLAG_SELECTED;
            } else if self.selection.hovered == Some(rec.id) {
                flags |= FLAG_HOVERED;
            }

            let mut tint_rgba = [1.0_f32; 4];
            if let Some([r, g, b, a]) = rec.face_color {
                flags |= FLAG_FACE_OVERRIDE;
                tint_rgba = [r, g, b, a].map(|v| f32::from(v) / 255.0);
            }
            let mut reserved = [-1.0_f32, 0.0, 0.0, 0.0];
            if let Some([r, g, b, _]) = rec.edge_color {
                flags |= FLAG_EDGE_OVERRIDE;
                [reserved[1], reserved[2], reserved[3]] = [r, g, b].map(|v| f32::from(v) / 255.0);
            }
            let mut is_trans = false;
            if let Some(a) = rec.alpha {
                let clamped = a.clamp(0.0, 1.0);
                (flags, reserved[0]) = (flags | FLAG_ALPHA_OVERRIDE, clamped);
                if clamped <= 0.001 {
                    flags |= FLAG_WIREFRAME_ONLY;
                } else if clamped < 0.999 {
                    is_trans = true;
                }
            }

            let is_solid =
                !is_clip && (!batch.vertices.is_empty() || !batch.nurbs.surfaces.is_empty());
            let local_pair = batch.local_bounds.is_valid().then(|| {
                let (lo, hi) = (
                    batch.local_bounds.min_point(),
                    batch.local_bounds.max_point(),
                );
                ([lo[0], lo[1], lo[2]], [hi[0], hi[1], hi[2]])
            });
            packet.local_bounds.push(local_pair);
            packet.solid_rows.push(is_solid);

            if (flags & FLAG_HIDDEN) == 0 && batch.local_bounds.is_valid() {
                let mut wb = batch.local_bounds;
                wb.transform(&xform);
                if is_solid {
                    let z0 = wb.min_point()[2];
                    solid_min_z = Some(solid_min_z.map_or(z0, |cur| cur.min(z0)));
                }
                scene_bounds = if scene_bounds.is_valid() {
                    AABB::merge(&scene_bounds, &wb)
                } else {
                    wb
                };
                if snaps.len() < 1_024 {
                    let c = wb.center();
                    snaps.push(SnapCandidate {
                        kind: SnapKind::Center,
                        point_mm: [c[0], c[1], c[2]],
                    });
                    for &p in &batch.snap_endpoints {
                        snaps.push(SnapCandidate {
                            kind: SnapKind::Endpoint,
                            point_mm: xform_pt(&xform, p),
                        });
                    }
                }
            }

            let shown_trans = is_trans && (flags & FLAG_HIDDEN) == 0;
            let (v0, tris) = pool.append_row(&mut packet, &batch, row_idx, shown_trans);
            let v1 = packet.vertices.len() as u32;
            let mapped = tris.iter().map(|&i| v0 + i);
            let idx_span = if is_trans && (flags & FLAG_HIDDEN) == 0 {
                packet.has_translucent = true;
                let t0 = trans_indices.len() as u32;
                trans_indices.extend(mapped);
                trans_row_idx.push((row_idx, [t0, trans_indices.len() as u32]));
                [0, 0]
            } else {
                let i0 = packet.indices.len() as u32;
                packet.indices.extend(mapped);
                [i0, packet.indices.len() as u32]
            };
            let s0 = packet.strokes.len() as u32;
            packet
                .strokes
                .extend(batch.strokes.iter().map(|s| StrokeSegment {
                    object_row: row,
                    ..*s
                }));
            let s1 = packet.strokes.len() as u32;
            let m0 = packet.markers.len() as u32;
            if rec.text.is_none() || sel_set.contains(&rec.id) {
                let n0 = packet.cloud_nodes.len() as u32;
                packet
                    .cloud_nodes
                    .extend(batch.cloud_nodes.iter().map(|n| CloudNode {
                        first: n.first + m0,
                        parent: n.parent.checked_add(n0).unwrap_or(NO_PARENT),
                        ..*n
                    }));
                packet
                    .markers
                    .extend(batch.markers.iter().map(|m| MarkerDot {
                        object_row: row,
                        ..*m
                    }));
            }
            let m1 = packet.markers.len() as u32;
            let defer = (is_trans && (flags & FLAG_HIDDEN) == 0).then_some(&mut trans_surfs);
            let (nc_span, ns_span) = packet.nurbs.append_entity(&batch.nurbs, row, defer);
            packet.row_spans.push(RowSpan {
                vtx: [v0, v1],
                idx: idx_span,
                strk: [s0, s1],
                mrk: [m0, m1],
                nurbs_crv: nc_span,
                nurbs_srf: ns_span,
            });
            packet.instances.push(InstanceRow {
                model,
                tint_rgba,
                flags,
                entity_slot: rec.id.to_pick_slot(),
                line_width_px: 1.0,
                point_size_px,
                reserved,
            });
            packet.world_translations_mm.push(world_trans);
        }
        let tail = crate::array_sync::Tail {
            trans_indices: &mut trans_indices,
            trans_rows: &mut trans_row_idx,
            trans_surfs: &mut trans_surfs,
            bounds: &mut scene_bounds,
            min_z: &mut solid_min_z,
            pool: &mut pool,
        };
        self.append_array_rows(&mut packet, &mut cache, &world, tail);
        let opaque_idx = packet.indices.len() as u32;
        packet.opaque_index_count = opaque_idx;
        packet.indices.extend(trans_indices);
        for (r, [t0, t1]) in trans_row_idx {
            packet.row_spans[r].idx = [opaque_idx + t0, opaque_idx + t1];
        }
        packet.nurbs.finish_translucent_surfaces(trans_surfs);
        packet.solid_min_z_mm = solid_min_z;
        pool.finish(&mut packet);
        self.finish_rebuild(&mut packet);
        Ok((packet, scene_bounds, snaps))
    }
}

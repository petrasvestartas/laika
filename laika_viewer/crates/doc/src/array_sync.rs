//! Instance-array copies as packet rows after the record rows: one cached batch per array copied
//! into each copy row like a plain copy, `copy_slot(row)` pick slots, and the copy rows a refresh
//! rewrites. The array's own record row stays an empty hidden row.

use crate::array_refresh::{CopyCtx, copy_style, is_translucent};
use crate::cache::BatchCache;
use crate::document::Document;
use crate::world::{WorldRows, instance_rgba, mat_mul, row_geometry};
use laika_rs::{AABB, Geometry, Xform};
use laika_viewer_mesh::{
    CloudNode, ExtractLimits, FLAG_ALPHA_OVERRIDE, FLAG_CLOSED_SOLID, FLAG_HIDDEN, FLAG_NODE_COLOR,
    FLAG_POINT_CLOUD, FLAG_WIREFRAME_ONLY, GpuSurfaceSpan, GpuVertex, InstanceRow, MarkerDot,
    NO_PARENT, StrokeSegment, split_world_xform,
};
use laika_viewer_model::{CopyRef, copy_slot};
use laika_viewer_render::{RowSpan, ScenePacket};

/// Build-pass accumulators the copy rows share with the record rows.
pub(crate) struct Tail<'a> {
    pub trans_indices: &'a mut Vec<u32>,
    pub trans_rows: &'a mut Vec<(usize, [u32; 2])>,
    pub trans_surfs: &'a mut Vec<GpuSurfaceSpan>,
    pub bounds: &'a mut AABB,
    pub min_z: &'a mut Option<f64>,
}

pub(crate) fn placed(raw: &Xform, t: &[f64; 16], lo: [f64; 3]) -> Xform {
    let mut m = mat_mul(&raw.m, t);
    if lo != [0.0; 3] {
        m = mat_mul(&m, &Xform::translation(lo[0], lo[1], lo[2]).m);
    }
    Xform::from_matrix(m)
}

impl Document {
    /// Append every array's copy rows to a packet whose record rows are complete.
    pub(crate) fn append_array_rows(
        &self,
        pkt: &mut ScenePacket,
        cache: &mut BatchCache,
        world: &WorldRows,
        tail: Tail<'_>,
    ) {
        let layout = self.array_rows().clone();
        let lamps = self.layer_visibility_map();
        let (selected, copies) = self.sorted_selection();
        let ctx = CopyCtx {
            lamps: &lamps,
            selected: &selected,
            hovered: self.selection.hovered,
            copies: &copies,
            hovered_copy: self.selection.hovered_copy,
        };
        let edge_rgba = self.theme.edge_ink.to_f32_array();
        for span in layout.spans() {
            let (Some(r), Some(arr)) =
                (self.row_of(span.entity), self.arrays.map.get(&span.entity))
            else {
                continue;
            };
            let (Some(rec), Some(raw), Some(geo)) = (
                self.records.get(r),
                world.world.get(r),
                row_geometry(&self.session, &self.records[r].guid),
            ) else {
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
            let layer = self.layer(rec.layer).map(|l| l.color.to_f32_array());
            let rgba = node_rgba
                .or(layer)
                .unwrap_or(self.theme.surface_clay.to_f32_array());
            let inter = self.display.element_interactions;
            let lim = ExtractLimits::default();
            let batch = cache
                .get_or_extract(geo, rgba, edge_rgba, inter, lim)
                .unwrap_or_default();
            let lo = batch.local_origin_mm;
            let mut base = node_rgba.map_or(0, |_| FLAG_NODE_COLOR);
            base |= if batch.is_closed_solid {
                FLAG_CLOSED_SOLID
            } else {
                0
            };
            let mut point_size_px = 1.0_f32;
            if let Geometry::PointCloud(pc) = geo {
                base |= FLAG_POINT_CLOUD;
                point_size_px = (pc.point_size as f32).clamp(0.25, 16.0);
                pkt.has_point_cloud = true;
            }
            let mut alpha = -1.0;
            if let Some(a) = rec.alpha.map(|a| a.clamp(0.0, 1.0)) {
                (base, alpha) = (base | FLAG_ALPHA_OVERRIDE, a);
                base |= if a <= 0.001 { FLAG_WIREFRAME_ONLY } else { 0 };
            }
            let shown = lamps.get(&rec.layer).copied().unwrap_or(true)
                && world.visible.get(r).copied().unwrap_or(false)
                && rec.visible;
            let is_solid = !batch.vertices.is_empty() || !batch.nurbs.surfaces.is_empty();
            let bounds = batch.local_bounds.is_valid().then(|| {
                let (a, b) = (
                    batch.local_bounds.min_point(),
                    batch.local_bounds.max_point(),
                );
                ([a[0], a[1], a[2]], [b[0], b[1], b[2]])
            });
            for k in 0..span.count {
                let (row, c) = (
                    span.first_row + k,
                    CopyRef {
                        entity: span.entity,
                        index: k,
                    },
                );
                let t = arr
                    .xform(k as usize)
                    .copied()
                    .unwrap_or(Xform::identity().m);
                let xform = placed(raw, &t, lo);
                let (model, wt) = split_world_xform(&xform);
                let (state, tint_rgba, edge) = copy_style(rec, arr, c, shown, &ctx);
                let (flags, hidden) = (base | state, state & FLAG_HIDDEN != 0);
                let trans = is_translucent(rec) && !hidden;
                if !hidden && batch.local_bounds.is_valid() {
                    let mut wb = batch.local_bounds;
                    wb.transform(&xform);
                    if is_solid {
                        let z0 = wb.min_point()[2];
                        *tail.min_z = Some(tail.min_z.map_or(z0, |z| z.min(z0)));
                    }
                    *tail.bounds = if tail.bounds.is_valid() {
                        AABB::merge(tail.bounds, &wb)
                    } else {
                        wb
                    };
                }
                let v0 = pkt.vertices.len() as u32;
                let verts = batch.vertices.iter().map(|v| GpuVertex {
                    object_row: row,
                    ..*v
                });
                pkt.vertices.extend(verts);
                let v1 = pkt.vertices.len() as u32;
                let mapped = batch.indices.iter().map(|&i| v0 + i);
                let idx = if trans {
                    pkt.has_translucent = true;
                    let t0 = tail.trans_indices.len() as u32;
                    tail.trans_indices.extend(mapped);
                    tail.trans_rows
                        .push((row as usize, [t0, tail.trans_indices.len() as u32]));
                    [0, 0]
                } else {
                    let i0 = pkt.indices.len() as u32;
                    pkt.indices.extend(mapped);
                    [i0, pkt.indices.len() as u32]
                };
                let s0 = pkt.strokes.len() as u32;
                let strokes = batch.strokes.iter().map(|s| StrokeSegment {
                    object_row: row,
                    ..*s
                });
                pkt.strokes.extend(strokes);
                let (s1, m0, n0) = (
                    pkt.strokes.len() as u32,
                    pkt.markers.len() as u32,
                    pkt.cloud_nodes.len() as u32,
                );
                pkt.cloud_nodes
                    .extend(batch.cloud_nodes.iter().map(|n| CloudNode {
                        first: n.first + m0,
                        parent: n.parent.checked_add(n0).unwrap_or(NO_PARENT),
                        ..*n
                    }));
                let markers = batch.markers.iter().map(|m| MarkerDot {
                    object_row: row,
                    ..*m
                });
                pkt.markers.extend(markers);
                let m1 = pkt.markers.len() as u32;
                let defer = trans.then_some(&mut *tail.trans_surfs);
                let (nurbs_crv, nurbs_srf) = pkt.nurbs.append_entity(&batch.nurbs, row, defer);
                pkt.row_spans.push(RowSpan {
                    vtx: [v0, v1],
                    idx,
                    strk: [s0, s1],
                    mrk: [m0, m1],
                    nurbs_crv,
                    nurbs_srf,
                });
                pkt.local_origins_mm.push(lo);
                pkt.local_bounds.push(bounds);
                pkt.solid_rows.push(is_solid);
                pkt.instances.push(InstanceRow {
                    model,
                    tint_rgba,
                    flags,
                    entity_slot: copy_slot(row),
                    line_width_px: 1.0,
                    point_size_px,
                    reserved: [alpha, edge[0], edge[1], edge[2]],
                });
                pkt.world_translations_mm.push(wt);
            }
        }
        pkt.array_rows = layout;
    }
}

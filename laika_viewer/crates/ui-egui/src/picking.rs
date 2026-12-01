//! Viewport pointer-ray unprojection, selection Gumball placement, exact Möller–Trumbore
//! `ScenePacket` triangle/curve/point picking, and offscreen target allocation.

use eframe::egui;
use laika_viewer_doc::Document;
use laika_viewer_geometry::Gizmo;
use laika_viewer_mesh::FLAG_HIDDEN;
use laika_viewer_model::EntityId;
use laika_viewer_render::ScenePacket;

pub(crate) fn pointer_ray(
    doc: &Document,
    rect: &egui::Rect,
    pos: egui::Pos2,
    vw: f64,
    vh: f64,
    aspect: f64,
) -> ([f64; 3], [f64; 3]) {
    let ndc_x = (f64::from(pos.x - rect.left()) / vw) * 2.0 - 1.0;
    let ndc_y = 1.0 - (f64::from(pos.y - rect.top()) / vh) * 2.0;
    doc.camera.screen_ray_mm(ndc_x, ndc_y, aspect)
}

pub(crate) fn compute_selection_gizmo(doc: &Document, enabled: bool) -> Option<Gizmo> {
    if !enabled || doc.selection.selected.is_empty() {
        return None;
    }
    let bounds = doc.selection_or_scene_bounds();
    if !bounds.is_valid() {
        return None;
    }
    let c = bounds.center();
    Some(Gizmo::world_at([c[0], c[1], c[2]]))
}

/// Exact ray-primitive picker over `ScenePacket` triangles, strokes, and markers (`desktop` + `wasm32`).
pub fn ray_pick_packet(
    doc: &Document,
    pkt: &ScenePacket,
    origin: [f64; 3],
    dir: [f64; 3],
    tol_mm: f64,
) -> Option<EntityId> {
    let sec = doc.display.section_plane;
    let mut best: Option<(f64, EntityId)> = None;

    for tri in pkt.indices.as_chunks::<3>().0 {
        let (Some(v0), Some(v1), Some(v2)) = (
            pkt.vertices.get(tri[0] as usize),
            pkt.vertices.get(tri[1] as usize),
            pkt.vertices.get(tri[2] as usize),
        ) else {
            continue;
        };
        let row = v0.object_row as usize;
        let (Some(inst), Some(&wt)) = (pkt.instances.get(row), pkt.world_translations_mm.get(row))
        else {
            continue;
        };
        if (inst.flags & FLAG_HIDDEN) != 0 {
            continue;
        }
        let Some(eid) = EntityId::from_pick_slot(inst.entity_slot) else {
            continue;
        };
        let a = to_world(&inst.model, wt, v0.position);
        let b = to_world(&inst.model, wt, v1.position);
        let c = to_world(&inst.model, wt, v2.position);
        if let Some(t) = ray_triangle_t(origin, dir, a, b, c) {
            let hit = [
                origin[0] + dir[0] * t,
                origin[1] + dir[1] * t,
                origin[2] + dir[2] * t,
            ];
            if section_ok(sec, hit) && best.is_none_or(|(bt, _)| t < bt) {
                best = Some((t, eid));
            }
        }
    }

    for s in &pkt.strokes {
        let row = s.object_row as usize;
        let (Some(inst), Some(&wt)) = (pkt.instances.get(row), pkt.world_translations_mm.get(row))
        else {
            continue;
        };
        if (inst.flags & FLAG_HIDDEN) != 0 {
            continue;
        }
        let Some(eid) = EntityId::from_pick_slot(inst.entity_slot) else {
            continue;
        };
        let a = to_world(&inst.model, wt, s.p0);
        let b = to_world(&inst.model, wt, s.p1);
        if let Some((t, hit)) = ray_segment_hit(origin, dir, a, b, tol_mm)
            && section_ok(sec, hit)
            && best.is_none_or(|(bt, _)| t < bt)
        {
            best = Some((t, eid));
        }
    }

    for m in &pkt.markers {
        let row = m.object_row as usize;
        let (Some(inst), Some(&wt)) = (pkt.instances.get(row), pkt.world_translations_mm.get(row))
        else {
            continue;
        };
        if (inst.flags & FLAG_HIDDEN) != 0 {
            continue;
        }
        let Some(eid) = EntityId::from_pick_slot(inst.entity_slot) else {
            continue;
        };
        let p = to_world(&inst.model, wt, m.position);
        if let Some((t, _)) = ray_segment_hit(origin, dir, p, p, tol_mm * 1.25)
            && section_ok(sec, p)
            && best.is_none_or(|(bt, _)| t < bt)
        {
            best = Some((t, eid));
        }
    }
    best.map(|(_, id)| id)
}

pub(crate) fn section_ok(sec: Option<[f64; 4]>, p: [f64; 3]) -> bool {
    sec.is_none_or(|s| s[0] * p[0] + s[1] * p[1] + s[2] * p[2] + s[3] >= 0.0)
}

pub(crate) fn to_world(m: &[f32; 16], wt: [f64; 3], p: [f32; 3]) -> [f64; 3] {
    let (x, y, z) = (f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
    [
        f64::from(m[0]) * x + f64::from(m[4]) * y + f64::from(m[8]) * z + wt[0],
        f64::from(m[1]) * x + f64::from(m[5]) * y + f64::from(m[9]) * z + wt[1],
        f64::from(m[2]) * x + f64::from(m[6]) * y + f64::from(m[10]) * z + wt[2],
    ]
}

fn ray_triangle_t(o: [f64; 3], d: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Option<f64> {
    let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let p = [
        d[1] * e2[2] - d[2] * e2[1],
        d[2] * e2[0] - d[0] * e2[2],
        d[0] * e2[1] - d[1] * e2[0],
    ];
    let det = e1[0] * p[0] + e1[1] * p[1] + e1[2] * p[2];
    if det.abs() <= 1.0e-10 {
        return None;
    }
    let inv = 1.0 / det;
    let s = [o[0] - a[0], o[1] - a[1], o[2] - a[2]];
    let u = (s[0] * p[0] + s[1] * p[1] + s[2] * p[2]) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = [
        s[1] * e1[2] - s[2] * e1[1],
        s[2] * e1[0] - s[0] * e1[2],
        s[0] * e1[1] - s[1] * e1[0],
    ];
    let v = (d[0] * q[0] + d[1] * q[1] + d[2] * q[2]) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = (e2[0] * q[0] + e2[1] * q[1] + e2[2] * q[2]) * inv;
    (t > 1.0e-5).then_some(t)
}

pub(crate) fn ray_segment_hit(
    o: [f64; 3],
    d: [f64; 3],
    a: [f64; 3],
    b: [f64; 3],
    tol_mm: f64,
) -> Option<(f64, [f64; 3])> {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ao = [o[0] - a[0], o[1] - a[1], o[2] - a[2]];
    let ab2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
    let u = if ab2 <= 1.0e-10 {
        0.0
    } else {
        let dab = d[0] * ab[0] + d[1] * ab[1] + d[2] * ab[2];
        let denom = ab2 - dab * dab;
        if denom.abs() <= 1.0e-10 {
            0.0
        } else {
            let ao_ab = ao[0] * ab[0] + ao[1] * ab[1] + ao[2] * ab[2];
            let ao_d = ao[0] * d[0] + ao[1] * d[1] + ao[2] * d[2];
            ((ao_ab - dab * ao_d) / denom).clamp(0.0, 1.0)
        }
    };
    let seg_pt = [a[0] + ab[0] * u, a[1] + ab[1] * u, a[2] + ab[2] * u];
    let t = (seg_pt[0] - o[0]) * d[0] + (seg_pt[1] - o[1]) * d[1] + (seg_pt[2] - o[2]) * d[2];
    if t <= 1.0e-5 {
        return None;
    }
    let ray_pt = [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
    let gap2 = (seg_pt[0] - ray_pt[0]).powi(2)
        + (seg_pt[1] - ray_pt[1]).powi(2)
        + (seg_pt[2] - ray_pt[2]).powi(2);
    (gap2 <= tol_mm * tol_mm).then_some((t, seg_pt))
}

pub(crate) fn alloc_targets(
    device: &wgpu::Device,
    w: u32,
    h: u32,
) -> (wgpu::Texture, wgpu::TextureView, wgpu::Texture) {
    let size = wgpu::Extent3d {
        width: w,
        height: h,
        depth_or_array_layers: 1,
    };
    let color = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("viewport-rgba8"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = color.create_view(&Default::default());
    let depth = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("viewport-depth32f"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    (color, view, depth)
}

#[cfg(test)]
mod tests {
    use super::*;
    use laika_viewer_geometry::laika_rs::BRep;

    #[test]
    fn exact_packet_picker_sees_through_brep_hole_and_respects_section_plane() {
        let mut doc = Document::new();
        let id = doc
            .add_brep(
                BRep::create_block_with_hole(240.0, 240.0, 80.0, 60.0),
                "Perf",
            )
            .unwrap();
        let (pkt, _, _) = doc.build_scene_packet().unwrap();
        // Vertical ray down the cylindrical bore (0, 0) passes cleanly through the hole.
        assert_eq!(
            ray_pick_packet(&doc, &pkt, [0.0, 0.0, 500.0], [0.0, 0.0, -1.0], 4.0),
            None
        );
        // Vertical ray onto the solid rim (90, 0) hits `id`.
        assert_eq!(
            ray_pick_packet(&doc, &pkt, [90.0, 0.0, 500.0], [0.0, 0.0, -1.0], 4.0),
            Some(id)
        );
        // Section plane clipping everything (`z <= -100 mm`) discards the hit cleanly.
        doc.display.section_plane = Some([0.0, 0.0, -1.0, -100.0]);
        assert_eq!(
            ray_pick_packet(&doc, &pkt, [90.0, 0.0, 500.0], [0.0, 0.0, -1.0], 4.0),
            None
        );
    }
}

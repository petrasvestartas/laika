//! Viewport pointer-ray unprojection, selection Gumball placement, slab ray-AABB object
//! picking, and offscreen `Rgba8Unorm` + `Depth32Float` render-target allocation.

use eframe::egui;
use laika_viewer_doc::Document;
use laika_viewer_geometry::Gizmo;
use laika_viewer_geometry::laika_rs::AABB;
use laika_viewer_mesh::{ExtractLimits, extract_geometry};
use laika_viewer_model::EntityId;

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

/// Deterministic slab ray-box picker working identically on native desktop and WASM.
pub(crate) fn ray_pick_entity(doc: &Document, origin: [f64; 3], dir: [f64; 3]) -> Option<EntityId> {
    let world_xforms = doc.session.world_xforms();
    let mut best: Option<(f64, EntityId)> = None;
    for rec in &doc.records {
        if !doc.is_layer_visible(rec.layer) {
            continue;
        }
        let Some(geo) = doc.session.get_object(&rec.guid) else {
            continue;
        };
        let Ok(batch) = extract_geometry(geo, 0, [1.0; 4], [0.0; 4], ExtractLimits::default())
        else {
            continue;
        };
        if !batch.local_bounds.is_valid() {
            continue;
        }
        let mut wb = batch.local_bounds;
        if let Some(xf) = world_xforms.get(&rec.guid) {
            wb.transform(xf);
        }
        if let Some(t) = intersect_ray_aabb(origin, dir, &wb)
            && best.is_none_or(|(bt, _)| t < bt)
        {
            best = Some((t, rec.id));
        }
    }
    best.map(|(_, id)| id)
}

fn intersect_ray_aabb(o: [f64; 3], d: [f64; 3], b: &AABB) -> Option<f64> {
    let min = [b.cx - b.hx - 4.0, b.cy - b.hy - 4.0, b.cz - b.hz - 4.0];
    let max = [b.cx + b.hx + 4.0, b.cy + b.hy + 4.0, b.cz + b.hz + 4.0];
    let (mut t_min, mut t_max) = (0.0_f64, f64::INFINITY);
    for i in 0..3 {
        if d[i].abs() < 1.0e-12 {
            if o[i] < min[i] || o[i] > max[i] {
                return None;
            }
        } else {
            let inv = 1.0 / d[i];
            let (mut t1, mut t2) = ((min[i] - o[i]) * inv, (max[i] - o[i]) * inv);
            if t1 > t2 {
                core::mem::swap(&mut t1, &mut t2);
            }
            t_min = t_min.max(t1);
            t_max = t_max.min(t2);
            if t_min > t_max {
                return None;
            }
        }
    }
    Some(t_min)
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
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    (color, view, depth)
}

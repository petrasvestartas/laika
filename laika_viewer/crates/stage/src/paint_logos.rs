//! ETH Zurich | BRG bottom-right marks and reusable `paint_expr_at` 3D viewport overlay helper.

use crate::flat::{ARROWHEAD_ASPECT, ARROWHEAD_LENGTH, circle, trim_arrow_endpoints};
use crate::geometry::SpatialKind;
use crate::paint_atlas::Atlas;
use crate::paint_frame::{Frame, c32};
use crate::paint_prims::{Out, draw, halo_prim, prim};
use crate::run_types::{Draw, H, Stage, W};
use crate::tex::{Expr, Rgba};
use crate::tween::with_alpha;
use egui::{Pos2, Rect, Stroke, TextureOptions};

pub(crate) fn logos(out: &mut Out, atlas: &mut Atlas, f: &Frame, ink: Rgba) {
    const HIGH: f32 = 21.0;
    const GAP: f32 = 13.0;
    const RIGHT: f32 = 40.0;
    const BASE: f32 = H - 30.0;
    if atlas.logos.len() < 2 {
        return;
    }
    if atlas.logo_tex.is_empty() {
        let ctx = out.painter.ctx().clone();
        let options = TextureOptions {
            mipmap_mode: Some(egui::TextureFilter::Linear),
            ..TextureOptions::LINEAR
        };
        for (i, p) in atlas.logos.iter().enumerate() {
            let image = egui::ColorImage::from_rgba_unmultiplied(p.size, &p.rgba);
            atlas
                .logo_tex
                .push(ctx.load_texture(format!("stage-logo-{i}"), image, options));
        }
    }
    let heights = [HIGH, HIGH * 0.82];
    let mut widths: Vec<f32> = Vec::new();
    for (logo, height) in atlas.logos.iter().zip(heights) {
        let [width_px, height_px] = logo.size;
        widths.push(height * width_px as f32 / height_px.max(1) as f32);
    }
    let mut x = W - RIGHT - widths[0] - 2.0 * GAP - widths[1];
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    out.flush();
    let tint = c32(ink);
    for i in 0..2 {
        let rect = Rect::from_min_max(f.pt([x, BASE - heights[i]]), f.pt([x + widths[i], BASE]));
        out.painter.image(atlas.logo_tex[i].id(), rect, uv, tint);
        x += widths[i] + GAP;
        if i == 0 {
            out.painter.line_segment(
                [f.pt([x, BASE - HIGH - 2.0]), f.pt([x, BASE + 2.0])],
                Stroke::new((1.2 * f.k).max(1.0 / f.ppp), tint),
            );
            x += GAP;
        }
    }
}

/// Paint a laid-out `Expr` centered at `center_pt` in logical `egui` points (`size` pts/em).
pub fn paint_expr_at(
    painter: &egui::Painter,
    atlas: &mut Atlas,
    expr: &Expr,
    center_pt: Pos2,
    size: f32,
    color: Rgba,
    halo_bg: Option<Rgba>,
) {
    let ppp = painter.ctx().pixels_per_point().clamp(1.0, 5.0);
    let f = Frame {
        k: 1.0,
        ox: 0.0,
        oy: 0.0,
        ppp,
        below: None,
    };
    let (w, h) = (expr.w * size, (expr.h + expr.d) * size);
    let ox = center_pt.x - w * 0.5;
    let oy = center_pt.y - h * 0.5 + expr.h * size;
    let mut out = Out {
        painter,
        mesh: None,
    };
    if let Some(bg) = halo_bg {
        for p in &expr.prims {
            let dp = crate::morph::scaled(p, size, ox, oy, p.color.unwrap_or(color));
            halo_prim(&mut out, atlas, &f, &dp, bg, true);
        }
    }
    for p in &expr.prims {
        let dp = crate::morph::scaled(p, size, ox, oy, p.color.unwrap_or(color));
        prim(&mut out, atlas, &f, &dp, true);
    }
    out.flush();
}

pub(crate) fn paint_spatial_markers(
    stage: &Stage,
    left: &mut Out,
    atlas: &mut Atlas,
    f: &Frame,
    bg: Rgba,
) {
    let view = stage.view(stage.now);
    let mut discs: Vec<([f32; 2], f32)> = Vec::new();
    for sp in &stage.objects3 {
        if sp.kind == SpatialKind::Point
            && sp.color[3] > 0.02
            && sp.reveal > 0.001
            && let Some(&p0) = sp.pts.first()
        {
            let sw = (sp.width * 0.85).clamp(1.6, 2.8);
            discs.push((
                view.project(p0),
                5.4 * sp.size * sp.reveal.sqrt() + 0.5 * sw,
            ));
        }
    }
    for sp in &stage.objects3 {
        if sp.kind != SpatialKind::Arrow || sp.color[3] <= 0.02 || sp.reveal <= 0.001 {
            continue;
        }
        let [p0, p1, ..] = sp.pts.as_slice() else {
            continue;
        };
        let tip3 = core::array::from_fn(|i| p0[i] + (p1[i] - p0[i]) * f64::from(sp.reveal));
        let Some((a, b)) = trim_arrow_endpoints(view.project(*p0), view.project(tip3), &discs)
        else {
            continue;
        };
        let d = [b[0] - a[0], b[1] - a[1]];
        let len = d[0].hypot(d[1]);
        if len < 0.5 {
            continue;
        }
        let u = [d[0] / len, d[1] / len];
        let head = ARROWHEAD_LENGTH.min(len * 0.45);
        let half = head * ARROWHEAD_ASPECT * 0.5;
        let (base, n) = (
            [b[0] - head * u[0], b[1] - head * u[1]],
            [-u[1] * half, u[0] * half],
        );
        let pts = vec![
            b,
            [base[0] + n[0], base[1] + n[1]],
            [base[0] - n[0], base[1] - n[1]],
        ];
        let tip = Draw::Path {
            pts,
            closed: true,
            width: 0.0,
            color: sp.color,
            dash: false,
            fill: Some(sp.color),
        };
        draw(left, atlas, f, &tip, bg, false);
    }
    for sp in &stage.objects3 {
        if sp.kind != SpatialKind::Point || sp.color[3] <= 0.02 || sp.reveal <= 0.001 {
            continue;
        }
        let Some(&p0) = sp.pts.first() else { continue };
        let node = Draw::Path {
            pts: circle(view.project(p0), 5.4 * sp.size * sp.reveal.sqrt()),
            closed: true,
            width: (sp.width * 0.85).clamp(1.6, 2.8),
            color: sp.color,
            dash: false,
            fill: Some(with_alpha(bg, sp.color[3])),
        };
        draw(left, atlas, f, &node, bg, false);
    }
}

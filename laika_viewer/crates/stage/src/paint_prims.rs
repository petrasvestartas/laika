//! Batched `egui::Mesh` glyph, Euclidean halo, rounded rectangle, picture, and path emitter.

use crate::draw::rounded;
use crate::paint_atlas::Atlas;
use crate::paint_frame::{Frame, c32};
use crate::run_types::{DPrim, Draw};
use crate::tex::{Rgba, Shape};
use egui::{Color32, Pos2, Rect, Shape as EShape, Stroke, TextureOptions};

pub(crate) const LABEL_HALO: f32 = 4.5;

pub(crate) struct Out<'a> {
    pub(crate) painter: &'a egui::Painter,
    pub(crate) mesh: Option<egui::Mesh>,
}

impl Out<'_> {
    pub(crate) fn flush(&mut self) {
        if let Some(m) = self.mesh.take()
            && !m.is_empty()
        {
            self.painter.add(EShape::mesh(m));
        }
    }

    pub(crate) fn add(&mut self, s: EShape) {
        self.flush();
        self.painter.add(s);
    }
}

pub(crate) fn prim(out: &mut Out, atlas: &mut Atlas, f: &Frame, p: &DPrim, snap: bool) {
    if p.color[3] <= 0.002 {
        return;
    }
    match p.shape {
        Shape::Glyph { font, gid, size } => {
            let exact = size * f.k * f.ppp;
            if exact < 1.0 {
                return;
            }
            let q = if exact < 24.0 {
                exact.round()
            } else if exact < 64.0 {
                (exact / 2.0).round() * 2.0
            } else {
                (exact / 4.0).round() * 4.0
            };
            let Some(slot) = atlas.slot(out.painter.ctx(), font, gid, q as u16) else {
                return;
            };
            let s = exact / q;
            let (mut x, mut y) = ((f.ox + p.x * f.k) * f.ppp, (f.oy + p.y * f.k) * f.ppp);
            if snap && (s - 1.0).abs() < 0.02 {
                x = x.round();
                y = y.round();
            }
            let rect = Rect::from_min_size(
                Pos2::new(
                    (x + slot.left as f32 * s) / f.ppp,
                    (y - slot.top as f32 * s) / f.ppp,
                ),
                egui::vec2(slot.w as f32 * s / f.ppp, slot.h as f32 * s / f.ppp),
            );
            let tex = atlas.tex.as_ref().map(|t| t.id()).unwrap_or_default();
            out.mesh
                .get_or_insert_with(|| egui::Mesh::with_texture(tex))
                .add_rect_with_uv(rect, slot.uv, c32(p.color));
        }
        Shape::Rect {
            w,
            h,
            radius,
            fill,
            stroke,
        } => {
            let r = Rect::from_min_size(f.pt([p.x, p.y]), egui::vec2(w * f.k, h * f.k));
            let fill_c = c32([p.color[0], p.color[1], p.color[2], p.color[3] * fill]);
            if radius <= 0.0 && stroke <= 0.0 {
                out.add(EShape::rect_filled(r, 0.0, fill_c));
                return;
            }
            let corners = rounded(r.min.x, r.min.y, r.width(), r.height(), radius * f.k);
            let pts: Vec<Pos2> = corners.iter().map(|q| Pos2::new(q[0], q[1])).collect();
            let stroke = if stroke > 0.0 {
                Stroke::new((stroke * f.k).max(1.0 / f.ppp), c32(p.color))
            } else {
                Stroke::NONE
            };
            out.add(EShape::convex_polygon(pts, fill_c, stroke));
        }
        Shape::Image { index, w, h } => {
            let i = usize::from(index);
            let Some(picture) = atlas.pictures.get(i) else {
                return;
            };
            if atlas.picture_tex.len() <= i {
                atlas.picture_tex.resize(i + 1, None);
            }
            let ctx = out.painter.ctx().clone();
            let texture = atlas.picture_tex[i].get_or_insert_with(|| {
                let image = egui::ColorImage::from_rgba_unmultiplied(picture.size, &picture.rgba);
                ctx.load_texture(format!("stage-picture-{i}"), image, TextureOptions::LINEAR)
            });
            let rect = Rect::from_min_size(f.pt([p.x, p.y]), egui::vec2(w * f.k, h * f.k));
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            out.flush();
            out.painter
                .image(texture.id(), rect, uv, c32([1.0, 1.0, 1.0, p.color[3]]));
        }
        Shape::Stroke { dx, dy, width } => {
            out.add(EShape::line_segment(
                [f.pt([p.x, p.y]), f.pt([p.x + dx, p.y + dy])],
                Stroke::new((width * f.k).max(1.0 / f.ppp), c32(p.color)),
            ));
        }
    }
}

pub(crate) fn halo_prim(
    out: &mut Out,
    atlas: &mut Atlas,
    f: &Frame,
    p: &DPrim,
    bg: Rgba,
    snap: bool,
) {
    if p.color[3] <= 0.002 {
        return;
    }
    let halo = [bg[0], bg[1], bg[2], p.color[3] * bg[3]];
    match p.shape {
        Shape::Glyph { font, gid, size } => {
            let exact = size * f.k * f.ppp;
            if exact < 1.0 {
                return;
            }
            let q = if exact < 24.0 {
                exact.round()
            } else if exact < 64.0 {
                (exact / 2.0).round() * 2.0
            } else {
                (exact / 4.0).round() * 4.0
            };
            let r_bmp = (LABEL_HALO * q / size.max(1.0)).clamp(1.5, 16.0);
            let r_half = (r_bmp * 2.0).round().clamp(3.0, 32.0) as u8;
            let Some(slot) = atlas.halo_slot(out.painter.ctx(), font, gid, q as u16, r_half) else {
                return;
            };
            let s = exact / q;
            let (mut x, mut y) = ((f.ox + p.x * f.k) * f.ppp, (f.oy + p.y * f.k) * f.ppp);
            if snap && (s - 1.0).abs() < 0.02 {
                x = x.round();
                y = y.round();
            }
            let rect = Rect::from_min_size(
                Pos2::new(
                    (x + slot.left as f32 * s) / f.ppp,
                    (y - slot.top as f32 * s) / f.ppp,
                ),
                egui::vec2(slot.w as f32 * s / f.ppp, slot.h as f32 * s / f.ppp),
            );
            let tex = atlas.tex.as_ref().map(|t| t.id()).unwrap_or_default();
            out.mesh
                .get_or_insert_with(|| egui::Mesh::with_texture(tex))
                .add_rect_with_uv(rect, slot.uv, c32(halo));
        }
        Shape::Rect { w, h, radius, .. } => {
            let pad = LABEL_HALO * f.k;
            let r = Rect::from_min_size(f.pt([p.x, p.y]), egui::vec2(w * f.k, h * f.k)).expand(pad);
            let corners = rounded(r.min.x, r.min.y, r.width(), r.height(), radius * f.k + pad);
            let pts: Vec<Pos2> = corners.iter().map(|q| Pos2::new(q[0], q[1])).collect();
            out.add(EShape::convex_polygon(pts, c32(halo), Stroke::NONE));
        }
        Shape::Stroke { dx, dy, width } => {
            let pad = LABEL_HALO * f.k;
            out.add(EShape::line_segment(
                [f.pt([p.x, p.y]), f.pt([p.x + dx, p.y + dy])],
                Stroke::new((width * f.k + 2.0 * pad).max(1.0 / f.ppp), c32(halo)),
            ));
        }
        Shape::Image { .. } => {}
    }
}

pub(crate) fn draw(out: &mut Out, atlas: &mut Atlas, f: &Frame, d: &Draw, bg: Rgba, snap: bool) {
    match d {
        Draw::Prim(p) => prim(out, atlas, f, p, snap),
        Draw::Label(prims) => {
            for p in prims {
                halo_prim(out, atlas, f, p, bg, snap);
            }
            for p in prims {
                prim(out, atlas, f, p, snap);
            }
        }
        Draw::Path {
            pts,
            closed,
            width,
            color,
            dash,
            fill,
        } => {
            if pts.len() < 2 || (color[3] <= 0.002 && fill.is_none()) {
                return;
            }
            let p: Vec<Pos2> = pts.iter().map(|q| f.pt(*q)).collect();
            let stroke = if *width > 0.0 {
                Stroke::new((width * f.k).max(0.8), c32(*color))
            } else {
                Stroke::NONE
            };
            if *dash {
                if let Some(fill) = fill {
                    out.add(EShape::convex_polygon(p.clone(), c32(*fill), Stroke::NONE));
                }
                let mut p = p;
                if *closed && let Some(&first) = p.first() {
                    p.push(first);
                }
                for segment in p.windows(2) {
                    out.add(EShape::Vec(EShape::dashed_line(
                        segment,
                        stroke,
                        7.0 * f.k,
                        5.0 * f.k,
                    )));
                }
            } else {
                out.add(EShape::Path(egui::epaint::PathShape {
                    points: p,
                    closed: *closed,
                    fill: fill.map_or(Color32::TRANSPARENT, c32),
                    stroke: stroke.into(),
                }));
            }
        }
    }
}

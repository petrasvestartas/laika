//! Anti-aliased CPU `RGBA8` drafting surface (`ab_glyph` glyph outlines, subpixel lines,
//! polylines, and crisp `1 px` rules) plus cell-relative `Painter` helpers for diagrams.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use laika_viewer_model::Rgba8;

pub(crate) struct Canvas {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

impl Canvas {
    pub fn new(w: u32, h: u32, bg: Rgba8) -> Self {
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for _ in 0..(w * h) {
            rgba.extend_from_slice(&[bg.r, bg.g, bg.b, bg.a]);
        }
        Self { w, h, rgba }
    }

    pub fn blend(&mut self, x: i32, y: i32, col: Rgba8, coverage: f32) {
        if x < 0 || y < 0 || (x as u32) >= self.w || (y as u32) >= self.h {
            return;
        }
        let a = (coverage.clamp(0.0, 1.0) * (f32::from(col.a) / 255.0)).clamp(0.0, 1.0);
        let idx = ((y as u32 * self.w + x as u32) * 4) as usize;
        if let Some(px) = self.rgba.get_mut(idx..idx + 4) {
            px[0] = ((1.0 - a) * f32::from(px[0]) + a * f32::from(col.r)).round() as u8;
            px[1] = ((1.0 - a) * f32::from(px[1]) + a * f32::from(col.g)).round() as u8;
            px[2] = ((1.0 - a) * f32::from(px[2]) + a * f32::from(col.b)).round() as u8;
            px[3] = 255;
        }
    }

    pub fn fill_rect(&mut self, x: u32, y: u32, rw: u32, rh: u32, col: Rgba8) {
        for py in y..y.saturating_add(rh).min(self.h) {
            for px in x..x.saturating_add(rw).min(self.w) {
                self.blend(px as i32, py as i32, col, 1.0);
            }
        }
    }

    pub fn stroke_rect(&mut self, x: u32, y: u32, rw: u32, rh: u32, col: Rgba8) {
        if rw == 0 || rh == 0 {
            return;
        }
        self.fill_rect(x, y, rw, 1, col);
        self.fill_rect(x, y + rh - 1, rw, 1, col);
        self.fill_rect(x, y, 1, rh, col);
        self.fill_rect(x + rw - 1, y, 1, rh, col);
    }

    pub fn draw_line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, col: Rgba8) {
        let steps = ((x1 - x0).hypot(y1 - y0) * 2.0).ceil().max(1.0) as u32;
        let r = (width * 0.5).max(0.5);
        let ri = r.ceil() as i32 + 1;
        for s in 0..=steps {
            let t = (s as f32) / (steps as f32);
            let (cx, cy) = (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
            for dy in -ri..=ri {
                for dx in -ri..=ri {
                    let (px, py) = (cx.round() as i32 + dx, cy.round() as i32 + dy);
                    let d = ((px as f32 - cx).hypot(py as f32 - cy) - r + 0.5).clamp(0.0, 1.0);
                    if d < 1.0 {
                        self.blend(px, py, col, 1.0 - d);
                    }
                }
            }
        }
    }

    pub fn draw_text(
        &mut self,
        font: &FontRef<'_>,
        x: f32,
        y: f32,
        px: f32,
        col: Rgba8,
        text: &str,
    ) {
        let scaled = font.as_scaled(PxScale::from(px));
        let (mut cursor_x, baseline_y, mut prev_id) = (x, y + scaled.ascent(), None);
        for ch in text.chars() {
            let gid = scaled.glyph_id(ch);
            if let Some(prev) = prev_id {
                cursor_x += scaled.kern(prev, gid);
            }
            let glyph = gid.with_scale_and_position(PxScale::from(px), point(cursor_x, baseline_y));
            if let Some(outlined) = font.outline_glyph(glyph) {
                let b = outlined.px_bounds();
                outlined.draw(|gx, gy, cov| {
                    self.blend(
                        b.min.x as i32 + gx as i32,
                        b.min.y as i32 + gy as i32,
                        col,
                        cov,
                    );
                });
            }
            cursor_x += scaled.h_advance(gid);
            prev_id = Some(gid);
        }
    }
}

/// Cell-local coordinate wrapper `(vx, vy)` keeping diagram primitives concise.
pub(crate) struct Painter<'a> {
    pub c: &'a mut Canvas,
    pub font: &'a FontRef<'a>,
    pub vx: u32,
    pub vy: u32,
}

impl Painter<'_> {
    pub fn seg(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, w: f32, col: Rgba8) {
        let (ox, oy) = (self.vx as f32, self.vy as f32);
        self.c.draw_line(ox + x0, oy + y0, ox + x1, oy + y1, w, col);
    }

    pub fn txt(&mut self, dx: f32, dy: f32, px: f32, col: Rgba8, text: &str) {
        self.c.draw_text(
            self.font,
            self.vx as f32 + dx,
            self.vy as f32 + dy,
            px,
            col,
            text,
        );
    }

    pub fn framed(
        &mut self,
        dx: u32,
        dy: u32,
        rw: u32,
        rh: u32,
        fill: Option<Rgba8>,
        stroke: Rgba8,
    ) {
        if let Some(bg) = fill {
            self.c.fill_rect(self.vx + dx, self.vy + dy, rw, rh, bg);
        }
        self.c
            .stroke_rect(self.vx + dx, self.vy + dy, rw, rh, stroke);
    }

    pub fn poly(&mut self, pts: &[(f32, f32)], w: f32, col: Rgba8) {
        let (ox, oy) = (self.vx as f32, self.vy as f32);
        for win in pts.windows(2) {
            self.c.draw_line(
                ox + win[0].0,
                oy + win[0].1,
                ox + win[1].0,
                oy + win[1].1,
                w,
                col,
            );
        }
    }
}

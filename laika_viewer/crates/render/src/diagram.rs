//! Pure-Rust Wood-style 3-panel technical diagram rasterizer (`ab_glyph` + `png`),
//! styled exclusively from `ThemeTokens` (`#ffffff` ground, `#f4f4f2` matte cells,
//! `1 px` `#d4d4d0` rules, `#16181a` ink, `#007c55` wood green).

use crate::pick::encode_rgba_png;
use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use laika_viewer_model::{Error, Result, Rgba8, ThemeTokens};

/// Single column card inside a 3-panel architectural technical sheet.
#[derive(Clone, Debug)]
pub struct DiagramCard {
    pub badge: String,
    pub title: String,
    pub formula: String,
    pub bullets: Vec<String>,
    pub kind: DiagramVisual,
}

/// Crisp geometric vector figure drawn inside the upper visual box of a `DiagramCard`.
#[derive(Clone, Copy, Debug)]
pub enum DiagramVisual {
    LayeredStack,
    UnitScaleAndBounds,
    ReverseZFrustum,
    SkewRayGizmo,
    OctahedralSphere,
    AnchorRebasePrecision,
    StudioShadingLobes,
    CroppedPickWindow,
    UndoSnapshotRing,
    WireEnvelopeGuard,
    DottedCommandBus,
    WebAndDesktopParity,
}

/// Complete 3-column Wood-style technical sheet (`1440 x 560` default).
#[derive(Clone, Debug)]
pub struct TechnicalSheet {
    pub kicker: String,
    pub heading: String,
    pub subtitle: String,
    pub cards: [DiagramCard; 3],
}

/// Render a `TechnicalSheet` into anti-aliased `PNG` bytes using `font_bytes` (`NotoSans`).
pub fn render_technical_sheet_png(
    sheet: &TechnicalSheet,
    tokens: &ThemeTokens,
    font_bytes: &[u8],
) -> Result<Vec<u8>> {
    let font = FontRef::try_from_slice(font_bytes)
        .map_err(|e| Error::io(format!("invalid TrueType font data: {e}")))?;
    let w = 1_440_u32;
    let h = 560_u32;
    let mut canvas = Canvas::new(w, h, tokens.panel_bg);

    // Outer 1 px technical border + top header band.
    canvas.stroke_rect(16, 16, w - 32, h - 32, tokens.border_hairline);
    canvas.draw_text(
        &font,
        38.0,
        34.0,
        14.0,
        tokens.accent_primary,
        &sheet.kicker,
    );
    canvas.draw_text(&font, 38.0, 56.0, 25.0, tokens.ink_primary, &sheet.heading);
    canvas.draw_text(&font, 38.0, 88.0, 15.0, tokens.ink_muted, &sheet.subtitle);
    canvas.fill_rect(38, 116, w - 76, 1, tokens.border_hairline);

    let card_w = 438_u32;
    let card_h = 404_u32;
    let gap = 24_u32;
    for (idx, card) in sheet.cards.iter().enumerate() {
        let cx = 38 + (idx as u32) * (card_w + gap);
        let cy = 132_u32;
        canvas.fill_rect(cx, cy, card_w, card_h, tokens.cell_bg);
        canvas.stroke_rect(cx, cy, card_w, card_h, tokens.border_hairline);

        // Card header strip
        canvas.fill_rect(cx + 14, cy + 14, 58, 22, tokens.accent_primary);
        canvas.draw_text(
            &font,
            (cx + 22) as f32,
            (cy + 17) as f32,
            13.0,
            tokens.panel_bg,
            &card.badge,
        );
        canvas.draw_text(
            &font,
            (cx + 82) as f32,
            (cy + 15) as f32,
            17.0,
            tokens.ink_primary,
            &card.title,
        );

        // Clean white technical drawing viewport inside the card
        let vx = cx + 14;
        let vy = cy + 46;
        let vw = card_w - 28;
        let vh = 196_u32;
        canvas.fill_rect(vx, vy, vw, vh, tokens.panel_bg);
        canvas.stroke_rect(vx, vy, vw, vh, tokens.border_hairline);
        draw_visual(&mut canvas, &font, tokens, [vx, vy, vw, vh], card.kind);

        // Formula pill
        let fy = vy + vh + 12;
        canvas.fill_rect(vx, fy, vw, 30, tokens.panel_bg);
        canvas.stroke_rect(vx, fy, vw, 30, tokens.border_hairline);
        canvas.draw_text(
            &font,
            (vx + 10) as f32,
            (fy + 6) as f32,
            14.0,
            tokens.accent_primary,
            &card.formula,
        );

        // Concise technical callout bullets (guaranteed non-overlapping line stride)
        let mut by = fy + 42;
        for b in card.bullets.iter().take(4) {
            canvas.fill_rect(vx + 2, by + 7, 5, 5, tokens.selection_gold);
            canvas.draw_text(
                &font,
                (vx + 14) as f32,
                by as f32,
                13.5,
                tokens.ink_primary,
                b,
            );
            by += 24;
        }
    }

    encode_rgba_png(w, h, &canvas.rgba)
}

fn draw_visual(
    c: &mut Canvas,
    font: &FontRef<'_>,
    t: &ThemeTokens,
    [vx, vy, vw, vh]: [u32; 4],
    kind: DiagramVisual,
) {
    let x0 = vx as f32;
    let y0 = vy as f32;
    let w = vw as f32;
    let h = vh as f32;
    // Subtle 24 px technical drafting grid inside every visual cell.
    for gx in (24..vw).step_by(24) {
        c.fill_rect(vx + gx, vy + 1, 1, vh - 2, Rgba8::rgb(245, 245, 243));
    }
    for gy in (24..vh).step_by(24) {
        c.fill_rect(vx + 1, vy + gy, vw - 2, 1, Rgba8::rgb(245, 245, 243));
    }

    match kind {
        DiagramVisual::LayeredStack => {
            let labels = [
                ("apps · desktop / cli / web", t.selection_gold),
                ("L6 · ui-egui + mcp", t.accent_primary),
                ("L5 · engine (<area>.<thing>)", t.accent_primary),
                ("L3-L4 · doc + io (.laika / .pb)", t.hover_cyan),
                ("L0-L1 · model + geometry + mesh + render", t.ink_primary),
            ];
            for (i, (lbl, col)) in labels.iter().enumerate() {
                let ry = vy + 12 + (i as u32) * 35;
                c.fill_rect(vx + 24, ry, vw - 48, 28, t.cell_bg);
                c.stroke_rect(vx + 24, ry, vw - 48, 28, *col);
                c.draw_text(font, x0 + 36.0, ry as f32 + 5.0, 13.0, t.ink_primary, lbl);
            }
        }
        DiagramVisual::UnitScaleAndBounds => {
            c.draw_line(
                x0 + 30.0,
                y0 + h * 0.62,
                x0 + w - 30.0,
                y0 + h * 0.62,
                2.0,
                t.ink_primary,
            );
            for (i, lbl) in ["0.001 m (1 mm)", "1.0 m (1000 mm)", "10^4 km cap"]
                .iter()
                .enumerate()
            {
                let tx = x0 + 52.0 + (i as f32) * 142.0;
                c.draw_line(tx, y0 + h * 0.55, tx, y0 + h * 0.69, 2.0, t.accent_primary);
                c.draw_text(font, tx - 28.0, y0 + h * 0.72, 12.5, t.ink_primary, lbl);
            }
            c.stroke_rect(vx + 80, vy + 24, 250, 56, t.selection_gold);
            c.draw_text(
                font,
                x0 + 96.0,
                y0 + 42.0,
                14.0,
                t.ink_primary,
                "SI Metres <-> CAD Millimetres (Z up)",
            );
        }
        DiagramVisual::ReverseZFrustum => {
            let eye = (x0 + 38.0, y0 + h * 0.52);
            c.draw_line(eye.0, eye.1, x0 + w - 36.0, y0 + 26.0, 1.6, t.ink_muted);
            c.draw_line(eye.0, eye.1, x0 + w - 36.0, y0 + h - 26.0, 1.6, t.ink_muted);
            c.draw_line(
                x0 + 115.0,
                y0 + 62.0,
                x0 + 115.0,
                y0 + h - 62.0,
                2.5,
                t.accent_primary,
            );
            c.draw_line(
                x0 + 250.0,
                y0 + 42.0,
                x0 + 250.0,
                y0 + h - 42.0,
                2.0,
                t.selection_gold,
            );
            c.draw_line(
                x0 + w - 42.0,
                y0 + 28.0,
                x0 + w - 42.0,
                y0 + h - 28.0,
                2.0,
                t.axis_z,
            );
            c.draw_text(
                font,
                x0 + 92.0,
                y0 + 22.0,
                12.5,
                t.accent_primary,
                "z_ndc = 1.0",
            );
            c.draw_text(
                font,
                x0 + 220.0,
                y0 + 18.0,
                12.5,
                t.selection_gold,
                "target h=d*tan",
            );
            c.draw_text(
                font,
                x0 + w - 104.0,
                y0 + 10.0,
                12.5,
                t.axis_z,
                "z_ndc -> 0.0",
            );
        }
        DiagramVisual::SkewRayGizmo => {
            let o = (x0 + 145.0, y0 + 138.0);
            c.draw_line(o.0, o.1, o.0 + 150.0, o.1, 3.0, t.axis_x);
            c.draw_line(o.0, o.1, o.0 + 56.0, o.1 - 68.0, 3.0, t.axis_y);
            c.draw_line(o.0, o.1, o.0, o.1 - 102.0, 3.0, t.axis_z);
            c.draw_line(
                x0 + 260.0,
                y0 + 22.0,
                x0 + 228.0,
                y0 + 174.0,
                1.8,
                t.hover_cyan,
            );
            c.draw_line(o.0 + 92.0, o.1, x0 + 237.0, o.1, 1.8, t.selection_gold);
            c.draw_text(font, o.0 + 156.0, o.1 - 10.0, 13.0, t.axis_x, "+X (s*)");
            c.draw_text(
                font,
                x0 + 266.0,
                y0 + 22.0,
                12.5,
                t.hover_cyan,
                "cursor ray Q(t)",
            );
        }
        DiagramVisual::OctahedralSphere => {
            let cx = x0 + w * 0.34;
            let cy = y0 + h * 0.50;
            c.draw_diamond(cx, cy, 68.0, t.accent_primary);
            c.draw_line(cx - 68.0, cy, cx + 68.0, cy, 1.2, t.border_hairline);
            c.draw_line(cx, cy - 68.0, cx, cy + 68.0, 1.2, t.border_hairline);
            c.stroke_rect(vx + 238, vy + 46, 142, 104, t.ink_primary);
            c.draw_line(
                x0 + 238.0,
                y0 + 98.0,
                x0 + 380.0,
                y0 + 98.0,
                1.2,
                t.selection_gold,
            );
            c.draw_text(
                font,
                x0 + 250.0,
                y0 + 62.0,
                13.0,
                t.ink_primary,
                "qx: i16 (lo 16b)",
            );
            c.draw_text(
                font,
                x0 + 250.0,
                y0 + 114.0,
                13.0,
                t.ink_primary,
                "qy: i16 (hi 16b)",
            );
        }
        DiagramVisual::AnchorRebasePrecision => {
            c.draw_line(
                x0 + 28.0,
                y0 + 148.0,
                x0 + 180.0,
                y0 + 62.0,
                2.0,
                t.ink_muted,
            );
            c.draw_line(
                x0 + 180.0,
                y0 + 62.0,
                x0 + 332.0,
                y0 + 88.0,
                2.8,
                t.accent_primary,
            );
            c.fill_rect(vx + 175, vy + 57, 10, 10, t.selection_gold);
            c.fill_rect(vx + 327, vy + 83, 10, 10, t.accent_primary);
            c.draw_text(
                font,
                x0 + 34.0,
                y0 + 154.0,
                12.5,
                t.ink_muted,
                "World origin (0,0,0)",
            );
            c.draw_text(
                font,
                x0 + 150.0,
                y0 + 32.0,
                13.0,
                t.selection_gold,
                "anchor_mm (f64)",
            );
            c.draw_text(
                font,
                x0 + 248.0,
                y0 + 106.0,
                13.0,
                t.accent_primary,
                "f32(T - anchor)",
            );
        }
        DiagramVisual::StudioShadingLobes => {
            c.fill_rect(vx + 130, vy + 126, 150, 16, t.surface_clay);
            c.stroke_rect(vx + 130, vy + 126, 150, 16, t.ink_primary);
            let p = (x0 + 205.0, y0 + 126.0);
            c.draw_line(p.0, p.1, p.0, p.1 - 86.0, 2.2, t.axis_z);
            c.draw_line(p.0, p.1, p.0 + 78.0, p.1 - 74.0, 2.2, t.selection_gold);
            c.draw_line(p.0, p.1, p.0 - 82.0, p.1 - 56.0, 2.0, t.hover_cyan);
            c.draw_text(font, p.0 + 6.0, p.1 - 94.0, 12.5, t.axis_z, "N (cofactor)");
            c.draw_text(
                font,
                p.0 + 64.0,
                p.1 - 92.0,
                12.5,
                t.selection_gold,
                "L_key",
            );
            c.draw_text(font, p.0 - 118.0, p.1 - 76.0, 12.5, t.hover_cyan, "V_eye");
        }
        DiagramVisual::CroppedPickWindow => {
            c.stroke_rect(vx + 34, vy + 22, 196, 150, t.ink_muted);
            c.fill_rect(vx + 104, vy + 68, 54, 54, Rgba8::rgb(225, 244, 236));
            c.stroke_rect(vx + 104, vy + 68, 54, 54, t.accent_primary);
            c.draw_text(
                font,
                x0 + 44.0,
                y0 + 30.0,
                12.0,
                t.ink_muted,
                "Full viewport",
            );
            c.draw_text(font, x0 + 108.0, y0 + 86.0, 12.5, t.accent_primary, "19x19");
            c.stroke_rect(vx + 252, vy + 48, 132, 98, t.ink_primary);
            c.draw_text(
                font,
                x0 + 264.0,
                y0 + 68.0,
                13.0,
                t.ink_primary,
                "Rg32Uint ID",
            );
            c.draw_text(
                font,
                x0 + 264.0,
                y0 + 96.0,
                12.5,
                t.selection_gold,
                "r = entity_slot",
            );
            c.draw_text(
                font,
                x0 + 264.0,
                y0 + 118.0,
                12.5,
                t.hover_cyan,
                "g = sub_id",
            );
        }
        DiagramVisual::UndoSnapshotRing => {
            for i in 0..4 {
                let bx = vx + 26 + i * 94;
                let active = i == 2;
                let border = if active {
                    t.accent_primary
                } else {
                    t.border_hairline
                };
                c.fill_rect(bx, vy + 62, 78, 72, t.cell_bg);
                c.stroke_rect(bx, vy + 62, 78, 72, border);
                c.draw_text(
                    font,
                    (bx + 12) as f32,
                    (vy + 86) as f32,
                    13.0,
                    t.ink_primary,
                    &format!("Rev #{i}"),
                );
                if i < 3 {
                    c.draw_line(
                        (bx + 78) as f32,
                        y0 + 98.0,
                        (bx + 94) as f32,
                        y0 + 98.0,
                        2.0,
                        t.accent_primary,
                    );
                }
            }
        }
        DiagramVisual::WireEnvelopeGuard => {
            c.stroke_rect(vx + 28, vy + 36, 152, 124, t.accent_primary);
            c.draw_text(
                font,
                x0 + 42.0,
                y0 + 54.0,
                13.0,
                t.accent_primary,
                "Hostile File Gate",
            );
            c.draw_text(
                font,
                x0 + 42.0,
                y0 + 82.0,
                12.5,
                t.ink_primary,
                "<= 128 MiB bytes",
            );
            c.draw_text(
                font,
                x0 + 42.0,
                y0 + 106.0,
                12.5,
                t.ink_primary,
                "<= 500k objects",
            );
            c.draw_text(
                font,
                x0 + 42.0,
                y0 + 130.0,
                12.5,
                t.ink_primary,
                "is_finite() XYZ",
            );
            c.draw_line(
                x0 + 180.0,
                y0 + 98.0,
                x0 + 226.0,
                y0 + 98.0,
                2.4,
                t.selection_gold,
            );
            c.stroke_rect(vx + 226, vy + 52, 154, 92, t.ink_primary);
            c.draw_text(
                font,
                x0 + 242.0,
                y0 + 86.0,
                13.5,
                t.ink_primary,
                "laika_rs::Session",
            );
        }
        DiagramVisual::DottedCommandBus => {
            for (i, caller) in ["egui UI", "CLI exec", "MCP JSON-RPC"].iter().enumerate() {
                let by = vy + 24 + (i as u32) * 52;
                c.fill_rect(vx + 24, by, 122, 36, t.cell_bg);
                c.stroke_rect(vx + 24, by, 122, 36, t.ink_primary);
                c.draw_text(
                    font,
                    x0 + 36.0,
                    (by + 9) as f32,
                    13.0,
                    t.ink_primary,
                    caller,
                );
                c.draw_line(
                    x0 + 146.0,
                    (by + 18) as f32,
                    x0 + 220.0,
                    y0 + 98.0,
                    1.8,
                    t.accent_primary,
                );
            }
            c.fill_rect(vx + 220, vy + 58, 166, 80, t.cell_bg);
            c.stroke_rect(vx + 220, vy + 58, 166, 80, t.accent_primary);
            c.draw_text(
                font,
                x0 + 234.0,
                y0 + 76.0,
                13.5,
                t.accent_primary,
                "engine::run_by_id",
            );
            c.draw_text(
                font,
                x0 + 234.0,
                y0 + 102.0,
                12.5,
                t.ink_primary,
                "solid.box / view.fit",
            );
        }
        DiagramVisual::WebAndDesktopParity => {
            c.fill_rect(vx + 124, vy + 20, 164, 46, t.cell_bg);
            c.stroke_rect(vx + 124, vy + 20, 164, 46, t.accent_primary);
            c.draw_text(
                font,
                x0 + 140.0,
                y0 + 34.0,
                13.5,
                t.ink_primary,
                "ui-egui + wgpu 29",
            );
            c.draw_line(
                x0 + 175.0,
                y0 + 66.0,
                x0 + 105.0,
                y0 + 118.0,
                2.0,
                t.selection_gold,
            );
            c.draw_line(
                x0 + 235.0,
                y0 + 66.0,
                x0 + 305.0,
                y0 + 118.0,
                2.0,
                t.hover_cyan,
            );
            c.stroke_rect(vx + 30, vy + 118, 156, 54, t.selection_gold);
            c.draw_text(
                font,
                x0 + 44.0,
                y0 + 136.0,
                13.0,
                t.ink_primary,
                "Native Desktop",
            );
            c.stroke_rect(vx + 224, vy + 118, 156, 54, t.hover_cyan);
            c.draw_text(
                font,
                x0 + 238.0,
                y0 + 136.0,
                13.0,
                t.ink_primary,
                "Browser WASM",
            );
        }
    }
}

struct Canvas {
    w: u32,
    h: u32,
    rgba: Vec<u8>,
}

impl Canvas {
    fn new(w: u32, h: u32, bg: Rgba8) -> Self {
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for _ in 0..(w * h) {
            rgba.extend_from_slice(&[bg.r, bg.g, bg.b, bg.a]);
        }
        Self { w, h, rgba }
    }

    fn blend(&mut self, x: i32, y: i32, col: Rgba8, coverage: f32) {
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

    fn fill_rect(&mut self, x: u32, y: u32, rw: u32, rh: u32, col: Rgba8) {
        for py in y..y.saturating_add(rh).min(self.h) {
            for px in x..x.saturating_add(rw).min(self.w) {
                self.blend(px as i32, py as i32, col, 1.0);
            }
        }
    }

    fn stroke_rect(&mut self, x: u32, y: u32, rw: u32, rh: u32, col: Rgba8) {
        if rw == 0 || rh == 0 {
            return;
        }
        self.fill_rect(x, y, rw, 1, col);
        self.fill_rect(x, y + rh - 1, rw, 1, col);
        self.fill_rect(x, y, 1, rh, col);
        self.fill_rect(x + rw - 1, y, 1, rh, col);
    }

    fn draw_line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, col: Rgba8) {
        let steps = ((x1 - x0).hypot(y1 - y0) * 2.0).ceil().max(1.0) as u32;
        let r = (width * 0.5).max(0.5);
        let ri = r.ceil() as i32 + 1;
        for s in 0..=steps {
            let t = (s as f32) / (steps as f32);
            let cx = x0 + (x1 - x0) * t;
            let cy = y0 + (y1 - y0) * t;
            for dy in -ri..=ri {
                for dx in -ri..=ri {
                    let px = cx.round() as i32 + dx;
                    let py = cy.round() as i32 + dy;
                    let d = ((px as f32 - cx).hypot(py as f32 - cy) - r + 0.5).clamp(0.0, 1.0);
                    if d < 1.0 {
                        self.blend(px, py, col, 1.0 - d);
                    }
                }
            }
        }
    }

    fn draw_diamond(&mut self, cx: f32, cy: f32, rad: f32, col: Rgba8) {
        self.draw_line(cx, cy - rad, cx + rad, cy, 2.0, col);
        self.draw_line(cx + rad, cy, cx, cy + rad, 2.0, col);
        self.draw_line(cx, cy + rad, cx - rad, cy, 2.0, col);
        self.draw_line(cx - rad, cy, cx, cy - rad, 2.0, col);
    }

    fn draw_text(&mut self, font: &FontRef<'_>, x: f32, y: f32, px: f32, col: Rgba8, text: &str) {
        let scaled = font.as_scaled(PxScale::from(px));
        let mut cursor_x = x;
        let baseline_y = y + scaled.ascent();
        let mut prev_id = None;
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

//! Pure-Rust Wood-style 3-panel technical diagram rasterizer (`ab_glyph` + `png`),
//! styled exclusively from `ThemeTokens` (`#ffffff` ground, `#f4f4f2` matte cells,
//! `1 px` `#d4d4d0` rules, `#16181a` ink, `#007c55` wood green).

use crate::canvas::Canvas;
use crate::snapshot::encode_rgba_png;
use crate::visuals::draw_visual;
use ab_glyph::FontRef;
use laika_viewer_model::{Error, Result, ThemeTokens};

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
    NurbsAndBrepPatch,
    StudioShadingLobes,
    CroppedPickWindow,
    UndoSnapshotRing,
    WireEnvelopeGuard,
    DottedCommandBus,
    McpJsonRpcSchema,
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
    let (w, h) = (1_440_u32, 560_u32);
    let mut canvas = Canvas::new(w, h, tokens.panel_bg);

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

    let (card_w, card_h, gap) = (438_u32, 404_u32, 24_u32);
    for (idx, card) in sheet.cards.iter().enumerate() {
        let (cx, cy) = (38 + (idx as u32) * (card_w + gap), 132_u32);
        canvas.fill_rect(cx, cy, card_w, card_h, tokens.cell_bg);
        canvas.stroke_rect(cx, cy, card_w, card_h, tokens.border_hairline);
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

        let (vx, vy, vw, vh) = (cx + 14, cy + 46, card_w - 28, 196_u32);
        canvas.fill_rect(vx, vy, vw, vh, tokens.panel_bg);
        canvas.stroke_rect(vx, vy, vw, vh, tokens.border_hairline);
        draw_visual(&mut canvas, &font, tokens, [vx, vy, vw, vh], card.kind);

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

        for (bi, b) in card.bullets.iter().take(4).enumerate() {
            let by = fy + 42 + (bi as u32) * 24;
            canvas.fill_rect(vx + 2, by + 7, 5, 5, tokens.selection_gold);
            canvas.draw_text(
                &font,
                (vx + 14) as f32,
                by as f32,
                13.5,
                tokens.ink_primary,
                b,
            );
        }
    }
    encode_rgba_png(w, h, &canvas.rgba)
}
